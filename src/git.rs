//! What `impact` asks the `git` command for: the commit where the branch left main, files as they
//! were there, and which files differ from it. Nothing here writes, and nothing goes to the
//! network (§7).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Main is the first of these that exists (§11). Full names, so a tag called `main` is never one.
const MAIN: [&str; 5] = [
    "refs/remotes/origin/HEAD",
    "refs/remotes/origin/main",
    "refs/remotes/origin/master",
    "refs/heads/main",
    "refs/heads/master",
];

/// The commit where this branch left main.
pub(crate) struct Base {
    pub commit: String,
    /// Main's name as a person would write it, such as `origin/main`.
    pub main: String,
}

impl Base {
    /// The commit at a fixed length, whatever the user's git settings say.
    pub fn short(&self) -> &str {
        self.commit.get(..7).unwrap_or(&self.commit)
    }
}

/// Runs git in `root`. An `Err` means it couldn't be started at all.
fn git(root: &Path, args: &[&str]) -> Result<Output, String> {
    let mut command = Command::new("git");
    // A hook sets these. In a worktree they would make git count paths from the top of the
    // repository instead of from `root`.
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_INDEX_FILE",
    ] {
        command.env_remove(name);
    }
    command
        .args(args)
        .current_dir(root)
        // A partial clone would otherwise download a missing file.
        .env("GIT_NO_LAZY_FETCH", "1")
        // Git before 2.45 ignores that, so no way of downloading is allowed either.
        .env("GIT_ALLOW_PROTOCOL", "none")
        // The one message that is read below stays in English.
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                "can't run git. Install git, or add it to your PATH, then run this again."
                    .to_string()
            } else {
                format!("can't run git: {e}.")
            }
        })
}

fn said(out: &Output) -> String {
    format!("git says: {}", String::from_utf8_lossy(&out.stderr).trim())
}

