//! The marked block in `pre-commit` (§23): where it goes, when the hook is left alone, and what
//! is said about it.

use super::git::{self, Repo};
use super::write;
use super::zero;
use crate::style::visible;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The block's two marks and what sits between them, now and in earlier releases (§23).
struct Block {
    begin: String,
    end: String,
    text: String,
    older: String,
}

/// The block, for the top of a repo or, printed only, for a folder inside one.
///
/// It checks the files on disk, so on a pass it says when a tracked file differs from what is
/// staged, and is quiet otherwise. `diff-files` never writes the index. `-e` and `-L` rather than
/// `-f`, so that a `precedent.toml` that is a folder or a broken link reaches `check` and stops the
/// commit.
fn block(folder: Option<&str>) -> Block {
    let mark = folder.map(|f| format!(" in {f}")).unwrap_or_default();
    let begin = format!("# >>> precedent{mark}");
    let end = format!("# <<< precedent{mark}");
    let checks = folder.map(|f| format!(" in {f}")).unwrap_or_default();
    let toml = folder.map_or("precedent.toml".to_string(), |f| {
        format!("{}/precedent.toml", quoted(f))
    });
    let run = folder.map_or("precedent check".to_string(), |f| {
        format!("(cd ./{} && precedent check)", quoted(f))
    });
    let enter = folder.map_or(String::new(), |f| format!("cd ./{} && ", quoted(f)));
    let none = match folder {
        None => "echo \"precedent: no precedent.toml on this branch, so nothing was checked.\""
            .to_string(),
        Some(f) => format!(
            "printf '%s\\n' {}",
            quoted(&format!(
                "precedent: no {f}/precedent.toml on this branch, so nothing was checked."
            ))
        ),
    };
    let frame = |check_lines: &str| {
        format!(
            r#"{begin}
# Added by precedent init. Checks the decisions{checks} and what cites them before each commit.
if [ ! -e {toml} ] && [ ! -L {toml} ]; then
  {none} >&2
elif ! command -v precedent >/dev/null 2>&1; then
  echo "precedent: not installed, so nothing was checked." >&2
{check_lines}
  echo "precedent: the commit was stopped. Fix what is listed above and commit again." >&2
  exit 1
else
  git diff-files --quiet --ignore-submodules || echo "precedent: some changes aren't staged, and it checked your files as they are on disk." >&2
fi
{end}
"#
        )
    };
    let text = frame(&format!(
        "elif ! {run} >/dev/null 2>&1; then\n  {run} >&2 || true"
    ));
    let older = frame(&format!(
        "elif ! precedent_out=$({enter}precedent check 2>&1); then\n  printf '%s\\n' \"$precedent_out\" >&2"
    ));
    Block {
        begin,
        end,
        text,
        older,
    }
}

/// A word the shell reads back as `text`, whatever it holds.
pub(super) fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The same, bare when nothing in it needs quoting.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-/+".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else {
        quoted(text)
    }
}

#[derive(PartialEq, Eq)]
enum Change {
    New(Vec<u8>),
    Add { before: Vec<u8>, after: Vec<u8> },
}

/// What to do about the hook, worked out before anything is written.
#[derive(PartialEq, Eq)]
pub struct Plan {
    path: PathBuf,
    change: Option<Change>,
    /// The hook and what it now does, once the change is made.
    pub added: Option<(String, String)>,
    /// What was left as it is and why, one item each.
    pub left: Vec<String>,
    pub notes: Vec<String>,
    /// What is still to do.
    pub next: Vec<String>,
    /// Whether `precedent check` will run on commits once this plan is applied.
    pub checks_commits: bool,
    /// Steps for guided setup's `Next` list (either `next` or a one-line pointer to `Left alone`).
    pub guide_next: Vec<String>,
    /// Mark, shown path and one-line summary for the setup preview screen.
    pub preview: (char, String, String),
}

#[derive(PartialEq)]
enum Marks {
    Neither,
    Whole,
    Part,
    Muddled,
}

fn marks(content: &[u8], block: &Block) -> Marks {
    let lines = |mark: &str| -> Vec<usize> {
        content
            .split(|&b| b == b'\n')
            .enumerate()
            .filter(|(_, line)| line.trim_ascii() == mark.as_bytes())
            .map(|(i, _)| i)
            .collect()
    };
    match (lines(&block.begin).as_slice(), lines(&block.end).as_slice()) {
        ([], []) => Marks::Neither,
        ([begin], [end]) if begin < end => Marks::Whole,
        ([_], []) | ([], [_]) => Marks::Part,
        _ => Marks::Muddled,
    }
}

