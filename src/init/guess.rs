//! Guesses the layout from what is in the folder, and writes it out as `precedent.toml` (§23).

use super::git::{self, Git};
use crate::files;
use crate::style::visible;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Component, Path, PathBuf};

pub const DECISIONS: &str = "# Decisions\n\nWrite one entry for each decision, as `## 1. Title: **choice**`, with the date under it.\n";

#[derive(PartialEq, Eq)]
pub struct Guess {
    /// There is no decisions file, so an empty one goes at the root.
    pub write_decisions: bool,
    /// The text of `precedent.toml`.
    pub toml: String,
    /// Each key `precedent.toml` has a value for, and the value.
    pub layout: Vec<(&'static str, String)>,
    /// What was looked for and isn't there, and what to do about it.
    pub missing: Vec<(&'static str, String)>,
    /// What was left out and anything else to know, one line each.
    pub notes: Vec<String>,
    /// The chosen or created decisions file path, relative to the repo root.
    pub decisions_path: String,
    /// One-line description of `precedent.toml` for the setup preview screen.
    pub preview_toml: String,
    /// Mark, path and description of the decisions file for the setup preview screen.
    pub preview_decisions: (char, String, &'static str),
}

/// The files that a clone would have, or close to it: everything git doesn't ignore.
/// Without git, everything the folder's own `.gitignore` files don't name.
fn listing(root: &Path, git: &Git) -> BTreeSet<PathBuf> {
    if matches!(git, Git::Repo(_)) {
        let args = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ];
        if let Ok(out) = git::run(root, &args)
            && out.status.success()
        {
            return out
                .stdout
                .split(|&b| b == 0)
                // A name ending in a slash is another repo, which a clone would not bring along.
                .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
                .map(|name| PathBuf::from(std::ffi::OsString::from_vec(name.to_vec())))
                // Git also lists files that were removed but not staged, and submodules.
                .filter(|path| fs::symlink_metadata(root.join(path)).is_ok_and(|m| !m.is_dir()))
                .collect();
        }
    }
    files::walk(root, &[PathBuf::new()], &[], true)
        .into_iter()
        .flatten()
        .collect()
}

/// The names in `dir` that are `name` in any case: the exact one first, then in sorted order.
fn named(dir: &Path, name: &str) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.eq_ignore_ascii_case(name))
        .collect();
    found.sort_by_key(|n| (n != name, n.clone()));
    found
}

fn is_real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// The places a record is looked for: the root, then `docs`.
fn places(root: &Path) -> Vec<String> {
    let docs = named(root, "docs")
        .into_iter()
        .filter(|d| is_real_folder(&root.join(d)))
        .map(|d| format!("{d}/"));
    std::iter::once(String::new()).chain(docs).collect()
}

/// The usual names of tests kept beside the code, in Go, JavaScript, TypeScript and Python.
const TEST_NAMES: [&str; 5] = [
    "*_test.go",
    "*.test.*",
    "*.spec.*",
    "test_*.py",
    "*_test.py",
];

/// The patterns that match a file in the code folders that `check` would read and a clone would have,
/// so its first run passes here and in a clone.
/// No record file is ever in one of them: records are looked for only at the root and in `docs`.
fn patterns(root: &Path, code: &[String], listing: &BTreeSet<PathBuf>) -> Vec<String> {
    let code: Vec<PathBuf> = code.iter().map(PathBuf::from).collect();
    let files: Vec<PathBuf> = files::scan(root, &code, &[])
        .files
        .into_iter()
        .filter(|f| listing.contains(f) && !files::is_folder_link(&root.join(f)))
        .collect();
    TEST_NAMES
        .into_iter()
        .filter(|pattern| files.iter().any(|f| files::name_matches(pattern, f)))
        .map(str::to_string)
        .collect()
}

