//! What git says about the folder `init` runs in.

use std::io;
use std::path::Path;
use std::process::{Command, Output, Stdio};

pub enum Git {
    /// No `.git` here or above.
    None,
    /// There is a repo, or there may be one, but git couldn't say. Holds git's own message.
    Failed(String),
    Repo(Repo),
}

pub struct Repo {}

/// Runs git in `root`, without the variables a hook sets, which would point it at another repo.
pub fn run(root: &Path, args: &[&str]) -> io::Result<Output> {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .stdin(Stdio::null())
        .output()
}

impl Git {
    pub fn look(root: &Path) -> Git {
        let inside = match run(root, &["rev-parse", "--is-inside-work-tree"]) {
            Ok(out) => out,
            Err(e) => return Git::Failed(format!("git couldn't be run: {e}")),
        };
        if inside.status.success() && inside.stdout.starts_with(b"true") {
            return Git::Repo(Repo {});
        }
        // Git answers "not a repo" and "I won't read this repo" with the same exit code.
        if !inside.status.success()
            && !root
                .ancestors()
                .any(|a| a.join(".git").symlink_metadata().is_ok())
        {
            return Git::None;
        }
        let said = String::from_utf8_lossy(&inside.stderr).trim().to_string();
        Git::Failed(if said.is_empty() {
            "this folder has no working files, because it is inside git's own folder".to_string()
        } else {
            said
        })
    }
}