/// The lines without their indent. Someone who pastes what `init` printed may keep its indent.
fn unindented(content: &[u8]) -> Vec<&[u8]> {
    let blank = |b: &u8| *b == b' ' || *b == b'\t';
    content
        .split(|&b| b == b'\n')
        .map(|line| &line[line.iter().take_while(|b| blank(b)).count()..])
        .collect()
}

/// Whether what sits between the marks is what `init` writes, now or in earlier releases (§23).
fn as_written(content: &[u8], block: &Block) -> bool {
    let lines = unindented(content);
    [&block.text, &block.older].into_iter().any(|known| {
        let ours = unindented(known.trim_end().as_bytes());
        lines.windows(ours.len()).any(|window| window == ours)
    })
}

/// Whether nothing that runs comes before the block, other folders' blocks aside.
fn comes_first(content: &[u8], block: &Block) -> bool {
    let mut in_another = false;
    for line in unindented(content) {
        if line.trim_ascii_end() == block.begin.as_bytes() {
            break;
        }
        if line.starts_with(b"# >>> precedent") {
            in_another = true;
        } else if line.starts_with(b"# <<< precedent") {
            in_another = false;
        } else if !(in_another || line.is_empty() || line.starts_with(b"#")) {
            return false;
        }
    }
    true
}

/// Whether the file is a script for one of the shells the block is written for.
fn is_shell(content: &[u8]) -> bool {
    let Some(rest) = content.strip_prefix(b"#!") else {
        return false;
    };
    let mut words = rest
        .split(|&b| b == b'\n')
        .next()
        .unwrap_or_default()
        .split(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty());
    let Some(path) = words.next() else {
        return false;
    };
    let mut program = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
    if program == b"env" {
        match words.find(|w| !w.starts_with(b"-") && !w.contains(&b'=')) {
            Some(word) => program = word,
            None => return false,
        }
    }
    [&b"sh"[..], b"bash", b"dash", b"ksh", b"zsh"].contains(&program)
}

/// The file with the block right after its first line.
fn with_block(content: &[u8], block: &Block) -> Vec<u8> {
    let end = content.iter().position(|&b| b == b'\n');
    let (first, rest) = content.split_at(end.map_or(content.len(), |i| i + 1));
    let newline: &[u8] = if end.is_some() { b"" } else { b"\n" };
    [first, newline, block.text.as_bytes(), rest].concat()
}

/// A path with its links followed, as far as it exists. `None` when it can't be told where it
/// would be, such as below a link that points at nothing.
fn real(path: &Path) -> Option<PathBuf> {
    if let Ok(real) = fs::canonicalize(path) {
        return Some(real);
    }
    if fs::symlink_metadata(path).is_ok() {
        return None;
    }
    Some(real(path.parent()?)?.join(path.file_name()?))
}

/// Whether a folder is under the git folder or one of the worktrees.
fn inside(repo: &Repo, folder: &Path) -> bool {
    real(folder).is_some_and(|folder| {
        std::iter::once(&repo.common)
            .chain(&repo.worktrees)
            .filter_map(|root| fs::canonicalize(root).ok())
            .any(|root| folder.starts_with(root))
    })
}

/// A path as it is shown: from the folder `init` runs in when it is under it.
fn shown(root: &Path, path: &Path) -> String {
    let full = match (path.parent().and_then(real), path.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => path.to_path_buf(),
    };
    let root = real(root).unwrap_or_else(|| root.to_path_buf());
    let shown = full.strip_prefix(root).unwrap_or(path);
    visible(&shown.display().to_string())
}

/// What is at the hook's path.
enum Found {
    Nothing,
    File(Vec<u8>),
    /// Something that can't be read as a hook, and why.
    Other(String),
}

fn found(path: &Path) -> Found {
    let other = |e: io::Error| Found::Other(format!("can't be read ({})", e.kind()));
    match fs::metadata(path) {
        // A named pipe would block for ever, so only a regular file is opened.
        Ok(meta) if !meta.is_file() => Found::Other("isn't a file".to_string()),
        Ok(_) => fs::read(path).map_or_else(other, Found::File),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Found::Nothing,
        Err(e) => other(e),
    }
}

/// The lines for someone to paste, under why and `intro`.
fn to_paste(why: String, intro: String, block: &Block) -> String {
    let mut says = format!("{why}\n{intro}");
    for line in block.text.lines() {
        says.push_str("\n  ");
        says.push_str(line);
    }
    says
}