/// Folders that look like they hold decision records, one file each: at the root, in `doc` or in
/// `docs`, with a markdown file that git doesn't ignore.
fn record_folders(root: &Path, listing: &BTreeSet<PathBuf>) -> Vec<String> {
    let mut places = vec![String::new()];
    for name in ["doc", "docs"] {
        for docs in named(root, name) {
            if is_real_folder(&root.join(&docs)) {
                places.push(format!("{docs}/"));
            }
        }
    }
    let holds_markdown = |folder: &str| {
        listing.iter().any(|file| {
            let markdown = |e: &std::ffi::OsStr| e.eq_ignore_ascii_case("md");
            file.starts_with(folder) && file.extension().is_some_and(markdown)
        })
    };
    let mut found = Vec::new();
    for place in places {
        for name in ["adr", "adrs", "decisions"] {
            for name in named(&root.join(&place), name) {
                let folder = format!("{place}{name}");
                if is_real_folder(&root.join(&folder)) && holds_markdown(&folder) {
                    found.push(folder);
                }
            }
        }
    }
    found
}

/// A rules file, decisions file or RFC folder: the one to list, and one git ignores.
struct Found {
    listed: Option<String>,
    ignored: Option<String>,
}

fn find(
    root: &Path,
    name: &str,
    is_kind: impl Fn(&Path) -> bool,
    in_git: impl Fn(&str) -> bool,
    report: &mut Vec<String>,
) -> Found {
    let mut listed: Vec<String> = Vec::new();
    let mut ignored = None;
    for place in places(root) {
        let here: Vec<String> = named(&root.join(&place), name)
            .into_iter()
            .map(|n| format!("{place}{n}"))
            .filter(|p| is_kind(&root.join(p)))
            .collect();
        let kept: Vec<&String> = here.iter().filter(|p| in_git(p)).collect();
        if let Some(first) = kept.first() {
            if kept.len() > 1 {
                let all: Vec<&str> = kept.iter().map(|p| p.as_str()).collect();
                report.push(format!(
                    "There is more than one {name} ({}). precedent.toml uses {first}.",
                    all.join(", ")
                ));
            }
            listed.push((*first).clone());
        } else if ignored.is_none() {
            ignored = here.first().cloned();
        }
    }
    if let [first, second, ..] = listed.as_slice()
        && !first.contains('/')
    {
        report.push(format!(
            "Both {first} and {second} exist. precedent.toml uses the one at the root."
        ));
    }
    Found {
        listed: listed.into_iter().next(),
        ignored,
    }
}

/// Whether a file at the top is neither hidden nor a record, so it could be code that nothing reads.
fn holds_other_files(root: &Path, listing: &BTreeSet<PathBuf>) -> bool {
    listing.iter().any(|path| {
        let mut parts = path.components();
        let (Some(Component::Normal(name)), None) = (parts.next(), parts.next()) else {
            return false;
        };
        let name = name.to_string_lossy();
        !name.starts_with('.')
            && !["PRODUCT.md", "DECISIONS.md"]
                .iter()
                .any(|record| name.eq_ignore_ascii_case(record))
            // A link to a folder is listed like a file.
            && !root.join(path).is_dir()
    })
}

/// The top folders that hold a file, sorted into what they are.
#[derive(Default)]
struct Folders {
    code: Vec<String>,
    tests: Vec<String>,
    texts: Vec<String>,
    /// Where the skill keeps its logs and hand-over page.
    skill: Vec<String>,
    hidden: Vec<String>,
}

fn folders(
    root: &Path,
    listing: &BTreeSet<PathBuf>,
    rfcs: Option<&str>,
    report: &mut Vec<String>,
) -> Folders {
    let top: BTreeSet<_> = listing
        .iter()
        .filter_map(|path| {
            let mut parts = path.components();
            let first = parts.next()?;
            parts.next()?;
            match first {
                Component::Normal(name) => Some(name.to_os_string()),
                _ => None,
            }
        })
        .filter(|name| is_real_folder(&root.join(name)))
        .collect();
    let mut found = Folders::default();
    for name in top {
        let Ok(name) = name.into_string() else {
            report.push("A folder whose name isn't UTF-8 was left out.".to_string());
            continue;
        };
        if name == ".git" || name == ".beads" || Some(name.as_str()) == rfcs {
            continue;
        }
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        let into = if name.starts_with('.') {
            &mut found.hidden
        } else if is("docs") || is("examples") {
            &mut found.texts
        } else if is("precedent") {
            &mut found.skill
        } else if ["test", "tests", "spec", "specs"].iter().any(|t| is(t)) {
            &mut found.tests
        } else {
            &mut found.code
        };
        into.push(name);
    }
    found
}