fn printed(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// What git printed, or `None` when it exited with 1, which these commands use for "there is none".
fn found(root: &Path, args: &[&str]) -> Result<Option<String>, String> {
    let out = git(root, args)?;
    match out.status.code() {
        Some(0) => Ok(Some(printed(&out))),
        Some(1) => Ok(None),
        _ => Err(said(&out)),
    }
}

/// What to say when a name is there but its commit can't be had from it.
fn damaged(name: &str, out: &Output) -> String {
    let shown = name
        .trim_start_matches("refs/remotes/")
        .trim_start_matches("refs/heads/");
    format!(
        "can't read the commit {shown} points at, so this repository may be damaged. Clone it again, then run this again. {}",
        said(out)
    )
}

/// The commit a name stands for, or `None` when there is no such name. A name whose commit can't
/// be read is an `Err`, so that no other name stands in for it.
fn commit(root: &Path, name: &str) -> Result<Option<String>, String> {
    let damaged = |out: &Output| damaged(name, out);
    let there = git(root, &["rev-parse", "--verify", "--quiet", name])?;
    // A ref file that is empty or garbled exits like a name that isn't there, and only this
    // warning tells them apart.
    if String::from_utf8_lossy(&there.stderr).contains("ignoring broken ref") {
        return Err(damaged(&there));
    }
    match there.status.code() {
        Some(0) => {}
        Some(1) => return Ok(None),
        _ => return Err(said(&there)),
    }
    let out = git(
        root,
        &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
    )?;
    if out.status.success() {
        return Ok(Some(printed(&out)));
    }
    Err(damaged(&out))
}

fn no_main(root: &Path) -> Result<String, String> {
    let remotes = git(root, &["remote"])?;
    Ok(if printed(&remotes).lines().any(|r| r == "origin") {
        "can't find a main branch to compare with. Run git fetch origin main:refs/remotes/origin/main. In CI, check out the full history (fetch-depth: 0). If your main branch has another name, run git fetch origin <branch>:refs/remotes/origin/<branch>, then git remote set-head origin <branch>."
    } else {
        "can't find a main branch to compare with. This repository has no remote called origin, so run git branch main <commit>, naming the commit to compare with."
    }
    .to_string())
}

pub(crate) fn base(root: &Path) -> Result<Base, String> {
    let inside = git(root, &["rev-parse", "--is-inside-work-tree"])?;
    if !inside.status.success() {
        return Err(
            if String::from_utf8_lossy(&inside.stderr).contains("not a git repository") {
                "this folder isn't in a git repository, so there is nothing to compare with. To list where one decision is cited, run precedent impact 7 with its number."
                    .to_string()
            } else {
                said(&inside)
            },
        );
    }
    if commit(root, "HEAD")?.is_none() {
        // A branch with no commits still names itself. One whose ref file is broken doesn't.
        let branch = git(root, &["symbolic-ref", "--quiet", "HEAD"])?;
        if !branch.status.success() {
            return Err(damaged("HEAD", &branch));
        }
        return Err(
            "this branch has no commits yet. Make your first commit, then run this again."
                .to_string(),
        );
    }
    let mut main = None;
    for name in MAIN {
        if let Some(tip) = commit(root, name)? {
            main = Some((name, tip));
            break;
        }
    }
    let Some((full, tip)) = main else {
        return Err(no_main(root)?);
    };
    // `origin/HEAD` is shown as the branch it names.
    let full = if full == MAIN[0] {
        found(root, &["symbolic-ref", "--quiet", full])?.unwrap_or_else(|| full.to_string())
    } else {
        full.to_string()
    };
    let main = full
        .trim_start_matches("refs/remotes/")
        .trim_start_matches("refs/heads/")
        .to_string();
    match found(root, &["merge-base", "HEAD", &tip])? {
        Some(commit) => Ok(Base { commit, main }),
        None => {
            let shallow = git(root, &["rev-parse", "--is-shallow-repository"])?;
            Err(if printed(&shallow) == "true" {
                format!(
                    "this clone is shallow, so the commit where the branch left {main} isn't in it. Run git fetch --unshallow. In CI, check out the full history (fetch-depth: 0)."
                )
            } else {
                format!(
                    "this branch and {main} share no commit, so there is nothing to compare. Run this on a branch made from {main}."
                )
            })
        }
    }
}

/// A word a shell takes as it stands, quoted when it has to be.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./-:".contains(c);
    if text.chars().all(plain) {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// What to say when git can't hand over a file it lists. A partial clone can download it, and
/// anywhere else it is lost.
fn lost(root: &Path, commit: &str, path: &str, out: &Output) -> Result<String, String> {
    let promisor = found(root, &["config", "--get-regexp", r"^remote\..*\.promisor$"])?;
    let short = commit.get(..7).unwrap_or(commit);
    Ok(if promisor.is_some_and(|p| p.ends_with("true")) {
        let name = word(&format!("{short}:./{path}"));
        format!(
            "can't read {path} as it was at {short}, because this clone may have left it out. Run git show {name} to download it, then run this again."
        )
    } else {
        format!(
            "can't read {path} as it was at {short}, so this repository may be damaged. Clone it again, then run this again. {}",
            said(out)
        )
    })
}

/// A path in a commit.
pub(crate) enum Then {
    Missing,
    File(Vec<u8>),
    /// The path, or a folder above it, was a link, which is named here.
    Link(String),
}

/// Reads `path`, relative to `root` with `/` between parts, as it was in `commit`. Only a path that
/// isn't there is `Missing`. Anything git can't hand over is an `Err`.
pub(crate) fn read(root: &Path, commit: &str, path: &str) -> Result<Then, String> {
    let parts: Vec<&str> = path.split('/').collect();
    for end in 1..=parts.len() {
        // `./` makes git start from this folder, not from the top of the repository.
        let here = format!("./{}", parts[..end].join("/"));
        let out = git(root, &["ls-tree", commit, "--", &here])?;
        if !out.status.success() {
            return Err(lost(root, commit, path, &out)?);
        }
        let listing = printed(&out);
        let mode = listing.split_whitespace().next();
        let last = end == parts.len();
        match mode {
            None => return Ok(Then::Missing),
            Some("120000") => return Ok(Then::Link(parts[..end].join("/"))),
            Some("040000") if !last => {}
            Some("100644" | "100755") if last => {}
            // A file where a folder should be: the path wasn't there.
            Some("100644" | "100755") => return Ok(Then::Missing),
            Some(_) => {
                return Err(format!(
                    "can't read {path} as it was at {}. It wasn't a file there. Put a file at that path on your main branch, merge it into this branch, then run this again.",
                    commit.get(..7).unwrap_or(commit)
                ));
            }
        }
    }
    let name = format!("{commit}:./{path}");
    let out = git(root, &["cat-file", "blob", &name])?;
    if !out.status.success() {
        return Err(lost(root, commit, path, &out)?);
    }
    Ok(Then::File(out.stdout))
}

/// Whether `path`, relative to `root`, is read through a link.
pub(crate) fn through_link(root: &Path, path: &str) -> bool {
    let mut at = root.to_path_buf();
    Path::new(path).components().any(|part| {
        at.push(part);
        fs::symlink_metadata(&at).is_ok_and(|m| m.is_symlink())
    })
}

/// The content id git would record for each of `files`, as paths from `top`. It writes nothing.
fn ids(top: &Path, how: &[&str], files: &[&str]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    // In batches, so the command line never gets too long.
    for batch in files.chunks(500) {
        let args = [&["hash-object"], how, &["--"], batch].concat();
        let hashed = git(top, &args)?;
        let before = out.len();
        out.extend(printed(&hashed).lines().map(str::to_string));
        if !hashed.status.success() || out.len() - before != batch.len() {
            return Err(format!(
                "can't tell which files changed. Run this again. {}",
                said(&hashed)
            ));
        }
    }
    Ok(out)
}

/// Which of `files`, relative to `root`, differ from `commit`. One that only moved doesn't. One
/// that can't be compared does, such as one read through a link or in another repository, so a
/// change is never left out.
pub(crate) fn changed<'a>(
    root: &Path,
    commit: &str,
    files: &BTreeSet<&'a str>,
) -> Result<BTreeSet<&'a str>, String> {
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    let top = fs::canonicalize(printed(&top))
        .map_err(|e| format!("can't find the top of this repository: {e}."))?;
    let listing = git(&top, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    if !listing.status.success() {
        return Err(format!(
            "can't list the files as they were at {}, so this repository may be damaged. Clone it again, then run this again. {}",
            commit.get(..7).unwrap_or(commit),
            said(&listing)
        ));
    }
    // Each regular file at the base, by path and by content id.
    let mut at_base: HashMap<&str, &str> = HashMap::new();
    let mut by_id: HashMap<&str, Vec<&str>> = HashMap::new();
    for entry in listing.stdout.split(|&b| b == 0) {
        let Some((meta, path)) = std::str::from_utf8(entry)
            .ok()
            .and_then(|e| e.split_once('\t'))
        else {
            continue;
        };
        if let [mode, _, id] = meta.split(' ').collect::<Vec<_>>()[..]
            && mode.starts_with("100")
        {
            at_base.insert(path, id);
            by_id.entry(id).or_default().push(path);
        }
    }

    let mut out = BTreeSet::new();
    let mut compared: Vec<(&'a str, String)> = Vec::new();
    for &file in files {
        let real = fs::canonicalize(root.join(file)).ok();
        let real = real
            .as_deref()
            .and_then(|r| r.strip_prefix(&top).ok())
            .and_then(Path::to_str);
        match real {
            Some(real) if !through_link(root, file) => compared.push((file, real.to_string())),
            _ => {
                out.insert(file);
            }
        }
    }
    let paths: Vec<&str> = compared.iter().map(|(_, real)| real.as_str()).collect();
    // With the repo's line ending settings applied, and as the bytes are: a file committed before
    // a setting was turned on matches only the second.
    let filtered = ids(&top, &[], &paths)?;
    let raw = ids(&top, &["--no-filters"], &paths)?;
    // Still a file under this very name, not under another case or behind a link.
    let holds = |path: &&str| {
        let full = top.join(path);
        fs::canonicalize(&full).is_ok_and(|real| real == full && real.is_file())
    };
    let nested = |path: &str| {
        let full = top.join(path);
        let mut above = full.ancestors().skip(1).take_while(|a| *a != top);
        above.any(|a| a.join(".git").exists())
    };
    for (((file, real), filtered), raw) in compared.iter().zip(&filtered).zip(&raw) {
        let now = [filtered.as_str(), raw.as_str()];
        let unchanged = match at_base.get(real.as_str()) {
            Some(id) => now.contains(id),
            // Moved: the same content was at a path that no longer holds it.
            None => {
                !nested(real)
                    && now
                        .iter()
                        .filter_map(|id| by_id.get(id))
                        .any(|paths| !paths.iter().all(holds))
            }
        };
        if !unchanged {
            out.insert(file);
        }
    }
    Ok(out)
}