/// What to do about a hook that has none of the block: the change to make, or what to say and
/// how the setup preview describes it.
enum Without {
    Write(Change),
    Leave {
        said: String,
        short: &'static str,
        guide_step: String,
    },
}

/// What to do about a hook that has none of the block.
fn without_block(
    root: &Path,
    repo: &Repo,
    path: &Path,
    content: Option<&[u8]>,
    block: &Block,
) -> Without {
    let name = shown(root, path);
    let husky = is_husky(repo);
    let folder = repo.folder();
    let after_first = || match content {
        Some(_) => format!("paste these lines after the first line of {name}:"),
        None => format!(
            "create {name} with #!/bin/sh as its first line, make it executable, and add these lines:"
        ),
    };
    let shown_folder = folder.map(visible);
    // The folder's name in the lines to paste is shown as text too.
    let pasted = self::block(shown_folder.as_deref());
    let leave =
        |why: String, intro: String, short: &'static str, guide_step: String| Without::Leave {
            said: to_paste(why, intro, &pasted),
            short,
            guide_step,
        };

    // Husky's own file needs no first line, because husky runs it with sh.
    let what = shown_folder
        .as_ref()
        .map(|f| format!(" in {f}"))
        .unwrap_or_default();
    let script = content.filter(|_| !husky);
    if script.is_some_and(|c| !is_shell(c)) {
        return Without::Leave {
            said: format!(
                "{name} isn't a shell script, so it was left alone. Make it run precedent check{what} and stop the commit if that fails."
            ),
            short: "left alone, not a shell script",
            guide_step: format!(
                "Make {name} run precedent check{what} and stop the commit if that fails."
            ),
        };
    }
    if script.is_some_and(zero::may_pass_itself_on) {
        return leave(
            format!(
                "{name} uses $0 in a way that could pass it to another program, so it was left alone. If another program reads the file, make that program run precedent check{what} and stop the commit if it fails."
            ),
            format!(
                "If only the shell reads it, paste these lines after the first line of {name}:"
            ),
            "left alone, may pass itself to another program",
            format!(
                "Make {name} run precedent check{what}, or add the lines above if only the shell reads it."
            ),
        );
    }
    if folder.is_some() {
        let how = match content {
            Some(_) => format!("add these lines after the first line of {name}:"),
            None if husky => format!("add these lines at the top of {name}:"),
            None => after_first(),
        };
        return leave(
            "This folder is inside a bigger git repo, so the pre-commit hook was left alone."
                .to_string(),
            format!("To check before each commit, {how}"),
            "left alone, inside a bigger git repo",
            format!("Add the lines above to {name}."),
        );
    }
    if !inside(repo, &repo.hooks) {
        return leave(
            format!(
                "Your git hooks are in {}, outside this repo, so they were left alone.",
                visible(&repo.hooks.display().to_string())
            ),
            format!("To add the check there, {}", after_first()),
            "left alone, hooks are outside this repo",
            format!("Add the lines above to {name}."),
        );
    }
    if husky {
        return leave(
            "Husky rewrites its hooks on every install, so the hook was left alone.".to_string(),
            format!("Paste these lines at the top of {name}, or create that file with them:"),
            "left alone, husky rewrites its hooks",
            format!("Add the lines above to {name}."),
        );
    }
    if fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink()) {
        return leave(
            format!("{name} is a link to another file, so it was left alone."),
            "Paste these lines after its first line:".to_string(),
            "left alone, it is a link",
            format!("Add the lines above to {name}."),
        );
    }
    let Some(before) = content else {
        return Without::Write(Change::New(with_block(b"#!/bin/sh\n", block)));
    };
    if before.split(|&b| b == b'\n').any(|l| l.ends_with(b"\r")) {
        return leave(
            format!("{name} has Windows line endings, so it was left alone."),
            "Save it with Unix line endings and run precedent init again, or paste these lines after its first line:"
                .to_string(),
            "left alone, has Windows line endings",
            format!(
                "Save {name} with Unix line endings and run precedent init, or add the lines above."
            ),
        );
    }
    Without::Write(Change::Add {
        after: with_block(before, block),
        before: before.to_vec(),
    })
}

/// `.husky/_` by name, since it isn't in git and may be cleaned away, or any folder `_` with
/// husky's own `h` in it.
fn is_husky(repo: &Repo) -> bool {
    repo.hooks.ends_with(".husky/_")
        || (repo.hooks.file_name().is_some_and(|n| n == "_") && repo.hooks.join("h").is_file())
}

