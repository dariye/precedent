//! One picture of a repo: its layout, records and citations, read once. Every command works from it.

use crate::check::{Finding, Level};
use crate::citations::{self, Cited};
use crate::config::{self, Config, Listed};
use crate::files;
use crate::records::{self, Decision, IndexRow, Status};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::LazyLock;

static RFC_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4})-.+\.md$").unwrap());

/// What to do about a folder that can't be read.
const FIX_FOLDER: &str =
    "Make it a folder you can read, or fix its permissions, or take it out of precedent.toml.";

/// Where a citation sits. A file under both `code` and `tests` is a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rules,
    Decisions,
    /// An accepted RFC, or its row in the index.
    Rfc,
    Code,
    Test,
}

#[derive(Debug)]
pub struct Citation {
    /// Relative to the repo root, with `/` between parts. The citations of one file share it.
    pub file: Arc<str>,
    pub line: usize,
    pub kind: Kind,
    pub cited: Cited,
    /// The range as written, for a number that was only inside one.
    pub range: Option<Arc<str>>,
    /// Written with a dot, so it counts only as `counts` says.
    pub dotted: bool,
}

/// Whether a decision number counts. One written with a dot counts only when its decision exists, or
/// when the decisions file couldn't be read, because a standard numbers its sections that way (§9).
fn counts(number: &str, dotted: bool, decisions: Option<&[Decision]>) -> bool {
    !dotted || decisions.is_none_or(|all| all.iter().any(|d| d.number == number))
}

fn counted(citation: &Citation, decisions: Option<&[Decision]>) -> bool {
    match &citation.cited {
        Cited::Decision(n) => counts(n, citation.dotted, decisions),
        Cited::Rfc(_) => true,
    }
}

#[derive(Debug)]
pub struct Rfc {
    pub number: String,
    /// The file's first heading, or else the index row's title, or else the file name.
    pub title: String,
    pub path: String,
    /// False when the file couldn't be read, which leaves the fields below empty.
    pub read: bool,
    pub status: Status,
    /// Line of the Status item in the header.
    pub line: usize,
    pub built: Option<String>,
    /// Named in the header or the index's Decision column, each once.
    pub decisions: Vec<String>,
    /// Its rows in the index.
    pub rows: Vec<IndexRow>,
}

#[derive(Debug)]
pub enum RfcFolder {
    /// `precedent.toml` has no `rfcs` key.
    NotListed,
    /// The folder is listed but missing or can't be read.
    Unavailable,
    Read {
        /// In file name order.
        rfcs: Vec<Rfc>,
        index_readable: bool,
    },
}

/// A listed code or tests path, or a pattern in `tests`, and what was read under it.
#[derive(Debug)]
pub struct Folder {
    pub path: String,
    pub files: usize,
    pub citations: usize,
}

/// What was left out of the scan.
#[derive(Debug, Default)]
pub struct LeftOut {
    pub by_gitignore: usize,
    pub not_text: usize,
    pub folder_links: usize,
    /// Files in a listed folder that are read as RFC files instead. `None` without an `rfcs` folder.
    pub in_rfcs: Option<usize>,
}

/// The rules file, when it exists.
#[derive(Debug)]
pub struct Rules {
    pub path: String,
    /// False when it couldn't be read.
    pub read: bool,
}

#[derive(Debug)]
pub struct Repo {
    /// The layout, as `precedent.toml` says it.
    pub config: Config,
    pub rules: Option<Rules>,
    /// The decisions file's path, whether or not it could be read.
    pub decisions_path: String,
    /// The entries in file order, duplicates kept. `None` when the file is missing or can't be read.
    pub decisions: Option<Vec<Decision>>,
    /// The number and line of each heading in the decisions file that is almost an entry.
    pub almost: Vec<(String, usize)>,
    pub rfcs: RfcFolder,
    /// The `rfcs` path as shown, empty when there is no key.
    pub rfcs_path: String,
    /// The `code` paths that exist, then the `tests` items: paths that exist and patterns that matched.
    pub folders: Vec<Folder>,
    /// The `ignore` paths that exist.
    pub ignored: Vec<String>,
    pub left_out: LeftOut,
    /// Rules, then decisions, then accepted RFCs, then code and tests. Left to right within a line.
    pub citations: Vec<Citation>,
    /// Paths that are missing and files that can't be read.
    pub problems: Vec<Finding>,
}

