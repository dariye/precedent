//! `precedent init` (§23): guesses the layout, writes what is missing and adds the check to the
//! pre-commit hook. It never replaces or deletes a file. Everything is worked out first and
//! written after, so a failure while working it out writes nothing. The exception is `--beads`:
//! `bd` runs before the hook is worked out, so that the block goes in after whatever it does.

mod beads;
mod git;
mod guess;
mod hook;
mod write;
mod zero;

use crate::config;
use beads::Beads;
use git::Git;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

/// What a run says, and how it ends.
#[derive(Default)]
struct Said {
    out: String,
    err: String,
    code: u8,
}

impl Said {
    fn line(&mut self, line: impl AsRef<str>) {
        self.out.push_str(line.as_ref());
        self.out.push('\n');
    }

    fn fail(&mut self, code: u8, why: impl AsRef<str>) {
        self.err.push_str(why.as_ref());
        self.err.push('\n');
        // Not being able to write matters more than a failing `bd`.
        self.code = self.code.max(code);
    }
}

pub fn run(with_beads: bool) -> ExitCode {
    let mut said = Said::default();
    match std::env::current_dir() {
        Ok(root) => setup(&root, with_beads, &mut said),
        Err(e) => said.fail(
            2,
            format!("precedent: can't tell which folder this is: {}", e.kind()),
        ),
    }
    // A reader that stops early is not a reason to change the result.
    let _ = io::stdout().lock().write_all(said.out.as_bytes());
    let _ = io::stderr().lock().write_all(said.err.as_bytes());
    ExitCode::from(said.code)
}

fn setup(root: &Path, with_beads: bool, said: &mut Said) {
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
    let beads = with_beads.then(|| beads::setup(root, &git));
    let hook = match &git {
        Git::Repo(repo) => Some(hook::plan(root, repo)),
        _ => None,
    };

    let mut unusable = false;
    match &guess {
        None => {
            said.line("precedent.toml is already here, so it was left as it is.");
            if let Err(why) = config::load(root) {
                said.line(why);
                unusable = true;
            }
        }
        Some(guess) => {
            if guess.write_decisions {
                let path = root.join("DECISIONS.md");
                if let Err(e) = write::create(&path, guess::DECISIONS.as_bytes(), 0o666) {
                    cannot_write(said, "DECISIONS.md", &e);
                    return say_beads(said, beads.as_ref(), false);
                }
                said.line("Wrote DECISIONS.md, an empty file for your decisions.");
            }
            let path = root.join("precedent.toml");
            if let Err(e) = write::create(&path, guess.toml.as_bytes(), 0o666) {
                cannot_write(said, "precedent.toml", &e);
                return say_beads(said, beads.as_ref(), false);
            }
            for line in &guess.report {
                said.line(line);
            }
        }
    }

    match (&git, &hook) {
        (_, Some(hook)) => {
            if let Err(e) = hook.apply() {
                cannot_write(said, &hook.path().display().to_string(), &e);
                return say_beads(said, beads.as_ref(), false);
            }
            for line in &hook.says {
                said.line(line);
            }
        }
        (Git::Failed(why), _) => {
            said.line("The hook was left alone because git couldn't read this repo.");
            said.line(why);
        }
        _ => said.line("This isn't a git repo, so no hook was added."),
    }

    let wrote = guess.is_some() || hook.as_ref().is_some_and(hook::Plan::writes);
    say_beads(said, beads.as_ref(), wrote);

    if guess.is_some() {
        said.line("");
        said.line(
            "Next: read precedent.toml and correct anything it got wrong, then run precedent check.",
        );
    } else if hook.as_ref().is_some_and(hook::Plan::writes) {
        said.line("");
        said.line(if unusable {
            "Next: fix precedent.toml, then run precedent check."
        } else {
            "Next: run precedent check."
        });
    } else {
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
        if !changed {
            said.line("Nothing changed.");
        }
        return;
    }
    said.line(
        "In CI, run precedent check. On pull requests, also run precedent impact, with full git history.",
    );
    said.line(
        "CI needs precedent installed first. The Install part of precedent's README says how.",
    );
}

/// `wrote` is whether this run wrote anything else.
fn say_beads(said: &mut Said, beads: Option<&Beads>, wrote: bool) {
    match beads {
        None => {}
        Some(Beads::Left(why)) => said.line(why),
        Some(Beads::SetUp) => said.line(
            "Set up beads in .beads. It also told git to ignore some files on this machine, such as *.db. See .git/info/exclude.",
        ),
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