/// Whether husky is here but not set up: once it is, git looks for hooks somewhere else.
fn husky_to_come(repo: &Repo) -> bool {
    let husky = repo.top.join(".husky");
    husky.is_dir()
        && !is_husky(repo)
        && !real(&repo.hooks)
            .zip(real(&husky))
            .is_some_and(|(hooks, husky)| hooks.starts_with(husky))
}

/// Git skips a hook that isn't executable. A path that doesn't exist counts as one that will.
fn runs(path: &Path) -> bool {
    fs::metadata(path).map_or(true, |m| m.permissions().mode() & 0o111 != 0)
}

fn switch_on(name: &str) -> String {
    format!(
        "isn't executable. To turn it on, run chmod +x {}.",
        word(name)
    )
}

pub fn plan(root: &Path, repo: &Repo) -> Plan {
    let mut plan = Plan {
        path: repo.hooks.join("pre-commit"),
        change: None,
        added: None,
        left: Vec::new(),
        notes: Vec::new(),
        next: Vec::new(),
        checks_commits: false,
        guide_next: Vec::new(),
        preview: ('-', String::new(), String::new()),
    };
    if fs::metadata(&repo.hooks).is_ok_and(|m| !m.is_dir()) {
        let hooks = visible(&repo.hooks.display().to_string());
        plan.preview = ('-', hooks.clone(), "left alone, not a folder".to_string());
        plan.left.push(format!(
            "{hooks} isn't a folder, so git runs no hooks from it. No hook was added."
        ));
        let why = if repo.hooks == Path::new("/dev/null") {
            "Git hooks are turned off here."
        } else {
            "Git's hooks path isn't a folder."
        };
        plan.guide_next.push(format!(
            "{why} To check commits, point core.hooksPath at a folder, then run precedent init."
        ));
        return plan;
    }
    // Husky rewrites the hooks folder, and runs the file of the same name one folder up.
    let husky = is_husky(repo);
    if husky && let Some(parent) = repo.hooks.parent() {
        plan.path = parent.join("pre-commit");
    }
    let name = shown(root, &plan.path);
    let block = block(repo.folder());
    let content = match found(&plan.path) {
        Found::Nothing => None,
        Found::File(content) => Some(content),
        Found::Other(why) => {
            plan.preview = ('-', name.clone(), format!("left alone, {why}"));
            plan.left
                .push(format!("{name} {why}, so it was left alone."));
            plan.guide_next
                .push(format!("Fix {name}, then run precedent init."));
            return plan;
        }
    };

    // The marks are looked for before anything is refused, so that lines pasted as told
    // aren't asked for again.
    let marks = content
        .as_deref()
        .map_or(Marks::Neither, |c| marks(c, &block));
    let fix = "Delete the line that says \">>> precedent\" or \"<<< precedent\" and what belongs to it, then run precedent init again.";
    let hook = content.as_deref().unwrap_or_default();
    match marks {
        Marks::Whole if !as_written(hook, &block) => {
            plan.preview = (
                '-',
                name.clone(),
                "left alone, already has precedent marks".to_string(),
            );
            plan.left.push(format!(
                "{name} has the precedent marks, but not the lines precedent writes between them, so it may not run. Delete them, marks included, then run precedent init again."
            ));
            plan.guide_next.push(format!(
                "Delete the precedent lines in {name}, then run precedent init."
            ));
        }
        Marks::Whole if !comes_first(hook, &block) => {
            plan.preview = (
                '-',
                name.clone(),
                "left alone, already has precedent block".to_string(),
            );
            plan.left.push(format!(
                "{name} has the precedent block, but not right after the first line, so it may never run. Move it there."
            ));
            plan.guide_next.push(format!(
                "Move the precedent block in {name} right after its first line."
            ));
        }
        Marks::Whole if husky || runs(&plan.path) => {
            plan.checks_commits = true;
            plan.preview = (
                '-',
                name.clone(),
                "already runs precedent check".to_string(),
            );
            plan.left
                .push(format!("{name} already runs precedent check."));
        }
        Marks::Whole => {
            plan.preview = (
                '-',
                name.clone(),
                "already has precedent check (not executable)".to_string(),
            );
            plan.left.push(format!(
                "{name} has the check, but git skips it because it {}",
                switch_on(&name)
            ));
            plan.guide_next
                .push(format!("Run chmod +x {}.", word(&name)));
        }
        Marks::Part => {
            plan.preview = (
                '-',
                name.clone(),
                "left alone, has part of the precedent block".to_string(),
            );
            plan.left.push(format!(
                "{name} has only part of the precedent block, so it was left alone. {fix}"
            ));
            plan.guide_next.push(format!(
                "Delete the partial precedent block in {name}, then run precedent init."
            ));
        }
        Marks::Muddled => {
            plan.preview = (
                '-',
                name.clone(),
                "left alone, has muddled precedent marks".to_string(),
            );
            plan.left.push(format!(
                "{name} has the precedent marks more than once or in the wrong order, so it was left alone. {fix}"
            ));
            plan.guide_next.push(format!(
                "Delete the precedent marks in {name}, then run precedent init."
            ));
        }
        Marks::Neither => match without_block(root, repo, &plan.path, content.as_deref(), &block) {
            Without::Leave {
                said,
                short,
                guide_step,
            } => {
                plan.preview = ('-', name, short.to_string());
                plan.left.push(said);
                plan.guide_next.push(guide_step);
            }
            Without::Write(change) => {
                let name = shown(root, &plan.path);
                let is_new = matches!(change, Change::New(_));
                let executable = is_new || runs(&plan.path);
                plan.checks_commits = executable;
                let what = if executable {
                    "runs precedent check before each commit"
                } else {
                    plan.next.push(format!(
                        "Run chmod +x {}, because git skips a hook that isn't executable.",
                        word(&name)
                    ));
                    "has precedent check now, but git skips it"
                };
                let preview_what = match (is_new, executable) {
                    (true, _) => "runs precedent check before each commit",
                    (false, true) => "adds precedent check to your hook",
                    (false, false) => "adds precedent check to your hook (not executable)",
                };
                plan.preview = ('+', name.clone(), preview_what.to_string());
                plan.next.extend(to_commit(repo, &plan.path, &name));
                plan.guide_next = plan.next.clone();
                plan.added = Some((name, what.to_string()));
                plan.change = Some(change);
            }
        },
    }
    if (plan.change.is_some() || marks == Marks::Whole) && husky_to_come(repo) {
        plan.notes.push("This repo has a .husky folder. Once husky is set up, git stops using this hook. Run precedent init again then.".to_string());
    }
    plan
}

