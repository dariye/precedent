//! `init --tracker beads` (§14): looks at preconditions and `PATH` without writing, and runs `bd`
//! with a 30-second limit so that nothing outside the repo changes, or says why not.
//!
//! Left to itself `bd` edits the user's own settings and reports usage, and in a worktree or a
//! plain folder it writes somewhere unexpected. So it runs only at the main checkout of a git
//! repo, with reporting off and an empty home folder that is deleted afterwards.

use super::git::Git;
use crate::beads::{self, TempDir};
use crate::style::visible;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

pub(super) const DEFAULT_LIMIT: Duration = Duration::from_secs(30);

#[cfg(test)]
thread_local! {
    pub(super) static TEST_LIMIT: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

pub(super) fn time_limit() -> Duration {
    #[cfg(test)]
    if let Some(limit) = TEST_LIMIT.with(std::cell::Cell::get) {
        return limit;
    }
    DEFAULT_LIMIT
}

pub enum Beads {
    /// `bd` wasn't run, and this is why.
    Left(String),
    SetUp,
    /// What `bd` said, and whether it left a `.beads` folder behind.
    Failed {
        said: String,
        unfinished: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unavailable {
    Already,
    NoGit {
        /// `None` when `bd` is installed; `Some(has_brew)` when `bd` is missing.
        missing_brew: Option<bool>,
    },
    GitFailed,
    NoMainCheckout,
    Worktree {
        main: String,
    },
}

impl Unavailable {
    pub fn message(&self) -> String {
        match self {
            Unavailable::Already => ALREADY.to_string(),
            Unavailable::NoGit { .. } => {
                "This isn't a git repo, so no hook was added and beads wasn't set up. Run git init, then precedent init --tracker beads."
                    .to_string()
            }
            Unavailable::GitFailed => {
                "Beads wasn't set up, because git couldn't read this repo.".to_string()
            }
            Unavailable::NoMainCheckout => {
                "Beads wasn't set up, because this repo has no main checkout.".to_string()
            }
            Unavailable::Worktree { main } => format!(
                "Run precedent init --tracker beads from the main checkout, {main}, because beads keeps its files there."
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Unavailable(Unavailable),
    Missing { brew: Option<PathBuf> },
    Ready { bd: PathBuf },
}

impl Look {
    pub fn missing_note(has_brew: bool) -> String {
        if has_brew {
            "Beads isn't installed. Install it with brew install beads, then run precedent init --tracker beads. See https://github.com/gastownhall/beads"
                .to_string()
        } else {
            "Beads isn't installed. Install it from https://github.com/gastownhall/beads, then run precedent init --tracker beads."
                .to_string()
        }
    }
}

pub const ALREADY: &str = "Beads is already set up, so it was left as it is.";

fn has_beads(folder: &Path) -> bool {
    fs::symlink_metadata(folder.join(".beads")).is_ok()
}

/// Finds a regular executable file named `name` in absolute entries of `path_env`, passing over
/// empty or relative entries (so a repo's own `./bd` or `./brew` is never run), directories and
/// files without an execute bit.
pub fn find_runnable(name: &str, path_env: Option<&OsStr>) -> Option<PathBuf> {
    let path_env = path_env?;
    for dir in std::env::split_paths(path_env) {
        if !dir.is_absolute() {
            continue;
        }
        let candidate = dir.join(name);
        if fs::metadata(&candidate)
            .is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        {
            return Some(candidate);
        }
    }
    None
}

/// Checks preconditions and `PATH` without writing anything.
pub fn look(root: &Path, git: &Git, path_env: Option<&OsStr>) -> Look {
    if has_beads(root) {
        return Look::Unavailable(Unavailable::Already);
    }
    let repo = match git {
        Git::Repo(repo) => repo,
        Git::None => {
            let missing_brew = find_runnable("bd", path_env)
                .is_none()
                .then(|| find_runnable("brew", path_env).is_some());
            return Look::Unavailable(Unavailable::NoGit { missing_brew });
        }
        // `init` stops before this inside git's own folder.
        Git::Failed(_) | Git::NoFiles => return Look::Unavailable(Unavailable::GitFailed),
    };
    let main = repo.main_checkout();
    if repo.bare && !has_beads(&repo.top) {
        return Look::Unavailable(Unavailable::NoMainCheckout);
    }
    if has_beads(&repo.top) || has_beads(main) {
        return Look::Unavailable(Unavailable::Already);
    }
    if repo.is_linked() || repo.folder().is_some() {
        return Look::Unavailable(Unavailable::Worktree {
            main: visible(&main.display().to_string()),
        });
    }
    match find_runnable("bd", path_env) {
        Some(bd) => Look::Ready { bd },
        None => Look::Missing {
            brew: find_runnable("brew", path_env),
        },
    }
}

/// Runs `bd init` in `root`, stopping it if it takes longer than 30 seconds (§14, §23).
pub fn run(root: &Path, bd: &Path) -> Beads {
    let sig_guard = beads::SignalGuard::install();
    let (home, out_dir) = match (TempDir::new(), TempDir::new()) {
        (Ok(home), Ok(out_dir)) => (home, out_dir),
        (Err(e), _) | (_, Err(e)) => {
            return Beads::Failed {
                said: format!("bd couldn't be run: {}", e.kind()),
                unfinished: has_beads(root),
            };
        }
    };
    let out_path = out_dir.path().join("stdout");
    let err_path = out_dir.path().join("stderr");
    let (out_file, err_file) = match (File::create(&out_path), File::create(&err_path)) {
        (Ok(o), Ok(e)) => (o, e),
        (Err(e), _) | (_, Err(e)) => {
            return Beads::Failed {
                said: format!("bd couldn't be run: {}", e.kind()),
                unfinished: has_beads(root),
            };
        }
    };

    let mut command = beads::command_for(bd, home.path());
    command
        .args([
            "init",
            "--stealth",
            "--skip-agents",
            "--skip-hooks",
            "--init-if-missing",
            "--non-interactive",
        ])
        .current_dir(root)
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file));

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => {
            return Beads::Failed {
                said: format!("bd couldn't be run: {}", e.kind()),
                unfinished: has_beads(root),
            };
        }
    };

    let limit = time_limit();
    let started = Instant::now();
    let status = loop {
        let sig = sig_guard.caught();
        if sig != 0 {
            beads::stop_child(&mut child);
            drop(home);
            drop(out_dir);
            sig_guard.restore_and_raise(sig);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= limit {
                    beads::stop_child(&mut child);
                    return Beads::Failed {
                        said: "bd took longer than 30 seconds and was stopped.".to_string(),
                        unfinished: has_beads(root),
                    };
                }
                thread::sleep(beads::POLL_STEP);
            }
            Err(e) => {
                beads::stop_child(&mut child);
                return Beads::Failed {
                    said: format!("bd couldn't be run: {}", e.kind()),
                    unfinished: has_beads(root),
                };
            }
        }
    };
    let sig = sig_guard.caught();
    if sig != 0 {
        drop(home);
        drop(out_dir);
        sig_guard.restore_and_raise(sig);
    }

    if status.success() {
        return Beads::SetUp;
    }

    let stdout = beads::read_up_to(&out_path, beads::MAX_STDERR_BYTES).unwrap_or_default();
    let stderr = beads::read_up_to(&err_path, beads::MAX_STDERR_BYTES).unwrap_or_default();
    Beads::Failed {
        said: [first_part(&stdout), first_part(&stderr)]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        // There was none before, or `bd` wouldn't have been run.
        unfinished: has_beads(root),
    }
}

/// What a stream says, without `bd`'s own internals: those start at a `panic:` or `goroutine` line
/// or after an empty one. From a `panic:` on, only a line that says what went wrong is kept.
fn first_part(stream: &[u8]) -> String {
    let text = String::from_utf8_lossy(stream);
    let lines: Vec<&str> = text.trim().lines().collect();
    let internals = lines
        .iter()
        .position(|l| l.starts_with("panic:") || l.starts_with("goroutine "))
        .unwrap_or(lines.len());
    let (said, rest) = lines.split_at(internals);
    let said = said.join("\n");
    let said = said.split("\n\n").next().unwrap_or_default().trim_end();
    let why = rest
        .iter()
        .map(|l| l.trim_start())
        .filter(|l| l.starts_with("fatal error:") || l.starts_with("Error:"));
    std::iter::once(said)
        .filter(|part| !part.is_empty())
        .chain(why)
        .collect::<Vec<_>>()
        .join("\n")
}
