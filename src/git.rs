//! What `impact` asks the `git` command for: the commit where the branch left main, files as they
//! were there, and which files differ from it. Nothing here writes or runs a filter, and nothing
//! goes to the network (§7).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Main is the first of these that exists (§11). Full names, so a tag called `main` is never one.
pub(crate) const MAIN: [&str; 5] = [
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

/// Settings that stop a repo's own git settings from naming a program for git to run.
pub(crate) const SETTINGS: [(&str, &str); 2] = [
    ("core.fsmonitor", "false"),
    ("safe.bareRepository", "explicit"),
];

/// Variables that stop git from getting a missing file from somewhere else. A partial clone would
/// otherwise download it, by a program the repo's settings can name. Git before 2.45 ignores the
/// first, so no way of downloading is allowed either.
pub(crate) const NO_FETCH: [(&str, &str); 2] =
    [("GIT_NO_LAZY_FETCH", "1"), ("GIT_ALLOW_PROTOCOL", "none")];

/// The git command precedent runs in `root`. Every git call starts here, so that a repo's own git
/// settings can't run a program or fetch anything (§7).
pub(crate) fn command(root: &Path) -> Command {
    let mut command = Command::new("git");
    for (key, value) in SETTINGS {
        command.arg("-c").arg(format!("{key}={value}"));
    }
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
        .current_dir(root)
        .envs(NO_FETCH)
        // The messages that are read stay in English.
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    command
}

/// Runs git in `root`. An `Err` means it couldn't be started at all.
fn git(root: &Path, args: &[&str]) -> Result<Output, String> {
    command(root).args(args).output().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            "can't run git. Install git, or add it to your PATH, then run this again.".to_string()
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

/// Whether HEAD is the base, and each of `now` and each file the base holds that `listed` accepts
/// is as it was there. Paths are from `root`. One that can't be compared counts as differing.
pub(crate) fn untouched(
    root: &Path,
    base: &Base,
    now: BTreeSet<String>,
    listed: impl Fn(&Path) -> bool,
) -> Result<bool, String> {
    if commit(root, "HEAD")?.as_ref() != Some(&base.commit) {
        return Ok(false);
    }
    // Run in `root`, so the names are from there.
    let out = git(root, &["ls-tree", "-r", "-z", "--name-only", &base.commit])?;
    if !out.status.success() {
        return Err(said(&out));
    }
    let mut files = now;
    for name in out.stdout.split(|&b| b == 0).filter(|n| !n.is_empty()) {
        let Ok(name) = std::str::from_utf8(name) else {
            return Ok(false);
        };
        if listed(Path::new(name)) {
            files.insert(name.to_string());
        }
    }
    let mut held = BTreeSet::new();
    for file in &files {
        match fs::metadata(root.join(file)) {
            // A submodule or a link to a folder. A submodule's files are in `now`.
            Ok(meta) if meta.is_dir() => {}
            // Anything else, such as a named pipe, is never opened.
            Ok(meta) if meta.is_file() => {
                held.insert(file.as_str());
            }
            _ => return Ok(false),
        }
    }
    // A file git can't hash, such as one with no read permission, is `check`'s to report.
    Ok(changed(root, &base.commit, &held).is_ok_and(|c| c.is_empty()))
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
fn through_link(root: &Path, path: &str) -> bool {
    let mut at = root.to_path_buf();
    Path::new(path).components().any(|part| {
        at.push(part);
        fs::symlink_metadata(&at).is_ok_and(|m| m.is_symlink())
    })
}

/// Each file and link at a commit, by its path from the top of the repository.
#[derive(Default)]
struct Tree<'a> {
    // Links are kept apart from files. In one map, a text file holding a link's target would pass
    // for that link, and a new file holding it would pass for a moved file.
    files: HashMap<&'a str, &'a str>,
    links: HashMap<&'a str, &'a str>,
    /// The files again, by content id.
    by_id: HashMap<&'a str, Vec<&'a str>>,
}

/// Reads what `git ls-tree -r -z` printed. A path that isn't UTF-8 is left out, so it matches
/// nothing.
fn tree(listing: &[u8]) -> Tree<'_> {
    let mut tree = Tree::default();
    for entry in listing.split(|&b| b == 0) {
        let Some((meta, path)) = std::str::from_utf8(entry)
            .ok()
            .and_then(|e| e.split_once('\t'))
        else {
            continue;
        };
        match meta.split(' ').collect::<Vec<_>>()[..] {
            ["120000", _, id] => {
                tree.links.insert(path, id);
            }
            [mode, _, id] if mode.starts_with("100") => {
                tree.files.insert(path, id);
                tree.by_id.entry(id).or_default().push(path);
            }
            _ => {}
        }
    }
    tree
}

/// What a blob holds, or `None` when git can't hand it over.
fn blob(top: &Path, id: &str) -> Option<Vec<u8>> {
    let out = git(top, &["cat-file", "blob", id]).ok()?;
    out.status.success().then_some(out.stdout)
}

/// The file that `file`, which is read through a link, reaches. Only for the plain case: the file
/// itself is a link, straight to a file, and was the same link at the base. Anything harder is
/// `None`.
fn reached(top: &Path, root: &Path, file: &str, base: &Tree) -> Option<PathBuf> {
    let file = Path::new(file);
    let (folder, name) = (file.parent()?, file.file_name()?);
    if through_link(root, folder.to_str()?) {
        return None;
    }
    let folder = fs::canonicalize(root.join(folder)).ok()?;
    let link = folder.join(name);
    let target = fs::read_link(&link).ok()?;
    let id = base.links.get(link.strip_prefix(top).ok()?.to_str()?)?;
    if blob(top, id)? != target.as_os_str().as_encoded_bytes() {
        return None;
    }
    // Where the text points, if no other link is met on the way.
    let mut points = folder;
    for part in target.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                points.pop();
            }
            _ => points.push(part),
        }
    }
    fs::canonicalize(&link).ok().filter(|real| *real == points)
}

