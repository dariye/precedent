//! `precedent init` (§14, §23): guesses the layout, writes what is missing, sets up beads on a
//! first run when `bd` is installed unless `--tracker none` leaves it out, and adds the check to
//! the pre-commit hook. It never replaces or deletes a file. Everything is worked out first and
//! written after, in order: `DECISIONS.md` and `precedent.toml`, `bd`, the hook (worked out again
//! after `bd`), then the `--ci` workflow.

pub(crate) mod beads;
pub(crate) mod ci;
pub(crate) mod git;
pub(crate) mod guess;
pub(crate) mod hook;
pub(crate) mod said;
mod write;
mod zero;

use crate::config;
use crate::records;
use crate::style::{self, COMMAND, paint};
use beads::{Beads, Look, Unavailable};
use git::Git;
use said::Said;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

/// Where the two lines for a project's agent file are.
const AGENT_LINES: &str = "https://github.com/dariye/precedent/blob/main/skill/references/formats.md#a-line-for-the-projects-agent-file";
const FIRST_DECISION: &str =
    "https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it";

/// Whether to set up beads (§14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tracker {
    /// No flag: set up beads on a first run when `bd` is installed, and never fail `init` over it.
    Default,
    /// `--tracker beads` or `--beads`: set up beads and exit with 1 if `bd` fails.
    Beads,
    /// `--tracker none`: leave beads out.
    None,
}

/// Everything `init` works out before writing a byte.
#[derive(PartialEq, Eq)]
pub(crate) struct Plan {
    pub git: Git,
    pub guess: Option<guess::Guess>,
    pub hook: Option<hook::Plan>,
    pub ci: ci::Plan,
    pub beads: Look,
}

pub fn run(tracker: Tracker, with_ci: bool) -> ExitCode {
    let mut said = Said::default();
    let path_env = std::env::var_os("PATH");
    match std::env::current_dir() {
        Ok(root) => setup(&root, path_env.as_deref(), tracker, with_ci, &mut said),
        Err(e) => said.fail(
            2,
            format!("precedent: can't tell which folder this is: {}", e.kind()),
        ),
    }
    // A reader that stops early is not a reason to change the result.
    let _ = style::write(io::stdout().lock(), &said.render());
    let _ = style::write(io::stderr().lock(), &said.err);
    ExitCode::from(said.code)
}

pub(crate) fn plan(root: &Path, path_env: Option<&OsStr>) -> Result<Plan, String> {
    let git = Git::look(root);
    if matches!(git, Git::NoFiles) {
        return Err(
            "there are no working files here, so nothing was written. Run precedent init in a checkout."
                .to_string(),
        );
    }
    let kept = fs::symlink_metadata(root.join("precedent.toml")).is_ok();
    let guess = if kept {
        None
    } else {
        Some(guess::look(root, &git)?)
    };
    // Worked out before `bd` runs, and without `--ci` too, so that CI is offered only where the
    // flag would write a workflow.
    let ci = ci::plan(root, &git);
    let beads = beads::look(root, &git, path_env);
    let hook = match &git {
        Git::Repo(repo) => Some(hook::plan(root, repo)),
        _ => None,
    };
    Ok(Plan {
        git,
        guess,
        hook,
        ci,
        beads,
    })
}

fn setup(root: &Path, path_env: Option<&OsStr>, tracker: Tracker, with_ci: bool, said: &mut Said) {
    match plan(root, path_env) {
        Ok(plan) => apply(root, plan, tracker, with_ci, said),
        Err(why) => said.fail(2, format!("precedent: {why}")),
    }
}

pub(crate) fn apply(root: &Path, plan: Plan, tracker: Tracker, with_ci: bool, said: &mut Said) {
    apply_with(root, plan, tracker, with_ci, said, &mut || {});
}