/// A file's contents, as far as they can be read as text.
pub enum Decoded {
    Text(String),
    NotText,
    /// Skipped in code and tests like any other file that isn't text, and an error in a record.
    NotUtf8,
    Failed(String),
}

/// Why a record that isn't UTF-8 can't be read.
pub const NOT_UTF8: &str = "it isn't valid UTF-8, so a citation in it can't be read";

/// Reads bytes as text, the same way for a file on disk and for one from history.
pub fn decode(bytes: Vec<u8>) -> Decoded {
    if bytes.contains(&0) {
        return Decoded::NotText;
    }
    match String::from_utf8(bytes) {
        // One leading byte order mark is ignored, so it can't hide a heading on the first line.
        Ok(text) => match text.strip_prefix('\u{feff}') {
            Some(rest) => Decoded::Text(rest.to_string()),
            None => Decoded::Text(text),
        },
        Err(_) => Decoded::NotUtf8,
    }
}

fn load_file(path: &Path) -> Decoded {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) => {
            return match fs::read_link(path) {
                Ok(target) => Decoded::Failed(format!(
                    "it is a link to {}, which doesn't exist",
                    target.display()
                )),
                Err(_) => Decoded::Failed(e.to_string()),
            };
        }
    };
    // A named pipe or a device would block or never end, so nothing but a regular file is opened.
    if !meta.is_file() {
        return Decoded::Failed("it isn't a regular file".to_string());
    }
    match fs::read(path) {
        Err(e) => Decoded::Failed(e.to_string()),
        Ok(bytes) => decode(bytes),
    }
}

/// A path as it is shown: with `/` between parts, and the repo root as a dot.
fn label(path: &Path) -> String {
    match path.to_string_lossy().replace('\\', "/") {
        shown if shown.is_empty() => ".".to_string(),
        shown => shown,
    }
}

pub(crate) fn shown(listed: &Listed) -> String {
    label(&files::normal(&listed.path))
}

fn problem(
    kind: &'static str,
    file: &str,
    line: Option<usize>,
    text: String,
    fix: &str,
) -> Finding {
    Finding {
        kind,
        level: Level::Error,
        file: file.to_string(),
        line,
        problem: text,
        fix: fix.to_string(),
    }
}

/// What `entries` reads: `precedent.toml` and the decisions file alone (§22).
pub(crate) struct DecisionsFile {
    pub decisions_line: usize,
    pub path: String,
    pub entries: Option<Vec<Decision>>,
    pub problems: Vec<Finding>,
}

/// The listed paths that exist. A missing one is one error, and whatever depends on it stays quiet.
struct Present<'a> {
    rules: Option<&'a Listed>,
    decisions: Option<&'a Listed>,
    rfcs: Option<&'a Listed>,
    code: Vec<PathBuf>,
    tests: Vec<PathBuf>,
    /// The file name patterns in `tests`.
    patterns: Vec<&'a Listed>,
    ignored: Vec<PathBuf>,
}

fn exists(root: &Path, key: &str, l: &Listed, problems: &mut Vec<Finding>) -> bool {
    let Err(e) = fs::metadata(root.join(files::normal(&l.path))) else {
        return true;
    };
    let (kind, text, fix) = if e.kind() == io::ErrorKind::NotFound {
        (
            "missing-path",
            format!("The {key} path {} is listed but doesn't exist.", l.path),
            if !l.path.contains('*') {
                if key == "decisions" {
                    "Create it, or point decisions at your file of numbered entries."
                } else {
                    "Create it, or take it out of precedent.toml."
                }
            } else if key == "tests" {
                "For a pattern, write the file name alone, as in *_test.go. It covers every folder under code. For a folder, write its path without a *."
            } else {
                "Write the path without a *. Only tests takes a pattern."
            },
        )
    } else {
        (
            "unreadable-file",
            format!(
                "The {key} path {} is listed but can't be read: {}.",
                l.path,
                e.kind()
            ),
            if key != "decisions" {
                "Fix the permissions on it and the folders above it, or take it out of precedent.toml."
            } else if e.kind() == io::ErrorKind::PermissionDenied {
                "Fix the permissions on it and the folders above it."
            } else {
                "Point decisions at your file of numbered entries."
            },
        )
    };
    problems.push(problem(kind, "precedent.toml", Some(l.line), text, fix));
    false
}

