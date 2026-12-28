//! `precedent init` (§23): guesses the layout, writes what is missing and adds the check to the
//! pre-commit hook. It never replaces or deletes a file. Everything is worked out first and
//! written after, so a failure while working it out writes nothing. The workflow for `--ci` is
//! worked out before any write too. The exception is `--beads`:
//! `bd` runs before the hook is worked out, so that the block goes in after whatever it does.

mod beads;
mod ci;
mod git;
mod guess;
mod hook;
mod said;
mod write;
mod zero;

use crate::config;
use crate::records;
use crate::style::{self, COMMAND, paint};
use beads::Beads;
use git::Git;
use said::Said;
use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

/// Where the two lines for a project's agent file are.
const AGENT_LINES: &str = "https://github.com/dariye/precedent/blob/main/skill/references/formats.md#a-line-for-the-projects-agent-file";
const FIRST_DECISION: &str =
    "https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it";

pub fn run(with_beads: bool, with_ci: bool) -> ExitCode {
    let mut said = Said::default();
    match std::env::current_dir() {
        Ok(root) => setup(&root, with_beads, with_ci, &mut said),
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

fn setup(root: &Path, with_beads: bool, with_ci: bool, said: &mut Said) {
    let git = Git::look(root);
    if matches!(git, Git::NoFiles) {
        return said.fail(
            2,
            "precedent: there are no working files here, so nothing was written. Run precedent init in a checkout.",
        );
    }
    let kept = fs::symlink_metadata(root.join("precedent.toml")).is_ok();
    let guess = if kept {
        None
    } else {
        match guess::look(root, &git) {
            Ok(guess) => Some(guess),
            Err(why) => return said.fail(2, format!("precedent: {why}")),
        }
    };
    // Before `bd` runs, because that is the first thing that writes. It is worked out without the
    // flag too, so that CI is offered only where the flag would write a workflow.
    let plan = ci::plan(root, &git);
    let would_write = matches!(plan, ci::Plan::Write { .. });
    let workflow = with_ci.then_some(plan);
    let beads = with_beads.then(|| beads::setup(root, &git));
    let hook = match &git {
        Git::Repo(repo) => Some(hook::plan(root, repo)),
        _ => None,
    };

    let mut unusable = false;
    match &guess {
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
                    cannot_write(said, "DECISIONS.md", &e);
                    return say_beads(said, beads.as_ref(), false);
                }
                said.wrote("DECISIONS.md", "empty, for your decisions");
            }
            let path = root.join("precedent.toml");
            if let Err(e) = write::create(&path, guess.toml.as_bytes(), 0o666) {
                cannot_write(said, "precedent.toml", &e);
                return say_beads(said, beads.as_ref(), false);
            }
            said.wrote("precedent.toml", "says what gets checked");
            for (key, value) in &guess.layout {
                said.under(format!("{key:<11}{value}"));
            }
            said.missing.extend(guess.missing.iter().cloned());
            said.notes.extend(guess.notes.iter().cloned());
        }
    }

    // Steps the hook asks for, which go after the usual ones.
    let mut after = Vec::new();
    match (&git, &hook) {
        (_, Some(hook)) => {
            if let Err(e) = hook.apply() {
                cannot_write(said, &hook.path().display().to_string(), &e);
                return say_beads(said, beads.as_ref(), false);
            }
            if let Some((name, what)) = &hook.added {
                said.wrote(name, what);
            }
            said.left.extend(hook.left.iter().cloned());
            said.notes.extend(hook.notes.iter().cloned());
            after = hook.next.clone();
        }
        (Git::Failed(why), _) => said.left.push(format!(
            "The hook was left alone because git couldn't read this repo.\n{why}"
        )),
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
                return say_beads(said, beads.as_ref(), false);
            }
            said.wrote(ci::PATH, "runs the check on GitHub Actions only");
            checks = Some(branch);
        }
    }

    let new_workflow = checks.is_some();
    let wrote = guess.is_some() || new_workflow || hook.as_ref().is_some_and(hook::Plan::writes);
    say_beads(said, beads.as_ref(), wrote);

    let check = paint(COMMAND, "precedent check");
    if guess.is_some() {
        said.next
            .push("Read precedent.toml and correct anything it got wrong.".to_string());
    } else if !wrote {
        let changed = matches!(
            beads,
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
    if guess.is_some() || (new_workflow && !has_a_decision(root)) {
        said.next.push(format!(
            "Add the two lines at {AGENT_LINES} to your agent file, such as AGENTS.md, so an agent that never loads the skill still reads a decision before it changes the code."
        ));
        said.next.push(format!(
            "Write a decision and cite it where the code relies on it: {FIRST_DECISION}"
        ));
    }
}

/// Whether the decisions file that `precedent.toml` names holds an entry.
fn has_a_decision(root: &Path) -> bool {
    config::load(root).is_ok_and(|config| {
        let path = root.join(config.decisions.path);
        // Only a regular file is opened, because a named pipe would block for ever.
        path.is_file()
            && fs::read_to_string(path).is_ok_and(|text| !records::decisions(&text).is_empty())
    })
}

/// `wrote` is whether this run wrote anything else.
fn say_beads(said: &mut Said, beads: Option<&Beads>, wrote: bool) {
    match beads {
        None => {}
        Some(Beads::Left(why)) if why == beads::ALREADY => said.left.push(why.clone()),
        Some(Beads::Left(why)) => said.notes.push(why.clone()),
        Some(Beads::SetUp) => {
            said.wrote(".beads", "sets up beads, for your tasks");
            said.notes.push(
                "Setting up beads also told git to ignore some files on this machine, such as *.db. See .git/info/exclude."
                    .to_string(),
            );
        }
        Some(Beads::Failed {
            said: why,
            unfinished,
        }) => {
            let rest = if said.code == 0 && wrote {
                " Everything else was."
            } else {
                ""
            };
            said.fail(1, format!("{why}\nBeads wasn't set up.{rest}"));
            if *unfinished {
                said.fail(
                    1,
                    "bd left an unfinished .beads folder. Delete it, then run precedent init --beads again.",
                );
            }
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
    use super::why;
    use std::io;

    #[test]
    fn our_own_reason_is_kept_and_a_system_error_has_no_number() {
        let ours = io::Error::other("it changed while precedent was working");
        assert_eq!(why(&ours), "it changed while precedent was working");
        assert_eq!(why(&io::Error::from_raw_os_error(13)), "permission denied");
    }
}