pub(crate) fn apply_with(
    root: &Path,
    plan: Plan,
    tracker: Tracker,
    with_ci: bool,
    said: &mut Said,
    before_bd: &mut dyn FnMut(),
) {
    let first_run = plan.guess.is_some();
    let would_write = matches!(plan.ci, ci::Plan::Write { .. });
    let workflow = with_ci.then_some(plan.ci);

    let mut unusable = false;
    match &plan.guess {
        None => {
            let mut left = "precedent.toml is already here, so it was left as it is.".to_string();
            if let Err(why) = config::load(root) {
                left.push('\n');
                left.push_str(&why);
                unusable = true;
            }
            said.left.push(left);
        }
        Some(guess) => {
            if guess.write_decisions {
                let path = root.join("DECISIONS.md");
                if let Err(e) = write::create(&path, guess::DECISIONS.as_bytes(), 0o666) {
                    return cannot_write(said, "DECISIONS.md", &e);
                }
                said.wrote("DECISIONS.md", "empty, for your decisions");
            }
            let path = root.join("precedent.toml");
            if let Err(e) = write::create(&path, guess.toml.as_bytes(), 0o666) {
                return cannot_write(said, "precedent.toml", &e);
            }
            said.toml_written = true;
            said.wrote("precedent.toml", "says what gets checked");
            for (key, value) in &guess.layout {
                said.under(format!("{key:<11}{value}"));
            }
            said.missing.extend(guess.missing.iter().cloned());
            said.notes.extend(guess.notes.iter().cloned());
            said.decisions_path.clone_from(&guess.decisions_path);
        }
    }

    let asked_beads = tracker == Tracker::Beads;
    let try_beads = match tracker {
        Tracker::Beads => true,
        Tracker::Default => first_run,
        Tracker::None => false,
    };
    let (beads_outcome, bd_ran, combined_no_git) = if !try_beads {
        (None, false, false)
    } else {
        match &plan.beads {
            Look::Unavailable(Unavailable::NoGit {
                missing_brew: Some(has_brew),
            }) if !asked_beads => (
                Some(Beads::Left(Look::missing_note(*has_brew))),
                false,
                false,
            ),
            Look::Unavailable(u @ Unavailable::NoGit { .. }) => {
                (Some(Beads::Left(u.message())), false, true)
            }
            Look::Unavailable(u) => (Some(Beads::Left(u.message())), false, false),
            Look::Missing { brew } => (
                Some(Beads::Left(Look::missing_note(brew.is_some()))),
                false,
                false,
            ),
            Look::Ready { bd } => {
                before_bd();
                (Some(beads::run(root, bd)), true, false)
            }
        }
    };

    // Re-plan the hook after `bd` runs, so the block goes in after anything `bd` wrote.
    let hook = match (&plan.git, plan.hook) {
        (Git::Repo(repo), _) if bd_ran => Some(hook::plan(root, repo)),
        (_, pre_planned) => pre_planned,
    };

    // Steps the hook asks for, which go after the usual ones.
    let mut after = Vec::new();
    match (&plan.git, &hook) {
        (_, Some(hook)) => {
            if let Err(e) = hook.apply() {
                cannot_write(said, &hook.path().display().to_string(), &e);
                return say_beads(said, beads_outcome.as_ref(), asked_beads, false);
            }
            if let Some((name, what)) = &hook.added {
                said.wrote(name, what);
            }
            said.left.extend(hook.left.iter().cloned());
            said.notes.extend(hook.notes.iter().cloned());
            said.commits_checked = hook.checks_commits;
            said.guide_hook_next.clone_from(&hook.guide_next);
            after = hook.next.clone();
        }
        (Git::Failed(why), _) => said.left.push(format!(
            "The hook was left alone because git couldn't read this repo.\n{why}"
        )),
        _ if combined_no_git => {}
        _ => said.notes.push(
            "This isn't a git repo, so no hook was added. Run git init, then precedent init again, which adds the hook."
                .to_string(),
        ),
    }

    // The branch a workflow written by this run checks.
    let mut checks = None;
    match &workflow {
        None => {}
        Some(ci::Plan::Leave(why)) => said.left.push(why.clone()),
        Some(ci::Plan::Write { text, branch }) => {
            if let Err(e) = ci::write(root, text) {
                cannot_write(said, ci::PATH, &e);
                return say_beads(said, beads_outcome.as_ref(), asked_beads, false);
            }
            said.wrote(ci::PATH, "runs the check on GitHub Actions only");
            checks = Some(branch);
        }
    }

    let new_workflow = checks.is_some();
    said.new_workflow = new_workflow;
    let wrote = first_run || new_workflow || hook.as_ref().is_some_and(hook::Plan::writes);
    say_beads(said, beads_outcome.as_ref(), asked_beads, wrote);

    let check = paint(COMMAND, "precedent check");
    if first_run {
        said.next
            .push("Read precedent.toml and correct anything it got wrong.".to_string());
    } else if !wrote {
        let changed = matches!(
            beads_outcome,
            Some(
                Beads::SetUp
                    | Beads::Failed {
                        unfinished: true,
                        ..
                    }
            )
        );
        said.unchanged = !changed;
        return;
    } else if unusable {
        said.next.push("Fix precedent.toml.".to_string());
    }
    said.next.push(format!("Run {check}."));
    said.next.append(&mut after);
    match &workflow {
        None if !would_write => {}
        None => said.next.push(format!(
            "CI is optional. {} adds a GitHub Actions workflow, which checks what the hook can't: other clones, pull requests and cloud sessions.",
            paint(COMMAND, "precedent init --ci")
        )),
        Some(_) if new_workflow => {
            said.next.push(format!(
                "Commit {}, with the files it checks. It runs on GitHub Actions only.",
                ci::PATH
            ));
            if let Some(branch) = checks {
                said.next.push(format!(
                    "It checks pushes to {branch}. If that isn't your main branch, change the name under branches in that file. Any name but main or master also needs a step that runs git remote set-head origin <name>, and those two need none."
                ));
            }
            said.next.push(
                "A failing job stops a merge only when your branch rules require the job, which is called precedent."
                    .to_string(),
            );
            said.next.push(
                "To run a newer precedent there, change the version in the install address in that file."
                    .to_string(),
            );
        }
        Some(_) => {}
    }
    if first_run || (new_workflow && !has_a_decision(root)) {
        said.next.push(format!(
            "Add the two lines at {AGENT_LINES} to your agent file, such as AGENTS.md, so an agent that never loads the skill still reads a decision before it changes the code."
        ));
        said.next.push(format!(
            "Write a decision and cite it where the code relies on it: {FIRST_DECISION}"
        ));
    }
}

