//! The marked block in `pre-commit` (§23): where it goes, and what is said about it.

use super::git::{self, Repo};
use super::write;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Quiet on a pass. `-e` and `-L` rather than `-f`, so that a `precedent.toml` that is a folder
/// or a broken link reaches `check` and stops the commit.
const BLOCK: &str = r#"# >>> precedent
# Added by precedent init. Checks the decisions and what cites them before each commit.
if [ ! -e precedent.toml ] && [ ! -L precedent.toml ]; then
  echo "precedent: no precedent.toml on this branch, so nothing was checked." >&2
elif ! command -v precedent >/dev/null 2>&1; then
  echo "precedent: not installed, so nothing was checked." >&2
elif ! precedent_out=$(precedent check 2>&1); then
  printf '%s\n' "$precedent_out" >&2
  echo "precedent: the commit was stopped. Fix what is listed above and commit again." >&2
  exit 1
fi
# <<< precedent
"#;

const BEGIN: &str = "# >>> precedent";
const END: &str = "# <<< precedent";

enum Change {
    New(Vec<u8>),
    Add { before: Vec<u8>, after: Vec<u8> },
}

/// What to do about the hook, worked out before anything is written.
pub struct Plan {
    path: PathBuf,
    change: Option<Change>,
    /// What to say once the change, if there is one, is made.
    pub says: Vec<String>,
}

/// Which of the block's marks are in a file.
#[derive(PartialEq)]
enum Marks {
    Neither,
    Both,
}

fn marks(content: &[u8]) -> Marks {
    let has = |mark: &str| {
        content
            .split(|&b| b == b'\n')
            .any(|line| line.trim_ascii() == mark.as_bytes())
    };
    if has(BEGIN) && has(END) {
        Marks::Both
    } else {
        Marks::Neither
    }
}

/// The file with the block right after its first line.
fn with_block(content: &[u8]) -> Vec<u8> {
    let end = content.iter().position(|&b| b == b'\n');
    let (first, rest) = content.split_at(end.map_or(content.len(), |i| i + 1));
    let newline: &[u8] = if end.is_some() { b"" } else { b"\n" };
    [first, newline, BLOCK.as_bytes(), rest].concat()
}

/// A path as it is shown: from the folder `init` runs in when it is under it.
fn shown(root: &Path, path: &Path) -> String {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let folder = path.parent().map(real);
    let full = match (folder, path.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => path.to_path_buf(),
    };
    full.strip_prefix(real(root))
        .unwrap_or(path)
        .display()
        .to_string()
}

/// A word as the shell reads it back.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-/+".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

pub fn plan(root: &Path, repo: &Repo) -> Result<Plan, String> {
    let path = repo.hooks.join("pre-commit");
    let name = shown(root, &path);
    let content = match fs::read(&path) {
        Ok(content) => Some(content),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("can't read {name}: {e}.")),
    };
    let runs = fs::metadata(&path).map_or(true, |m| m.permissions().mode() & 0o111 != 0);
    let off = format!(
        "isn't executable. To turn it on, run chmod +x {}.",
        word(&name)
    );
    let (change, says) = match content {
        None => (
            Some(Change::New(with_block(b"#!/bin/sh\n"))),
            format!("Added precedent check to {name}. It runs before each commit."),
        ),
        Some(content) if marks(&content) == Marks::Both => (
            None,
            if runs {
                format!("{name} already runs precedent check.")
            } else {
                format!("{name} has the check, but git skips it because it {off}")
            },
        ),
        Some(before) => (
            Some(Change::Add {
                after: with_block(&before),
                before,
            }),
            if runs {
                format!("Added precedent check to {name}. It runs before each commit.")
            } else {
                format!("Added precedent check to {name}, but git skips that hook because it {off}")
            },
        ),
    };
    let mut says = vec![says];
    if change.is_some() && is_shared(repo, &path) {
        says.push(format!("Commit {name} so others get it too."));
    }
    Ok(Plan { path, change, says })
}

/// Whether the hook is a file that goes into git, so it has to be committed to reach anyone else.
fn is_shared(repo: &Repo, path: &Path) -> bool {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let Some(folder) = path.parent().map(real) else {
        return false;
    };
    folder.starts_with(real(&repo.top))
        && !folder.starts_with(real(&repo.common))
        && git::run(
            &repo.top,
            &["check-ignore", "-q", "--", &path.display().to_string()],
        )
        .is_ok_and(|out| out.status.code() == Some(1))
}

impl Plan {
    pub fn writes(&self) -> bool {
        self.change.is_some()
    }

    pub fn apply(&self) -> io::Result<()> {
        match &self.change {
            None => Ok(()),
            Some(Change::New(content)) => {
                if let Some(folder) = self.path.parent() {
                    fs::create_dir_all(folder)?;
                }
                write::create(&self.path, content, 0o777)
            }
            Some(Change::Add { before, after }) => write::replace(&self.path, before, after),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}