/// Where the skill is installed in the project: each folder `skills/precedent` with a `SKILL.md`
/// that git doesn't ignore, reached without following a link, as `check` would reach it.
fn installed_skills(root: &Path, listing: &BTreeSet<PathBuf>) -> Vec<String> {
    let named = |path: &Path, name: &str| path.file_name().is_some_and(|n| n == name);
    listing
        .iter()
        .filter(|file| named(file, "SKILL.md"))
        .filter_map(|file| file.parent())
        .filter(|folder| {
            named(folder, "precedent") && folder.parent().is_some_and(|up| named(up, "skills"))
        })
        // Git still lists a file whose folder has since become a link.
        .filter(|folder| {
            folder
                .ancestors()
                .filter(|a| !a.as_os_str().is_empty())
                .all(|a| is_real_folder(&root.join(a)))
        })
        .filter_map(|folder| folder.to_str().map(str::to_string))
        .collect()
}

/// What to do when the code is in files at the top. Listing `.` also reads the folders whose text
/// shows citations as examples, or holds precedent's notes, and the skill where it is installed,
/// so those are named to be ignored.
fn flat_hint(folders: &Folders, skills: Vec<String>) -> String {
    let hint = "files at the top aren't listed. code = [\".\"] checks them, the README included";
    let mut names: Vec<String> = folders
        .texts
        .iter()
        .chain(&folders.skill)
        .cloned()
        .collect();
    // A folder that is named already covers a copy inside it.
    let skills: Vec<String> = skills
        .into_iter()
        .filter(|s| !names.iter().any(|n| Path::new(s).starts_with(n)))
        .collect();
    names.extend(skills);
    if names.is_empty() {
        return hint.to_string();
    }
    let them = if names.len() == 1 { "it" } else { "those" };
    format!(
        "{hint}. Add ignore = {} with it, or check reads {them} too",
        list(&names)
    )
}

/// The top entries that are links to folders, and those that are git repos of their own, which a
/// clone would not bring along. What git ignores is left unsaid, as other ignored files are.
fn others(root: &Path, git: &Git, listing: &BTreeSet<PathBuf>) -> (Vec<String>, Vec<String>) {
    let ignored = |name: &str| {
        matches!(git, Git::Repo(_))
            && git::run(root, &["check-ignore", "-q", "--", name])
                .is_ok_and(|out| out.status.code() == Some(0))
    };
    let (mut links, mut repos) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = root.join(&name);
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_symlink() {
            if path.is_dir() && (listing.contains(Path::new(&name)) || !ignored(&name)) {
                links.push(name);
            }
        } else if meta.is_dir() && name != ".git" && path.join(".git").exists() && !ignored(&name) {
            repos.push(name);
        }
    }
    links.sort();
    repos.sort();
    (links, repos)
}

/// "a", "a and b", "a, b and c", each name as it is shown.
fn and(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|n| visible(n)).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn quoted(value: &str) -> String {
    toml::Value::String(value.to_string()).to_string()
}

fn list(values: &[String]) -> String {
    toml::Value::Array(values.iter().cloned().map(toml::Value::String).collect()).to_string()
}

/// One key of `precedent.toml` with its comment. A key with no value is shown commented out.
fn key(out: &mut String, comment: &str, name: &str, value: Option<String>, example: &str) {
    if !out.is_empty() {
        out.push('\n');
    }
    let line = match value {
        Some(value) => format!("{name} = {value}"),
        None => format!("# {name} = {example}"),
    };
    out.push_str(&format!("# {comment}\n{line}\n"));
}