/// Whether the decisions file that `precedent.toml` names holds an entry.
pub(crate) fn has_a_decision(root: &Path) -> bool {
    config::load(root).is_ok_and(|config| {
        let path = root.join(config.decisions.path);
        // Only a regular file is opened, because a named pipe would block for ever.
        path.is_file()
            && fs::read_to_string(path).is_ok_and(|text| !records::decisions(&text).is_empty())
    })
}

/// `asked` is whether beads was explicitly requested, and `wrote` whether anything else was written.
pub(crate) fn say_beads(said: &mut Said, beads: Option<&Beads>, asked: bool, wrote: bool) {
    match beads {
        None => {}
        Some(Beads::Left(why)) if why == beads::ALREADY => said.left.push(why.clone()),
        Some(Beads::Left(why)) => said.notes.push(why.clone()),
        Some(Beads::SetUp) => {
            said.wrote(".beads", "sets up beads, for your tasks");
            said.notes.push(
                "Git now ignores some files here, such as *.db. To remove beads, delete .beads, the Beads lines in .git/info/exclude and [beads] in .git/config."
                    .to_string(),
            );
        }
        Some(Beads::Failed {
            said: why,
            unfinished,
        }) if asked => {
            let rest = if said.code == 0 && wrote {
                " Everything else was."
            } else {
                ""
            };
            let message = if why.is_empty() {
                format!("Beads wasn't set up.{rest}")
            } else {
                format!("{why}\nBeads wasn't set up.{rest}")
            };
            said.fail(1, message);
            said.bd_failed = true;
            said.bd_unfinished = *unfinished;
            if *unfinished {
                said.fail(
                    1,
                    "bd left an unfinished .beads folder. Delete it, then run precedent init --tracker beads again.",
                );
            }
        }
        Some(Beads::Failed {
            said: why,
            unfinished,
        }) => {
            let mut note = "Beads wasn't set up.".to_string();
            if !why.is_empty() {
                note.push('\n');
                note.push_str(why);
            }
            note.push('\n');
            if *unfinished {
                note.push_str(
                    "bd left an unfinished .beads folder. Delete it, then run precedent init --tracker beads.",
                );
            } else {
                note.push_str("Run precedent init --tracker beads to try again.");
            }
            said.notes.push(note);
        }
    }
}

