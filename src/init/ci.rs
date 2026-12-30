//! `init --ci` (§23): the GitHub Actions workflow, worked out before anything is written. It never
//! writes through a link or over a file, and it leaves every workflow that is there alone.

use super::git::{self, Git, Repo};
use super::{hook, write};
use crate::git::MAIN;
use crate::style::visible;
use std::fs;
use std::io;
use std::path::Path;

pub const PATH: &str = ".github/workflows/precedent.yml";
/// The folders above it, each inside the one before.
const FOLDERS: [&str; 2] = [".github", ".github/workflows"];
/// The one text of the workflow, which `docs/setup.md` shows too.
const TEMPLATE: &str = include_str!("precedent.yml");

#[derive(PartialEq, Eq)]
pub enum Plan {
    /// Nothing is written, and this is why.
    Leave(String),
    /// The text of the new workflow, and the branch it checks pushes to.
    Write { text: String, branch: String },
}

impl Plan {
    /// One-line summary for the setup preview screen.
    pub fn preview(&self, offer_choose: bool) -> String {
        match self {
            Plan::Write { .. } if offer_choose => "off, press c to add it".to_string(),
            Plan::Write { .. } => "off".to_string(),
            Plan::Leave(why) => {
                if let Some(before) =
                    why.strip_suffix(" already runs precedent check, so no workflow was written.")
                {
                    format!("already runs precedent check in {before}")
                } else if why.contains("doesn't run precedent check") {
                    format!("left alone, {PATH} is already here")
                } else if let Some((before, _)) = why.split_once(", so no workflow was written.") {
                    format!("left alone, {before}")
                } else if why.contains("can't be written safely into a workflow") {
                    "left out, the main branch name can't go in a workflow".to_string()
                } else if why.contains("can't tell which branch is the main one") {
                    "left out, git can't tell which branch is main".to_string()
                } else {
                    "left out, can't write a workflow here".to_string()
                }
            }
        }
    }
}

/// Why there is no workflow, with what to run in CI by hand.
fn by_hand(why: &str) -> Plan {
    Plan::Leave(format!(
        "No workflow was written, because {why}\nIn CI, run these in this folder, with full git history:\n  precedent check\n  precedent impact, on pull requests\nCI needs precedent installed first. The Install part of precedent's README says how."
    ))
}

pub fn plan(root: &Path, git: &Git) -> Plan {
    let repo = match git {
        Git::Repo(repo) => repo,
        Git::None => {
            return by_hand("this isn't a git repo. Run git init, then precedent init --ci.");
        }
        Git::Failed(_) | Git::NoFiles => return by_hand("git couldn't read this repo."),
    };
    if repo.folder().is_some() {
        return by_hand(
            "this folder is inside a bigger git repo, and GitHub reads workflows only at its top.",
        );
    }
    if let Some(why) = in_the_way(root).or_else(|| already(root)) {
        return Plan::Leave(why);
    }
    match branch(repo) {
        Some(branch) if unsafe_name(&branch) => by_hand(&format!(
            "the name of the main branch, {}, can't be written safely into a workflow. Rename the branch, then run precedent init --ci again.",
            visible(&branch)
        )),
        Some(branch) => Plan::Write {
            text: workflow(&branch),
            branch: visible(&branch),
        },
        None => by_hand(
            "git can't tell which branch is the main one. Check out a branch, then run precedent init --ci again.",
        ),
    }
}

/// What on the way to the workflow is a link or not what it should be.
fn in_the_way(root: &Path) -> Option<String> {
    for path in FOLDERS.into_iter().chain([PATH]) {
        let meta = match fs::symlink_metadata(root.join(path)) {
            Ok(meta) => meta,
            // Nothing below it is there either.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => return Some(unreadable(path, &e)),
        };
        let what = if meta.is_symlink() {
            "is a link"
        } else if path != PATH && !meta.is_dir() {
            "isn't a folder"
        } else if path == PATH && !meta.is_file() {
            "isn't a file"
        } else {
            continue;
        };
        let next = if path == PATH {
            "Remove or rename it"
        } else {
            "Make it a real folder"
        };
        return Some(format!(
            "{path} {what}, so no workflow was written. {next}, then run precedent init --ci again."
        ));
    }
    None
}

fn unreadable(path: &str, e: &io::Error) -> String {
    format!(
        "{path} can't be read ({}), so no workflow was written. Make it readable, then run precedent init --ci again.",
        e.kind()
    )
}

/// The line without the comment on it: from a `#` after a space that no quotes hold. A quote starts
/// only where a word does, so the one in `don't` is none, and one that never closes keeps the rest.
fn code(line: &[u8]) -> &[u8] {
    let mut quote = None;
    let mut at = 0;
    while at < line.len() {
        let before = at.checked_sub(1).map(|i| line[i]);
        match (quote, line[at]) {
            (None | Some(b'"'), b'\\') => at += 1,
            (Some(b'\''), b'\'') if line.get(at + 1) == Some(&b'\'') => at += 1,
            (Some(open), b) if b == open => quote = None,
            (None, b @ (b'"' | b'\'')) if before.is_none_or(|p| b" \t=:([{,$".contains(&p)) => {
                quote = Some(b);
            }
            (None, b'#') if before.is_none_or(|p| p.is_ascii_whitespace()) => return &line[..at],
            _ => {}
        }
        at += 1;
    }
    line
}

