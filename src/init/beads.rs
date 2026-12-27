//! `init --beads` (§14): runs `bd` so that nothing outside the repo changes, or says why not.
//!
//! Left to itself `bd` edits the user's own settings and reports usage, and in a worktree or a
//! plain folder it writes somewhere unexpected. So it runs only at the main checkout of a git
//! repo, with reporting off and an empty home folder that is deleted afterwards.

use super::git::Git;
use crate::git;
use crate::style::visible;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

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

pub const ALREADY: &str = "Beads is already set up, so it was left as it is.";
const MISSING: &str = "Beads isn't installed. Install it with brew install beads, then run precedent init --beads again. See https://github.com/gastownhall/beads";

fn has_beads(folder: &Path) -> bool {
    fs::symlink_metadata(folder.join(".beads")).is_ok()
}

pub fn setup(root: &Path, git: &Git) -> Beads {
    if has_beads(root) {
        return Beads::Left(ALREADY.to_string());
    }
    let repo = match git {
        Git::Repo(repo) => repo,
        Git::None => {
            return Beads::Left(
                "This isn't a git repo, so beads wasn't set up. Run git init, then precedent init --beads."
                    .to_string(),
            );
        }
        // `init` stops before this inside git's own folder.
        Git::Failed(_) | Git::NoFiles => {
            return Beads::Left(
                "Beads wasn't set up, because git couldn't read this repo.".to_string(),
            );
        }
    };
    let main = repo.main_checkout();
    if repo.bare && !has_beads(&repo.top) {
        return Beads::Left(
            "Beads wasn't set up, because this repo has no main checkout.".to_string(),
        );
    }
    if has_beads(&repo.top) || has_beads(main) {
        return Beads::Left(ALREADY.to_string());
    }
    if repo.is_linked() || repo.folder().is_some() {
        return Beads::Left(format!(
            "Run precedent init --beads from the main checkout, {}, because beads keeps its files there.",
            visible(&main.display().to_string())
        ));
    }
    match run(root) {
        Ok(out) if out.status.success() => Beads::SetUp,
        Ok(out) => Beads::Failed {
            said: [first_part(&out.stdout), first_part(&out.stderr)]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
            // There was none before, or `bd` wouldn't have been run.
            unfinished: has_beads(root),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Beads::Left(MISSING.to_string()),
        Err(e) => Beads::Failed {
            said: format!("bd couldn't be run: {}", e.kind()),
            unfinished: has_beads(root),
        },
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

/// An empty folder to be `bd`'s home, removed when it goes out of scope.
struct Home(PathBuf);

impl Home {
    fn new() -> io::Result<Home> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path =
            std::env::temp_dir().join(format!("precedent-bd-{}-{nanos}", std::process::id()));
        // Fails if it is there already, so it is certainly empty and nobody else's.
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Home(path))
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(root: &Path) -> io::Result<Output> {
    let home = Home::new()?;
    let mut command = Command::new("bd");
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
        .stdin(Stdio::null());
    // Any of these could point bd, or the git it calls, at files outside the repo.
    for (name, _) in std::env::vars_os() {
        let name_text = name.to_string_lossy();
        if ["BD_", "BEADS_", "DOLT_", "GIT_"]
            .iter()
            .any(|p| name_text.starts_with(p))
        {
            command.env_remove(&name);
        }
    }
    // The git that bd runs gets the settings precedent's own git gets (§7).
    command.env("GIT_CONFIG_COUNT", git::SETTINGS.len().to_string());
    for (n, (key, value)) in git::SETTINGS.iter().enumerate() {
        command.env(format!("GIT_CONFIG_KEY_{n}"), key);
        command.env(format!("GIT_CONFIG_VALUE_{n}"), value);
    }
    command.envs(git::NO_FETCH);
    command.env("BD_DISABLE_METRICS", "1");
    for name in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
    ] {
        command.env(name, &home.0);
    }
    command.output()
}