fn cannot_write(said: &mut Said, path: &str, e: &io::Error) {
    let path = style::visible(path);
    said.fail(2, format!("precedent: couldn't write {path}: {}.", why(e)));
}

/// What went wrong, without the system's error number. Our own errors keep their sentence.
fn why(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::AlreadyExists {
        "something else created it just now, and it wasn't replaced".to_string()
    } else if e.raw_os_error().is_some() {
        e.kind().to_string()
    } else {
        e.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{Said, say_beads, why};
    use std::fs;
    use std::io;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    #[test]
    fn our_own_reason_is_kept_and_a_system_error_has_no_number() {
        let ours = io::Error::other("it changed while precedent was working");
        assert_eq!(why(&ours), "it changed while precedent was working");
        assert_eq!(why(&io::Error::from_raw_os_error(13)), "permission denied");
    }

    #[test]
    fn a_hanging_bd_is_stopped_and_exits_0_on_default_or_1_when_asked() {
        assert_eq!(super::beads::DEFAULT_LIMIT, Duration::from_secs(30));
        assert_eq!(super::beads::time_limit(), Duration::from_secs(30));

        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                super::beads::TEST_LIMIT.with(|c| c.set(None));
            }
        }
        let _reset = Reset;
        super::beads::TEST_LIMIT.with(|c| c.set(Some(Duration::from_millis(1500))));

        for (tag, asked, want_code) in [("default", false, 0), ("asked", true, 1)] {
            let dir = std::env::temp_dir()
                .join(format!("precedent-init-hang-{}-{tag}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            let repo = dir.join("repo");
            let bin = dir.join("bin");
            fs::create_dir_all(&repo).unwrap();
            fs::create_dir_all(&bin).unwrap();

            let pid_tmp = dir.join("bd.pid.tmp");
            let pid_file = dir.join("bd.pid");
            let bd = bin.join("bd");
            fs::write(
                &bd,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$$\" > '{}' && mv '{}' '{}'\ni=0\nwhile [ \"$i\" -lt 100 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone\n",
                    pid_tmp.display(),
                    pid_tmp.display(),
                    pid_file.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();

            let started = Instant::now();
            let outcome = super::beads::run(&repo, &bd);
            assert!(started.elapsed() < Duration::from_secs(10));

            let mut said = Said::default();
            say_beads(&mut said, Some(&outcome), asked, true);
            assert_eq!(said.code, want_code, "{tag}: {}{}", said.render(), said.err);
            let pid = fs::read_to_string(&pid_file).unwrap();
            let alive = Command::new("/bin/kill")
                .args(["-0", pid.trim()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success();
            assert!(!alive, "hanging bd {pid} still running");
            if want_code == 0 {
                assert!(said.err.is_empty());
                assert!(said.render().contains("bd took longer than 30 seconds"));
            } else {
                assert!(said.err.contains("bd took longer than 30 seconds"));
            }
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