/// Whether a line holds `precedent check` as whole words outside a comment.
fn runs_check(text: &[u8]) -> bool {
    let part = |b: Option<&u8>| b.is_some_and(|&b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    const CHECK: &[u8] = b"precedent check";
    text.split(|&b| b == b'\n').map(code).any(|line| {
        line.windows(CHECK.len()).enumerate().any(|(at, found)| {
            found == CHECK
                && !part(at.checked_sub(1).and_then(|i| line.get(i)))
                && !part(line.get(at + CHECK.len()))
        })
    })
}

/// What to say when a workflow runs the check already, or the file's name is taken.
fn already(root: &Path) -> Option<String> {
    let folder = FOLDERS[1];
    let entries = match fs::read_dir(root.join(folder)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => return Some(unreadable(folder, &e)),
    };
    let mut running = Vec::new();
    // Each might run the check, so none may be passed over.
    let mut unread = Vec::new();
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(e) => return Some(unreadable(folder, &e)),
        };
        let yaml = path.extension().is_some_and(|e| e == "yml" || e == "yaml");
        let Some(name) = path.file_name().filter(|_| yaml) else {
            continue;
        };
        let name = name.to_string_lossy().into_owned();
        // A named pipe would block for ever, so only a regular file is opened.
        let text = match fs::metadata(&path) {
            Ok(meta) if meta.is_file() => fs::read(&path),
            Ok(_) => continue,
            Err(e) => Err(e),
        };
        match text {
            Ok(text) if runs_check(&text) => running.push(name),
            Ok(_) => {}
            // A link to nothing is no workflow.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => unread.push((name, e)),
        }
    }
    running.sort();
    unread.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some(name) = running.first() {
        let name = visible(name);
        return Some(format!(
            "{folder}/{name} already runs precedent check, so no workflow was written."
        ));
    }
    if let Some((name, e)) = unread.first() {
        return Some(unreadable(&format!("{folder}/{}", visible(name)), e));
    }
    fs::symlink_metadata(root.join(PATH)).is_ok().then(|| {
        format!(
            "{PATH} doesn't run precedent check, and it was left as it is. To have init write its own, rename that file and run precedent init --ci again."
        )
    })
}

/// The first line git prints for `args`, when it succeeds and it is UTF-8.
fn answer(repo: &Repo, args: &[&str]) -> Option<String> {
    let out = git::run(&repo.top, args).ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status
        .success()
        .then(|| text.lines().next().unwrap_or_default().to_string())
}

/// The main branch, or the current one when the repo has no main. Main is what `impact` looks
/// for, in the same order (§11).
fn branch(repo: &Repo) -> Option<String> {
    let exists = |name: &str| answer(repo, &["show-ref", "--verify", "--quiet", name]).is_some();
    let short = |full: &str| {
        ["refs/remotes/origin/", "refs/heads/"]
            .iter()
            .find_map(|prefix| full.strip_prefix(prefix))
            .map(str::to_string)
    };
    // `origin/HEAD` can outlive the branch it names, and only one that exists counts.
    let named = answer(repo, &["symbolic-ref", "--quiet", MAIN[0]]).filter(|name| exists(name));
    let there = named.or_else(|| {
        MAIN[1..]
            .iter()
            .find(|name| exists(name))
            .map(ToString::to_string)
    });
    match there {
        Some(name) => short(&name),
        None => short(&answer(repo, &["symbolic-ref", "--quiet", "HEAD"])?),
    }
}

/// A name that would not come through as itself: YAML can't hold some characters, GitHub reads
/// `${{` as the start of an expression, and git would take a leading `-` for a flag.
fn unsafe_name(branch: &str) -> bool {
    let odd = |c: char| c.is_control() || "\u{2028}\u{2029}\u{fffe}\u{ffff}".contains(c);
    branch.starts_with('-') || branch.contains("${{") || branch.contains(odd)
}

/// The workflow for a main branch of this name. The name is text from the repo, so it is escaped
/// for each place it goes: a branch filter in YAML, and a shell line that GitHub reads first.
fn workflow(branch: &str) -> String {
    // `+` and `!` are pattern characters in a filter. Git allows no other one in a name.
    let filter = branch.replace('+', r"\+").replace('!', r"\!");
    let yaml = format!("'{}'", filter.replace('\'', "''"));
    // `impact` finds these two without being told.
    let set_head = if matches!(branch, "main" | "master") {
        String::new()
    } else {
        let shell = hook::quoted(branch);
        format!(
            "      - name: Tell git which branch is main\n        run: |\n          git remote set-head origin {shell}\n"
        )
    };
    // The name goes in after the version, and only a whole line can be taken for the last mark.
    TEMPLATE
        .replace("@VERSION@", env!("CARGO_PKG_VERSION"))
        .replace("@BRANCH@", &yaml)
        .replace("@SET_HEAD@\n", &set_head)
}

/// Writes the workflow, making the folders above it one at a time.
pub fn write(root: &Path, text: &str) -> io::Result<()> {
    for folder in FOLDERS {
        let folder = root.join(folder);
        match fs::create_dir(&folder) {
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    && fs::symlink_metadata(&folder)?.is_dir() => {}
            made => made?,
        }
    }
    write::create(&root.join(PATH), text.as_bytes(), 0o666)
}