/// Whether the rules or decisions path, which exists, can be read as one file.
fn not_a_folder(root: &Path, key: &str, l: &Listed, problems: &mut Vec<Finding>) -> bool {
    if !root.join(files::normal(&l.path)).is_dir() {
        return true;
    }
    let fix = if key == "decisions" {
        "precedent reads one file. Write the decisions that still hold in one, such as DECISIONS.md, and point decisions at it."
    } else {
        "Point rules at one file, or take it out of precedent.toml."
    };
    problems.push(problem(
        "folder-path",
        "precedent.toml",
        Some(l.line),
        format!("The {key} path {} is a folder, not a file.", l.path),
        fix,
    ));
    false
}

fn check_file<'a>(
    root: &Path,
    key: &str,
    l: &'a Listed,
    problems: &mut Vec<Finding>,
) -> Option<&'a Listed> {
    (exists(root, key, l, problems) && not_a_folder(root, key, l, problems)).then_some(l)
}

fn present<'a>(root: &Path, config: &'a Config, problems: &mut Vec<Finding>) -> Present<'a> {
    let rules = config
        .rules
        .as_ref()
        .and_then(|l| check_file(root, "rules", l, problems));
    let decisions = check_file(root, "decisions", &config.decisions, problems);
    let rfcs = config
        .rfcs
        .as_ref()
        .filter(|l| exists(root, "rfcs", l, problems));
    let mut many = |key: &str, listed: &Option<Vec<Listed>>| -> Vec<PathBuf> {
        listed
            .iter()
            .flatten()
            // A pattern is matched against the files that are read, not looked for on disk.
            .filter(|l| !(key == "tests" && files::is_pattern(&l.path)))
            .filter(|l| exists(root, key, l, problems))
            .map(|l| files::normal(&l.path))
            .collect()
    };
    Present {
        rules,
        decisions,
        rfcs,
        code: many("code", &config.code),
        tests: many("tests", &config.tests),
        patterns: config
            .tests
            .iter()
            .flatten()
            .filter(|l| files::is_pattern(&l.path))
            .collect(),
        ignored: many("ignore", &config.ignore),
    }
}

/// Which record a file is. The RFC index counts as an RFC.
#[derive(Clone, Copy)]
enum Record {
    Rules,
    Decisions,
    Rfc,
}

/// Reads a rules, decisions or RFC file. A file that isn't text is an error here, not a skip,
/// and so is one with an unfinished merge, because half of what it says would be wrong.
fn record(root: &Path, rel: &str, what: Record, problems: &mut Vec<Finding>) -> Option<String> {
    // Only the rules file can be taken out: `decisions` is required, and an RFC isn't named there.
    let or_leave_out = match what {
        Record::Rules => ", or take it out of precedent.toml",
        Record::Decisions | Record::Rfc => "",
    };
    let (why, fix) = match load_file(&root.join(rel)) {
        Decoded::Text(text) => {
            let Some(line) = records::unfinished_merge(&text) else {
                return Some(text);
            };
            problems.push(problem(
                "unfinished-merge",
                rel,
                Some(line),
                "The file has an unfinished merge.".to_string(),
                "Choose what to keep and delete the <<<<<<<, ======= and >>>>>>> lines.",
            ));
            return None;
        }
        Decoded::NotText => {
            problems.push(problem(
                "unreadable-file",
                rel,
                None,
                format!("{rel} has a zero byte, so it isn't text and its citations can't be read."),
                &format!("Save it as plain text{or_leave_out}."),
            ));
            return None;
        }
        Decoded::NotUtf8 => (
            NOT_UTF8.to_string(),
            format!("Save it as UTF-8 text{or_leave_out}."),
        ),
        Decoded::Failed(why) => {
            let fix = if why.starts_with("Permission denied") {
                format!("Fix its permissions{or_leave_out}.")
            } else if let Record::Decisions = what {
                "Point decisions at your file of numbered entries.".to_string()
            } else {
                format!("Make it a file that can be read{or_leave_out}.")
            };
            (why, fix)
        }
    };
    problems.push(problem(
        "unreadable-file",
        rel,
        None,
        format!("The file can't be read: {why}."),
        &fix,
    ));
    None
}