/// The content id of each of `files`, as paths from `top`, taken from the bytes as they are. No
/// filter is run and nothing is written.
fn ids(top: &Path, files: &[&str]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    // In batches, so the command line never gets too long.
    for batch in files.chunks(500) {
        let args = [&["hash-object", "--no-filters", "--"], batch].concat();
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

/// A file being compared: its name, the path from the top where its content is, and whether that
/// is by way of a link.
struct Compared<'a> {
    file: &'a str,
    real: String,
    linked: bool,
}

/// Which of `files`, relative to `root`, differ from `commit`. One that only moved doesn't. One
/// that can't be compared does, such as one in another repository, so a change is never left out.
/// With a file read through a link comes the path, from `root`, of the file it reaches, which is
/// where its old text is.
pub(crate) fn changed<'a>(
    root: &Path,
    commit: &str,
    files: &BTreeSet<&'a str>,
) -> Result<BTreeMap<&'a str, Option<String>>, String> {
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    let found = |e: io::Error| format!("can't find the top of this repository: {e}.");
    let top = fs::canonicalize(printed(&top)).map_err(found)?;
    let real_root = fs::canonicalize(root).map_err(found)?;
    let listing = git(&top, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    if !listing.status.success() {
        return Err(format!(
            "can't list the files as they were at {}, so this repository may be damaged. Clone it again, then run this again. {}",
            commit.get(..7).unwrap_or(commit),
            said(&listing)
        ));
    }
    let base = tree(&listing.stdout);

    let mut out = BTreeMap::new();
    let mut compared: Vec<Compared> = Vec::new();
    for &file in files {
        let linked = through_link(root, file);
        let real = if linked {
            reached(&top, root, file, &base)
        } else {
            fs::canonicalize(root.join(file)).ok()
        };
        let real = real.as_deref().and_then(|r| r.strip_prefix(&top).ok());
        match real.and_then(Path::to_str) {
            Some(real) => compared.push(Compared {
                file,
                real: real.to_string(),
                linked,
            }),
            None => {
                out.insert(file, None);
            }
        }
    }
    let paths: Vec<&str> = compared.iter().map(|c| c.real.as_str()).collect();
    let now = ids(&top, &paths)?;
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
    // Git may have stored plain line ends for a file that has the other kind on disk.
    let same_but_for_line_ends = |path: &str, id: &str| {
        let Ok(text) = fs::read_to_string(top.join(path)) else {
            return false;
        };
        text.contains("\r\n")
            && blob(&top, id).is_some_and(|old| old == text.replace("\r\n", "\n").into_bytes())
    };
    for (compared, now) in compared.iter().zip(&now) {
        let real = compared.real.as_str();
        let unchanged = match base.files.get(real) {
            Some(&id) => id == now || same_but_for_line_ends(real, id),
            // Moved: the same content was at a path that no longer holds it.
            None => {
                !compared.linked
                    && !nested(real)
                    && base
                        .by_id
                        .get(now.as_str())
                        .is_some_and(|paths| !paths.iter().all(holds))
            }
        };
        if unchanged {
            continue;
        }
        let reaches = compared.linked.then(|| top.join(real));
        let reaches = reaches
            .as_deref()
            .and_then(|r| r.strip_prefix(&real_root).ok())
            .and_then(Path::to_str);
        out.insert(compared.file, reaches.map(str::to_string));
    }
    Ok(out)
}
