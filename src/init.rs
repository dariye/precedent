//! `precedent init` (§23): guesses the layout, writes what is missing and adds the check to the
//! pre-commit hook. It never replaces or deletes a file. Everything is worked out first and
//! written after, so a failure while working it out writes nothing.

mod git;
mod guess;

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

    let mut wrote = false;
    match &guess {
        None => {
            said.line("precedent.toml is already here, so it was left as it is.");
            if let Err(why) = config::load(root) {
                said.line(why);
            }
        }
        Some(guess) => {
            if guess.write_decisions {
                if let Err(e) = create(&root.join("DECISIONS.md"), guess::DECISIONS.as_bytes()) {
                    return cannot_write(said, "DECISIONS.md", &e);
                }
                said.line("Wrote DECISIONS.md, an empty file for your decisions.");
            }
            if let Err(e) = create(&root.join("precedent.toml"), guess.toml.as_bytes()) {
                return cannot_write(said, "precedent.toml", &e);
            }
            wrote = true;
            for line in &guess.report {
                said.line(line);
            }
        }
    }

    if !matches!(git, Git::Repo(_)) {
        said.line("This isn't a git repo, so no hook was added.");
    }

    if wrote {
        said.line("");
        said.line("Next: read precedent.toml and correct anything it got wrong, then run precedent check.");
        said.line("In CI, run precedent check. On pull requests, also run precedent impact, with full git history.");
        said.line("precedent isn't released yet, so CI has to build it from source first.");
    } else {
        said.line("Nothing changed.");
    }
}

fn cannot_write(said: &mut Said, path: &str, e: &io::Error) {
    let why = if e.kind() == io::ErrorKind::AlreadyExists {
        "something else created it just now, and it wasn't replaced".to_string()
    } else {
        e.to_string()
    };
    said.fail(2, format!("precedent: couldn't write {path}: {why}."));
}

/// Writes a new file. One that is already there is never replaced, even if it appeared just now.
fn create(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let written = file.write_all(content);
    if written.is_err() {
        // The file is the one made just above, so removing it takes nothing away.
        let _ = fs::remove_file(path);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::create;
    use std::fs;

    // What stands between planning a write and making it is only this.
    #[test]
    fn a_file_that_appeared_in_between_is_not_replaced() {
        let dir = std::env::temp_dir().join(format!("precedent-create-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("precedent.toml");
        fs::write(&path, "theirs\n").unwrap();
        let result = create(&path, b"ours\n");
        let kept = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(result.is_err());
        assert_eq!(kept, "theirs\n");
    }
}
