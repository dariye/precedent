//! What git says about the folder `init` runs in.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Output;

#[derive(PartialEq, Eq)]
pub enum Git {
    /// No `.git` here or above.
    None,
    /// There is a repo, or there may be one, but git couldn't say. Holds git's own message.
    Failed(String),
    /// Inside git's own folder, or in a bare repo, where there are no working files.
    NoFiles,
    Repo(Repo),
}

#[derive(PartialEq, Eq)]
pub struct Repo {
    /// The top of the working files this folder is in.
    pub top: PathBuf,
    /// The git folder that all worktrees share.
    pub common: PathBuf,
    /// Where git looks for hooks, following `core.hooksPath`.
    pub hooks: PathBuf,
    /// This worktree's own git folder, which is the shared one in the main checkout.
    git_dir: PathBuf,
    /// Every worktree of the repo, the main one first.
    pub worktrees: Vec<PathBuf>,
    /// The first of those is a bare repo, so there is no main checkout.
    pub bare: bool,
    /// This folder from the top, empty at the top.
    prefix: String,
}

/// The lines git prints for `args`, run in `root`.
fn lines(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = run(root, args).map_err(|e| format!("git couldn't be run: {}", e.kind()))?;
    if !out.status.success() {
        return Err(format!(
            "Git said: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    match String::from_utf8(out.stdout) {
        Ok(text) => Ok(text.lines().map(str::to_string).collect()),
        Err(_) => Err("a path in this repo isn't UTF-8".to_string()),
    }
}

impl Repo {
    fn look(root: &Path) -> Result<Repo, String> {
        let absolute = "--path-format=absolute";
        let folders = lines(
            root,
            &[
                "rev-parse",
                absolute,
                "--show-toplevel",
                "--git-common-dir",
                "--git-dir",
            ],
        )?;
        let [top, common, git_dir] = folders.as_slice() else {
            return Err("git didn't say where this repo is".to_string());
        };
        let top = PathBuf::from(top);
        // From the top, because that is where a relative `core.hooksPath` starts.
        let hooks = lines(&top, &["rev-parse", absolute, "--git-path", "hooks"])?;
        let [hooks] = hooks.as_slice() else {
            return Err("git didn't say where its hooks are".to_string());
        };
        let prefix = lines(root, &["rev-parse", "--show-prefix"])?.concat();
        let listed = lines(&top, &["worktree", "list", "--porcelain"])?;
        // The entries are parted by empty lines.
        let bare = listed
            .iter()
            .take_while(|l| !l.is_empty())
            .any(|l| l == "bare");
        let worktrees = listed
            .iter()
            .filter_map(|line| line.strip_prefix("worktree "))
            .map(PathBuf::from)
            .collect();
        Ok(Repo {
            common: PathBuf::from(common),
            hooks: PathBuf::from(hooks),
            prefix: prefix.trim_end_matches('/').to_string(),
            git_dir: PathBuf::from(git_dir),
            worktrees,
            bare,
            top,
        })
    }

    /// Whether this is a worktree added to a repo, rather than its main checkout.
    pub fn is_linked(&self) -> bool {
        self.git_dir != self.common
    }

    pub fn main_checkout(&self) -> &Path {
        match self.worktrees.first() {
            // A submodule lists its git folder there, so only a linked worktree looks it up.
            Some(first) if self.is_linked() => first,
            _ => &self.top,
        }
    }

    /// The folder `init` runs in, when that is inside the repo rather than its top.
    pub fn folder(&self) -> Option<&str> {
        (!self.prefix.is_empty()).then_some(&self.prefix)
    }
}

/// Runs git in `root`.
pub fn run(root: &Path, args: &[&str]) -> io::Result<Output> {
    crate::git::command(root).args(args).output()
}

impl Git {
    pub fn look(root: &Path) -> Git {
        let inside = match run(root, &["rev-parse", "--is-inside-work-tree"]) {
            Ok(out) => out,
            Err(e) => return Git::Failed(format!("git couldn't be run: {}", e.kind())),
        };
        if inside.status.success() {
            return if inside.stdout.starts_with(b"true") {
                Repo::look(root).map_or_else(Git::Failed, Git::Repo)
            } else {
                Git::NoFiles
            };
        }
        // A folder git takes for a bare repo, which it was told not to read. It has no working
        // files to write in.
        if String::from_utf8_lossy(&inside.stderr).contains("cannot use bare repository") {
            return Git::NoFiles;
        }
        // Git answers "not a repo" and "I won't read this repo" with the same exit code.
        if !root
            .ancestors()
            .any(|a| a.join(".git").symlink_metadata().is_ok())
        {
            return Git::None;
        }
        Git::Failed(format!(
            "Git said: {}",
            String::from_utf8_lossy(&inside.stderr).trim()
        ))
    }
}