fn cite(out: &mut Vec<Citation>, file: &str, kind: Kind, text: &str, first_line: usize) {
    let file: Arc<str> = file.into();
    for found in citations::find(text) {
        out.push(Citation {
            file: Arc::clone(&file),
            line: first_line + found.line - 1,
            kind,
            cited: found.cited,
            range: found.range,
            dotted: found.dotted,
        });
    }
}

/// The RFC files in the folder, as number and file name, sorted by name. `None` when it can't be read.
fn rfc_files(
    root: &Path,
    folder: &str,
    problems: &mut Vec<Finding>,
) -> Option<Vec<(String, String)>> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |text: String| {
        problems.push(problem("unreadable-file", folder, None, text, FIX_FOLDER));
    };
    match fs::read_dir(root.join(folder)) {
        Ok(entries) => {
            for entry in entries {
                match entry {
                    Ok(e) if !e.path().is_dir() => {
                        names.push(e.file_name().to_string_lossy().into_owned())
                    }
                    Ok(_) => {}
                    Err(e) => add(format!(
                        "An entry in the RFC folder can't be read: {}.",
                        e.kind()
                    )),
                }
            }
        }
        Err(e) => {
            add(format!("The RFC folder can't be read: {}.", e.kind()));
            return None;
        }
    }
    names.sort();
    Some(
        names
            .into_iter()
            .filter_map(|name| {
                let number = RFC_FILE.captures(&name)?[1].to_string();
                Some((number, name))
            })
            .collect(),
    )
}

/// Reads the index and each RFC, and collects the citations of the accepted ones.
fn read_rfcs(
    root: &Path,
    folder: &str,
    files: Vec<(String, String)>,
    entries: Option<&[Decision]>,
    citations: &mut Vec<Citation>,
    problems: &mut Vec<Finding>,
) -> RfcFolder {
    let index_file = format!("{folder}/README.md");
    // Only a missing index means no rows. A broken link or an unreadable one is reported by record().
    let missing = matches!(
        fs::symlink_metadata(root.join(&index_file)),
        Err(ref e) if e.kind() == io::ErrorKind::NotFound
    );
    let index = if missing {
        Some(Vec::new())
    } else {
        record(root, &index_file, Record::Rfc, problems).map(|t| records::index_rows(&t))
    };
    let index_readable = index.is_some();
    let index = index.unwrap_or_default();
    let mut rfcs = Vec::new();
    for (number, name) in files {
        let path = format!("{folder}/{name}");
        let rows: Vec<IndexRow> = index
            .iter()
            .filter(|r| r.number == number)
            .cloned()
            .collect();
        let text = record(root, &path, Record::Rfc, problems);
        let header = text.as_deref().map(records::rfc_header);
        let title = text
            .as_deref()
            .and_then(records::rfc_title)
            .or_else(|| rows.iter().find_map(|r| r.title.clone()))
            .unwrap_or(name);
        let mut decisions: Vec<String> = Vec::new();
        if let Some(header) = &header {
            let named = header
                .decisions
                .iter()
                .chain(rows.iter().flat_map(|r| &r.decisions));
            for (n, dotted) in named {
                if counts(n, *dotted, entries) && !decisions.contains(n) {
                    decisions.push(n.clone());
                }
            }
        }
        let status = header.as_ref().map_or(Status::Unknown, |h| h.status);
        if let (Status::Accepted, Some(text)) = (status, &text) {
            cite(citations, &path, Kind::Rfc, &records::blank_code(text), 1);
            for row in &rows {
                cite(citations, &index_file, Kind::Rfc, &row.text, row.line);
            }
        }
        rfcs.push(Rfc {
            number,
            title,
            path,
            read: header.is_some(),
            status,
            line: header.as_ref().map_or(1, |h| h.line),
            built: header.and_then(|h| h.built),
            decisions,
            rows,
        });
    }
    RfcFolder::Read {
        rfcs,
        index_readable,
    }
}