/// What to say when the hook is a file that goes into git, so it has to be committed to reach
/// anyone else. `name` is the hook as shown from the folder `init` runs in.
///
/// The checkout that holds the file is the one to ask, and it isn't always this one: a worktree can
/// run hooks kept in the main checkout.
fn to_commit(repo: &Repo, path: &Path, name: &str) -> Option<String> {
    let folder = path.parent().and_then(real)?;
    // One checkout can be inside another, and the inner one holds the file.
    let holder = std::iter::once(&repo.top)
        .chain(&repo.worktrees)
        .filter_map(|root| real(root))
        .filter(|root| folder.starts_with(root))
        .max_by_key(|root| root.components().count())?;
    // Git's own files are in no commit. A checkout can still sit inside git's folder, as a worktree
    // of a bare repo may, and its files are.
    if real(&repo.common)
        .is_some_and(|git| folder.starts_with(&git) && (holder == git || !holder.starts_with(&git)))
    {
        return None;
    }
    let file = folder.strip_prefix(&holder).ok()?.join(path.file_name()?);
    let file = file.display().to_string();
    let ask = |args: &[&str]| git::run(&holder, args).ok().and_then(|o| o.status.code());
    if real(&repo.top).as_ref() == Some(&holder) {
        // Here a new hook is to be committed too, unless git ignores it.
        return (ask(&["check-ignore", "-q", "--", &file]) == Some(1))
            .then(|| format!("Commit {name} so others get it too."));
    }
    let tracked = format!(":(literal){file}");
    (ask(&["ls-files", "--error-unmatch", "--", &tracked]) == Some(0)).then(|| {
        format!(
            "{} was changed in {}, another checkout of this repo. Commit it there so others get it too.",
            visible(&file),
            visible(&holder.display().to_string())
        )
    })
}

impl Plan {
    pub fn writes(&self) -> bool {
        self.change.is_some()
    }

    pub fn path(&self) -> &Path {
        &self.path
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
}

#[cfg(test)]
mod tests {
    use super::real;
    use std::fs;

    // Git resolves links in the paths it prints, so only this reaches a link that leads nowhere.
    // Where it leads can't be told, so it must not count as inside the repo.
    #[test]
    fn a_path_at_or_below_a_link_to_nothing_has_no_real_path() {
        let dir = std::env::temp_dir().join(format!("precedent-real-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let link = dir.join("hooks");
        std::os::unix::fs::symlink(dir.join("gone/hooks"), &link).unwrap();
        let (at, below) = (real(&link), real(&link.join("pre-commit")));
        let missing = real(&dir.join("new"));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((at, below), (None, None));
        assert!(missing.is_some_and(|p| p.ends_with("new")));
    }
}