pub fn look(root: &Path, git: &Git) -> Result<Guess, String> {
    fs::read_dir(root).map_err(|e| format!("can't read this folder: {}.", e.kind()))?;
    let listing = listing(root, git);
    let in_git = |path: &str| listing.contains(Path::new(path));
    let has_file = |path: &str| listing.iter().any(|p| p.starts_with(path));
    let is_file = |path: &Path| fs::metadata(path).is_ok_and(|m| m.is_file());
    let mut notes = Vec::new();
    let mut missing = Vec::new();

    let rules = find(root, "PRODUCT.md", is_file, in_git, &mut notes);
    let decisions = find(root, "DECISIONS.md", is_file, in_git, &mut notes);
    let rfcs = find(root, "rfcs", is_real_folder, has_file, &mut notes).listed;

    let write_decisions = decisions.listed.is_none() && decisions.ignored.is_none();
    if write_decisions && let Some(taken) = named(root, "DECISIONS.md").first() {
        return Err(format!(
            "{taken} is here but isn't a file that can be read, so nothing was written. Move it and run precedent init again."
        ));
    }
    let decisions_path = match (&decisions.listed, &decisions.ignored) {
        (Some(path), _) => path.clone(),
        (None, Some(path)) => {
            notes.push(format!(
                "git ignores {path}, so others and CI won't have it."
            ));
            path.clone()
        }
        (None, None) => "DECISIONS.md".to_string(),
    };
    let toml_ignored = matches!(git, Git::Repo(_))
        && git::run(root, &["check-ignore", "-q", "--", "precedent.toml"])
            .is_ok_and(|out| out.status.code() == Some(0));
    if toml_ignored {
        notes.push("git ignores precedent.toml, so others and CI won't have it.".to_string());
    }
    if rules.listed.is_none() {
        match &rules.ignored {
            Some(path) => notes.push(format!(
                "git ignores {path}, so it was left out of precedent.toml."
            )),
            None => missing.push((
                "PRODUCT.md",
                "add a rules line to precedent.toml when you have one".to_string(),
            )),
        }
    }
    if rfcs.is_none() {
        let hint = "if you add one, list it in precedent.toml";
        missing.push(("an rfcs folder", hint.to_string()));
    }
    if write_decisions {
        notes.extend(record_folders(root, &listing).into_iter().map(|folder| {
            format!("{folder} looks like a folder of decision records. precedent reads one file, so add the ones that still hold to DECISIONS.md as numbered entries.")
        }));
    }
    let folders = folders(root, &listing, rfcs.as_deref(), &mut notes);
    // The hint for code at the top says to ignore some folders, so no note offers to list those.
    let flat = folders.code.is_empty() && holds_other_files(root, &listing);
    if folders.code.is_empty() {
        let hint = if flat {
            flat_hint(&folders, installed_skills(root, &listing))
        } else {
            "add it to precedent.toml when you have it".to_string()
        };
        missing.push(("a code folder", hint));
    }

    let found_patterns = patterns(root, &folders.code, &listing);
    let mut test_items = folders.tests.clone();
    test_items.extend(found_patterns.iter().cloned());

    let mut checked = Vec::new();
    if let Some(ref r) = rules.listed {
        checked.push(r.clone());
    }
    if let Some(ref r) = rfcs {
        checked.push(r.clone());
    }
    checked.extend(folders.code.iter().cloned());
    let tests_desc = match (folders.tests.as_slice(), found_patterns.as_slice()) {
        ([], []) => String::new(),
        (dirs, []) => format!("tests in {}", and(dirs)),
        ([], pats) => format!("tests matching {}", and(pats)),
        (dirs, pats) => format!("tests in {} and matching {}", and(dirs), and(pats)),
    };
    let preview_toml = match (!checked.is_empty(), !tests_desc.is_empty()) {
        (true, true) => format!("your settings (checks {}, {tests_desc})", and(&checked)),
        (true, false) => format!("your settings (checks {})", and(&checked)),
        (false, true) => format!("your settings ({tests_desc})"),
        (false, false) => "your settings".to_string(),
    };
    let preview_decisions = if write_decisions {
        ('+', "DECISIONS.md".to_string(), "where your decisions go")
    } else {
        ('-', visible(&decisions_path), "already here, left as it is")
    };

    let mut toml = String::new();
    let some_list = |v: &[String]| (!v.is_empty()).then(|| list(v));
    key(
        &mut toml,
        "The rules your product follows. Decisions cited in it are checked.",
        "rules",
        rules.listed.as_deref().map(quoted),
        "\"PRODUCT.md\"",
    );
    key(
        &mut toml,
        "The numbered decisions that everything else cites.",
        "decisions",
        Some(quoted(&decisions_path)),
        "",
    );
    key(
        &mut toml,
        "The folder of RFCs, one file for each.",
        "rfcs",
        rfcs.as_deref().map(quoted),
        "\"rfcs\"",
    );
    key(
        &mut toml,
        "Folders with code. precedent check reads every citation in them.",
        "code",
        some_list(&folders.code),
        "[\"src\"]",
    );
    key(
        &mut toml,
        "Folders with tests, or test file names such as *_test.go. Their citations show which decisions have a test.",
        "tests",
        some_list(&test_items),
        "[\"tests\"]",
    );
    key(
        &mut toml,
        "Paths inside those folders that precedent should not read.",
        "ignore",
        None,
        "[\"src/vendor\"]",
    );

    let code = visible(&folders.code.join(", "));
    let tests = visible(&test_items.join(", "));
    let shown_decisions = visible(&decisions_path);
    let layout = [
        ("rules", rules.listed.unwrap_or_default()),
        ("decisions", decisions_path),
        ("rfcs", rfcs.unwrap_or_default()),
        ("code", code),
        ("tests", tests),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .collect();
    let (texts, skill, hidden) = (&folders.texts, &folders.skill, &folders.hidden);
    if !texts.is_empty() {
        let their = if texts.len() == 1 { "its" } else { "their" };
        notes.push(format!(
            "Left out {}, because {their} text often shows citations as examples.",
            and(texts)
        ));
    }
    if !skill.is_empty() {
        let they = if skill.len() == 1 {
            "it holds"
        } else {
            "they hold"
        };
        notes.push(format!(
            "Left out {}, because {they} precedent's own notes, not code.",
            and(skill)
        ));
    }
    if !hidden.is_empty() {
        let mut note = format!(
            "Left out {}, because hidden folders usually hold settings.",
            and(hidden)
        );
        if flat {
            note.push_str(
                "\ncode = [\".\"] reads hidden folders too, apart from what ignore names.",
            );
        }
        notes.push(note);
    }
    // In a flat repo the hint covers all of these: it names them for `ignore`, or `.` reads them.
    let offered = if flat {
        0
    } else {
        texts.len() + skill.len() + hidden.len()
    };
    match offered {
        0 => {}
        1 => {
            if let Some(note) = notes.last_mut() {
                note.push_str("\nAdd it to precedent.toml if you want it checked.");
            }
        }
        _ => notes.push("Add any of these to precedent.toml if you want them checked.".to_string()),
    }
    // Said last: `check` wouldn't read these if they were listed.
    let (links, repos) = others(root, git, &listing);
    for (names, one, many) in [
        (
            &links,
            "it is a link to a folder",
            "they are links to folders",
        ),
        (
            &repos,
            "it is a git repo of its own",
            "they are git repos of their own",
        ),
    ] {
        if !names.is_empty() {
            let why = if names.len() == 1 { one } else { many };
            notes.push(format!("Left out {}, because {why}.", and(names)));
        }
    }
    Ok(Guess {
        write_decisions,
        toml,
        layout,
        missing,
        notes,
        decisions_path: shown_decisions,
        preview_toml,
        preview_decisions,
    })
}