/// One error for a pattern that can't say which files are tests. Their citations would count as
/// code, so it is an error like a missing path (§10). `quiet` when a code path already has an error.
fn pattern_problem(
    pattern: &Listed,
    config: &Config,
    quiet: bool,
    matched: bool,
) -> Option<Finding> {
    let written = &pattern.path;
    let (text, fix) = if written.chars().all(|c| c == '*') {
        (
            format!(
                "The tests pattern {written} matches every file, so all code would count as tests."
            ),
            "Add part of the name, as in *_test.go. If a whole folder holds tests, list the folder.",
        )
    } else if config.code.as_ref().is_none_or(Vec::is_empty) {
        (
            format!(
                "The tests pattern {written} looks in the code paths, and precedent.toml lists none."
            ),
            "Add the folder that holds these tests to code.",
        )
    } else if !matched && !quiet {
        (
            format!("No file that check reads under the code paths has a name like {written}."),
            "Correct it, or take it out of precedent.toml. Only * is special, and it is compared with the file's name, not its folder.",
        )
    } else {
        return None;
    };
    Some(problem(
        "unmatched-pattern",
        "precedent.toml",
        Some(pattern.line),
        text,
        fix,
    ))
}

/// Reads every code and test file once, and returns what each listed path holds.
fn read_folders(
    root: &Path,
    config: &Config,
    present: &Present,
    entries: Option<&[Decision]>,
    citations: &mut Vec<Citation>,
    problems: &mut Vec<Finding>,
) -> (Vec<Folder>, LeftOut) {
    let all: Vec<PathBuf> = present.code.iter().chain(&present.tests).cloned().collect();
    // A record file is read once, as a record, even when a listed folder holds it.
    let record_files = [present.rules, Some(&config.decisions)];
    let without_rfcs: Vec<PathBuf> = present
        .ignored
        .iter()
        .cloned()
        .chain(
            record_files
                .into_iter()
                .flatten()
                .map(|l| files::normal(&l.path)),
        )
        .collect();
    let skipped: Vec<PathBuf> = without_rfcs
        .iter()
        .cloned()
        .chain(present.rfcs.map(|l| files::normal(&l.path)))
        .collect();
    let scan = files::scan(root, &all, &skipped);
    for e in &scan.errors {
        problems.push(problem(
            "unreadable-file",
            &label(&e.path),
            None,
            format!("The folder can't be read: {}.", e.why),
            "Fix its permissions, or take it out of precedent.toml.",
        ));
    }
    let mut left_out = LeftOut {
        by_gitignore: scan.left_out,
        ..LeftOut::default()
    };
    // A pattern of only stars is no pattern, so the files stay code.
    let patterns: Vec<&str> = present
        .patterns
        .iter()
        .map(|l| l.path.as_str())
        .filter(|p| p.chars().any(|c| c != '*'))
        .collect();
    // The files under the code paths whose names match each pattern, read or not.
    let mut matched: BTreeMap<&str, BTreeSet<PathBuf>> = BTreeMap::new();
    // Each file read, with how many citations it holds that count.
    let mut read: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for path in &scan.files {
        let full = root.join(path);
        if files::is_folder_link(&full) {
            left_out.folder_links += 1;
            continue;
        }
        let file = label(path);
        let mut named_as_test = false;
        if present.code.iter().any(|c| path.starts_with(c)) {
            for &pattern in &patterns {
                if files::name_matches(pattern, path) {
                    matched.entry(pattern).or_default().insert(path.clone());
                    named_as_test = true;
                }
            }
        }
        match load_file(&full) {
            Decoded::Text(text) => {
                let kind = if named_as_test || present.tests.iter().any(|t| path.starts_with(t)) {
                    Kind::Test
                } else {
                    Kind::Code
                };
                let before = citations.len();
                cite(citations, &file, kind, &text, 1);
                let held = citations[before..].iter().filter(|c| counted(c, entries));
                read.insert(path.clone(), held.count());
            }
            Decoded::NotText | Decoded::NotUtf8 => left_out.not_text += 1,
            Decoded::Failed(why) => {
                let fix = if why.starts_with("it is a link") {
                    "Remove the link, or point it at a file that exists."
                } else {
                    "Fix its permissions or remove it, or add it to ignore in precedent.toml."
                };
                problems.push(problem(
                    "unreadable-file",
                    &file,
                    None,
                    format!("The file can't be read: {why}."),
                    fix,
                ));
            }
        }
    }
    if present.rfcs.is_some() {
        let with_rfcs: BTreeSet<PathBuf> = files::scan(root, &all, &without_rfcs).files;
        left_out.in_rfcs = Some(with_rfcs.len() - scan.files.len());
    }
    let count = |path: String, under: Vec<usize>| Folder {
        path,
        files: under.len(),
        citations: under.iter().sum(),
    };
    let under = |listed: &Path| {
        let held = read.iter().filter(|(r, _)| r.starts_with(listed));
        count(label(listed), held.map(|(_, n)| *n).collect())
    };
    let mut folders: Vec<Folder> = present.code.iter().map(|p| under(p)).collect();
    // A code path that is missing, or a folder that can't be read, may hold the matches.
    let quiet =
        present.code.len() < config.code.iter().flatten().count() || !scan.errors.is_empty();
    for item in config.tests.iter().flatten() {
        if !files::is_pattern(&item.path) {
            let path = files::normal(&item.path);
            if present.tests.contains(&path) {
                folders.push(under(&path));
            }
            continue;
        }
        let found = matched.get(item.path.as_str());
        match pattern_problem(item, config, quiet, found.is_some()) {
            Some(problem) => problems.push(problem),
            None => {
                let held = found.into_iter().flatten().filter_map(|f| read.get(f));
                folders.push(count(item.path.clone(), held.copied().collect()));
            }
        }
    }
    (folders, left_out)
}

