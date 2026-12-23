//! `precedent init` (§23): guesses the layout, writes what is missing and adds the check to the
//! pre-commit hook. It never replaces or deletes a file. Everything is worked out first and
//! written after, so a failure while working it out writes nothing.

mod git;
mod guess;
mod hook;
mod write;

use crate::config;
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
        self.code = code;
    }
}

pub fn run(_beads: bool) -> ExitCode {
    let mut said = Said::default();
    match std::env::current_dir() {
        Ok(root) => setup(&root, &mut said),
        Err(e) => said.fail(2, format!("precedent: can't tell which folder this is: {e}")),
    }
    // A reader that stops early is not a reason to change the result.
    let _ = io::stdout().lock().write_all(said.out.as_bytes());
    let _ = io::stderr().lock().write_all(said.err.as_bytes());
    ExitCode::from(said.code)
}

fn setup(root: &Path, said: &mut Said) {
    let git = Git::look(root);
    let kept = fs::symlink_metadata(root.join("precedent.toml")).is_ok();
    let guess = if kept {
        None
    } else {
        match guess::look(root, &git) {
            Ok(guess) => Some(guess),
            Err(why) => return said.fail(2, format!("precedent: {why}")),
        }
    };
    let hook = match &git {
        Git::Repo(repo) => match hook::plan(root, repo) {
            Ok(plan) => Some(plan),
            Err(why) => return said.fail(2, format!("precedent: {why}")),
        },
        _ => None,
    };

    match &guess {
        None => {
            said.line("precedent.toml is already here, so it was left as it is.");
            if let Err(why) = config::load(root) {
                said.line(why);
            }
        }
        Some(guess) => {
            if guess.write_decisions {
                let path = root.join("DECISIONS.md");
                if let Err(e) = write::create(&path, guess::DECISIONS.as_bytes(), 0o666) {
                    return cannot_write(said, "DECISIONS.md", &e);
                }
                said.line("Wrote DECISIONS.md, an empty file for your decisions.");
            }
            let path = root.join("precedent.toml");
            if let Err(e) = write::create(&path, guess.toml.as_bytes(), 0o666) {
                return cannot_write(said, "precedent.toml", &e);
            }
            for line in &guess.report {
                said.line(line);
            }
        }
    }

    match (&git, &hook) {
        (_, Some(hook)) => {
            if let Err(e) = hook.apply() {
                return cannot_write(said, &hook.path().display().to_string(), &e);
            }
            for line in &hook.says {
                said.line(line);
            }
        }
        (Git::Failed(why), _) => {
            said.line(why);
            said.line("The hook was left alone because git couldn't read this repo.");
        }
        _ => said.line("This isn't a git repo, so no hook was added."),
    }

    if guess.is_some() {
        said.line("");
        said.line(
            "Next: read precedent.toml and correct anything it got wrong, then run precedent check.",
        );
    } else if hook.as_ref().is_some_and(hook::Plan::writes) {
        said.line("");
        said.line("Next: run precedent check.");
    } else {
        return said.line("Nothing changed.");
    }
    said.line(
        "In CI, run precedent check. On pull requests, also run precedent impact, with full git history.",
    );
    said.line("precedent isn't released yet, so CI has to build it from source first.");
}

fn cannot_write(said: &mut Said, path: &str, e: &io::Error) {
    let why = if e.kind() == io::ErrorKind::AlreadyExists {
        "something else created it just now, and it wasn't replaced".to_string()
    } else {
        e.to_string()
    };
    said.fail(2, format!("precedent: couldn't write {path}: {why}."));
}