fn decisions_from(
    root: &Path,
    present: Option<&Listed>,
    path: &str,
    problems: &mut Vec<Finding>,
) -> Option<(String, Vec<Decision>)> {
    let text = present.and_then(|_| record(root, path, Record::Decisions, problems))?;
    let entries = records::decisions(&text);
    Some((text, entries))
}

/// Reads `precedent.toml` and the decisions file alone, without touching any other listed path (§22).
pub(crate) fn load_decisions(root: &Path) -> Result<DecisionsFile, String> {
    let config = config::load(root)?;
    let mut problems = Vec::new();
    let present = check_file(root, "decisions", &config.decisions, &mut problems);
    let path = shown(&config.decisions);
    let entries = decisions_from(root, present, &path, &mut problems).map(|(_, entries)| entries);
    Ok(DecisionsFile {
        decisions_line: config.decisions.line,
        path,
        entries,
        problems,
    })
}

impl Repo {
    /// Whether a citation counts: every one does, except a dotted number with no decision (§9).
    pub fn counts(&self, citation: &Citation) -> bool {
        counted(citation, self.decisions.as_deref())
    }

    /// Reads the repo at `root`. An `Err` means it couldn't be read at all, and says why.
    pub fn load(root: &Path) -> Result<Repo, String> {
        let config = config::load(root)?;
        let mut problems = Vec::new();
        let mut citations = Vec::new();
        let present = present(root, &config, &mut problems);
        let decisions_path = shown(&config.decisions);
        let rfcs_path = config.rfcs.as_ref().map(shown).unwrap_or_default();

        // RFC numbers come first, because every other file may cite them.
        let rfc_names = present
            .rfcs
            .and_then(|_| rfc_files(root, &rfcs_path, &mut problems));

        let (decisions_text, decisions) =
            match decisions_from(root, present.decisions, &decisions_path, &mut problems) {
                Some((text, entries)) => (Some(text), Some(entries)),
                None => (None, None),
            };
        let almost = decisions_text
            .as_deref()
            .map_or_else(Vec::new, records::almost_entries);

        let rules = present.rules.map(|l| {
            let path = shown(l);
            let text = record(root, &path, Record::Rules, &mut problems);
            if let Some(text) = &text {
                cite(
                    &mut citations,
                    &path,
                    Kind::Rules,
                    &records::blank_code(text),
                    1,
                );
            }
            Rules {
                path,
                read: text.is_some(),
            }
        });
        if let Some(text) = &decisions_text {
            let blanked = records::blank_code(text);
            cite(
                &mut citations,
                &decisions_path,
                Kind::Decisions,
                &blanked,
                1,
            );
        }

        let rfcs = match rfc_names {
            Some(files) => read_rfcs(
                root,
                &rfcs_path,
                files,
                decisions.as_deref(),
                &mut citations,
                &mut problems,
            ),
            None if config.rfcs.is_none() => RfcFolder::NotListed,
            None => RfcFolder::Unavailable,
        };

        let (folders, left_out) = read_folders(
            root,
            &config,
            &present,
            decisions.as_deref(),
            &mut citations,
            &mut problems,
        );
        let ignored = present.ignored.iter().map(|p| label(p)).collect();

        Ok(Repo {
            rules,
            decisions_path,
            decisions,
            almost,
            rfcs,
            rfcs_path,
            folders,
            ignored,
            left_out,
            citations,
            problems,
            config,
        })
    }
}
