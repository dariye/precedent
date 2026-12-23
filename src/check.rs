//! Turns the config, the records and the files into findings.

use crate::citations::{self, Cited};
use crate::config::{self, Listed};
use crate::files;
use crate::records::{self, Status};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Finding {
    /// A label for tests, not part of the output.
    pub kind: &'static str,
    pub level: Level,
    /// Relative to the repo root, with `/` between parts.
    pub file: String,
    pub line: Option<usize>,
    pub problem: String,
    pub fix: String,
}

pub struct Report {
    pub findings: Vec<Finding>,
    /// What was scanned and what was left out, one line each.
    summary: Vec<String>,
}

impl Report {
    pub fn errors(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.level == Level::Error)
            .count()
    }

    pub fn warnings(&self) -> usize {
        self.findings.len() - self.errors()
    }

    /// Errors always fail. Warnings fail only with `strict`.
    pub fn failed(&self, strict: bool) -> bool {
        self.errors() > 0 || (strict && self.warnings() > 0)
    }

    pub fn render(&self, strict: bool) -> String {
        let mut out = String::new();
        for f in &self.findings {
            let level = if f.level == Level::Error {
                "error"
            } else {
                "warning"
            };
            match f.line {
                Some(line) => out.push_str(&format!("{}:{line}: {level}: {}\n", f.file, f.problem)),
                None => out.push_str(&format!("{}: {level}: {}\n", f.file, f.problem)),
            }
            out.push_str(&format!("  fix: {}\n", f.fix));
        }
        if !self.findings.is_empty() {
            out.push('\n');
        }
        for line in &self.summary {
            out.push_str(line);
            out.push('\n');
        }
        let (e, w) = (self.errors(), self.warnings());
        out.push_str(&format!(
            "{e} {}, {w} {}.\n",
            if e == 1 { "error" } else { "errors" },
            if w == 1 { "warning" } else { "warnings" }
        ));
        if !self.failed(strict) {
            out.push_str("The links and records hold up.\n");
        } else if strict && e == 0 {
            out.push_str(
                "Failed only because of --strict, which fails on warnings. Without it, this passes.\n",
            );
        }
        out
    }
}

/// Which RFC numbers exist, or why that isn't known.
enum Rfcs {
    Known(BTreeSet<String>),
    NotListed,
    Unavailable,
}

/// What a citation can be checked against.
struct Known {
    decisions: Option<BTreeSet<String>>,
    decisions_label: String,
    rfcs: Rfcs,
    rfcs_label: String,
}

struct Run<'a> {
    root: &'a Path,
    findings: Vec<Finding>,
}

enum Loaded {
    Text(String),
    NotText,
    Failed(String),
}

fn load(path: &Path) -> Loaded {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) => {
            return match fs::read_link(path) {
                Ok(target) => Loaded::Failed(format!(
                    "it is a link to {}, which doesn't exist",
                    target.display()
                )),
                Err(_) => Loaded::Failed(e.to_string()),
            };
        }
    };
    // A named pipe or a device would block or never end, so nothing but a regular file is opened.
    if !meta.is_file() {
        return Loaded::Failed("it isn't a regular file".to_string());
    }
    match fs::read(path) {
        Err(e) => Loaded::Failed(e.to_string()),
        Ok(bytes) if bytes.contains(&0) => Loaded::NotText,
        Ok(bytes) => match String::from_utf8(bytes) {
            // One leading byte order mark is ignored, so it can't hide a heading on the first line.
            Ok(text) => match text.strip_prefix('\u{feff}') {
                Some(rest) => Loaded::Text(rest.to_string()),
                None => Loaded::Text(text),
            },
            Err(_) => Loaded::Failed(
                "it isn't valid UTF-8, so a citation in it can't be read".to_string(),
            ),
        },
    }
}

fn label(path: &Path) -> String {
    match path.to_string_lossy().replace('\\', "/") {
        shown if shown.is_empty() => ".".to_string(),
        shown => shown,
    }
}

/// What to do about a folder that can't be read.
const FIX_FOLDER: &str =
    "Make it a folder you can read, or fix its permissions, or take it out of precedent.toml.";

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

impl Run<'_> {
    fn add(
        &mut self,
        kind: &'static str,
        level: Level,
        file: &str,
        line: Option<usize>,
        problem: String,
        fix: &str,
    ) {
        self.findings.push(Finding {
            kind,
            level,
            file: file.to_string(),
            line,
            problem,
            fix: fix.to_string(),
        });
    }

    /// Reads a rules, decisions or RFC file. A zero byte is an error here, not a skip.
    fn record(&mut self, rel: &str) -> Option<String> {
        match load(&self.root.join(rel)) {
            Loaded::Text(text) => Some(text),
            Loaded::NotText => {
                let problem = format!(
                    "{rel} has a zero byte, so it isn't text and its citations can't be read."
                );
                self.add(
                    "unreadable-file",
                    Level::Error,
                    rel,
                    None,
                    problem,
                    "Save it as plain text, or take it out of precedent.toml.",
                );
                None
            }
            Loaded::Failed(why) => {
                let problem = format!("The file can't be read: {why}.");
                self.add(
                    "unreadable-file",
                    Level::Error,
                    rel,
                    None,
                    problem,
                    "Save it as UTF-8 text, or take it out of precedent.toml.",
                );
                None
            }
        }
    }

    /// An error for every citation of a decision or RFC that doesn't exist.
    fn cite(&mut self, known: &Known, file: &str, text: &str, first_line: usize) {
        for found in citations::find(text) {
            let line = Some(first_line + found.line - 1);
            match found.cited {
                Cited::Decision(n) => {
                    let Some(decisions) = &known.decisions else {
                        continue;
                    };
                    if !decisions.contains(&n) {
                        let dl = &known.decisions_label;
                        let problem = format!("§{n} is cited but {dl} has no entry {n}.");
                        self.add(
                            "unknown-decision",
                            Level::Error,
                            file,
                            line,
                            problem,
                            &format!("Cite an existing decision, or add entry {n} to {dl}."),
                        );
                    }
                }
                Cited::Rfc(n) => match &known.rfcs {
                    Rfcs::Known(set) if !set.contains(&n) => {
                        let rl = &known.rfcs_label;
                        let problem = format!("RFC {n} is cited but {rl} has no RFC {n}.");
                        self.add(
                            "unknown-rfc",
                            Level::Error,
                            file,
                            line,
                            problem,
                            &if n.len() == 4 {
                                format!("Cite an existing RFC, or add RFC {n} to {rl}.")
                            } else {
                                format!("RFC numbers have four digits, so pad the number with zeros to four digits, or cite an RFC that exists in {rl}.")
                            },
                        );
                    }
                    Rfcs::NotListed => {
                        let problem =
                            format!("RFC {n} is cited but precedent.toml lists no RFC folder.");
                        self.add(
                            "unknown-rfc",
                            Level::Error,
                            file,
                            line,
                            problem,
                            "Add an rfcs key to precedent.toml, or cite something else.",
                        );
                    }
                    _ => {}
                },
            }
        }
    }
}

/// Checks the repo at `root`. An `Err` means it couldn't run, and says why.
pub fn check(root: &Path) -> Result<Report, String> {
    let cfg = config::load(root)?;
    let mut run = Run {
        root,
        findings: Vec::new(),
    };

    // A listed path that is missing, or can't be looked at, is one error, whatever depends on it stays quiet.
    let exists = |run: &mut Run, key: &str, l: &Listed| {
        let found = fs::metadata(root.join(files::normal(&l.path)));
        let Err(e) = found else {
            return true;
        };
        if e.kind() == io::ErrorKind::NotFound {
            let problem = format!("The {key} path {} is listed but doesn't exist.", l.path);
            run.add(
                "missing-path",
                Level::Error,
                "precedent.toml",
                Some(l.line),
                problem,
                "Create it, or take it out of precedent.toml.",
            );
        } else {
            let problem = format!(
                "The {key} path {} is listed but can't be read: {}.",
                l.path,
                e.kind()
            );
            run.add(
                "unreadable-file",
                Level::Error,
                "precedent.toml",
                Some(l.line),
                problem,
                "Fix the permissions on it and the folders above it, or take it out of precedent.toml.",
            );
        }
        false
    };
    let rules = cfg.rules.as_ref().filter(|l| exists(&mut run, "rules", l));
    let decisions = Some(&cfg.decisions).filter(|l| exists(&mut run, "decisions", l));
    let rfcs = cfg.rfcs.as_ref().filter(|l| exists(&mut run, "rfcs", l));
    let listed = |run: &mut Run, key: &str, paths: &Option<Vec<Listed>>| -> Vec<PathBuf> {
        let mut there = Vec::new();
        for l in paths.iter().flatten() {
            if exists(run, key, l) {
                there.push(files::normal(&l.path));
            }
        }
        there
    };
    let code = listed(&mut run, "code", &cfg.code);
    let tests = listed(&mut run, "tests", &cfg.tests);
    let ignored = listed(&mut run, "ignore", &cfg.ignore);

    let mut summary_parts: Vec<String> = Vec::new();
    let mut known = Known {
        decisions: None,
        decisions_label: label(&files::normal(&cfg.decisions.path)),
        rfcs: if cfg.rfcs.is_none() {
            Rfcs::NotListed
        } else {
            Rfcs::Unavailable
        },
        rfcs_label: cfg
            .rfcs
            .as_ref()
            .map(|l| label(&files::normal(&l.path)))
            .unwrap_or_default(),
    };

    // RFC numbers come first, because every other file may cite them.
    let mut rfc_files: Vec<(String, String)> = Vec::new();
    let mut rfcs_readable = true;
    if let Some(l) = rfcs {
        let name = Regex::new(r"^(\d{4})-.+\.md$").unwrap();
        let mut names: Vec<String> = Vec::new();
        match fs::read_dir(root.join(files::normal(&l.path))) {
            Ok(entries) => {
                for entry in entries {
                    match entry {
                        Ok(e) if !e.path().is_dir() => {
                            names.push(e.file_name().to_string_lossy().into_owned())
                        }
                        Ok(_) => {}
                        Err(e) => {
                            let problem =
                                format!("An entry in the RFC folder can't be read: {}.", e.kind());
                            run.add(
                                "unreadable-file",
                                Level::Error,
                                &known.rfcs_label,
                                None,
                                problem,
                                FIX_FOLDER,
                            );
                        }
                    }
                }
            }
            Err(e) => {
                let problem = format!("The RFC folder can't be read: {}.", e.kind());
                run.add(
                    "unreadable-file",
                    Level::Error,
                    &known.rfcs_label,
                    None,
                    problem,
                    FIX_FOLDER,
                );
                rfcs_readable = false;
            }
        }
        names.sort();
        let mut first: BTreeMap<String, String> = BTreeMap::new();
        for file in names {
            let Some(c) = name.captures(&file) else {
                continue;
            };
            let path = format!("{}/{file}", known.rfcs_label);
            match first.get(&c[1]) {
                Some(earlier) => {
                    let problem = format!(
                        "RFC {} appears in two files, {earlier} and {file}. The second file is the one reported.",
                        &c[1]
                    );
                    run.add(
                        "duplicate-rfc",
                        Level::Error,
                        &path,
                        None,
                        problem,
                        "Renumber one of the two RFCs.",
                    );
                }
                None => {
                    first.insert(c[1].to_string(), file.clone());
                }
            }
            rfc_files.push((c[1].to_string(), path));
        }
        if rfcs_readable {
            known.rfcs = Rfcs::Known(first.into_keys().collect());
        }
    }

    if let Some(l) = rules {
        summary_parts.push(label(&files::normal(&l.path)));
    }

    // Decisions.
    let decisions_text = decisions.and_then(|l| run.record(&label(&files::normal(&l.path))));
    if let Some(text) = &decisions_text {
        let file = known.decisions_label.clone();
        let entries = records::decisions(text);
        let mut seen = BTreeSet::new();
        for d in &entries {
            if !seen.insert(d.number.clone()) {
                run.add(
                    "duplicate-decision",
                    Level::Error,
                    &file,
                    Some(d.line),
                    format!(
                        "Entry {} appears twice. The second heading is the one reported.",
                        d.number
                    ),
                    "Renumber one of the two entries.",
                );
            }
            if !d.has_choice {
                run.add(
                    "decision-without-choice",
                    Level::Warning,
                    &file,
                    Some(d.line),
                    format!("Entry {} has a title but no bold choice.", d.number),
                    &format!(
                        "Add the choice in bold after the title, as in ## {}. Title: **choice**.",
                        d.number
                    ),
                );
            }
            if !d.has_date {
                run.add(
                    "decision-without-date",
                    Level::Warning,
                    &file,
                    Some(d.line),
                    format!("Entry {} has no date.", d.number),
                    "Add a line starting Decided and the date, as in Decided YYYY-MM-DD.",
                );
            }
        }
        summary_parts.push(format!("{file} ({})", count(entries.len(), "decision")));
        known.decisions = Some(seen);
    }

    // Rules.
    if let Some(l) = rules {
        let file = label(&files::normal(&l.path));
        if let Some(text) = run.record(&file) {
            run.cite(&known, &file, &records::blank_code(&text), 1);
        }
    }
    if let Some(text) = &decisions_text {
        let file = known.decisions_label.clone();
        run.cite(&known, &file, &records::blank_code(text), 1);
    }

    // RFCs and their index.
    if rfcs.is_some() && rfcs_readable {
        let index_file = format!("{}/README.md", known.rfcs_label);
        // Only a missing index means no rows. A broken link or an unreadable one is reported by record().
        let missing = matches!(
            fs::symlink_metadata(root.join(&index_file)),
            Err(ref e) if e.kind() == io::ErrorKind::NotFound
        );
        let index = if missing {
            Some(Vec::new())
        } else {
            run.record(&index_file).map(|t| records::index_rows(&t))
        };
        let index_readable = index.is_some();
        let rows = index.unwrap_or_default();
        for (number, path) in &rfc_files {
            let Some(text) = run.record(path) else {
                continue;
            };
            let header = records::rfc_header(&text);
            let mine: Vec<_> = rows.iter().filter(|r| &r.number == number).collect();
            if index_readable && mine.is_empty() {
                run.add(
                    "rfc-not-in-index",
                    Level::Warning,
                    path,
                    None,
                    format!("RFC {number} has no row in {index_file}."),
                    &format!("Add a row for RFC {number} to the index."),
                );
            }
            match header.status {
                Status::Unknown => run.add(
                    "rfc-unknown-status",
                    Level::Warning,
                    path,
                    Some(header.line),
                    format!(
                        "RFC {number} has a status that is none of Draft, Accepted or Refused."
                    ),
                    "Set the Status item in the header to Draft, Accepted or Refused.",
                ),
                Status::Accepted => {
                    if !header.names_decision
                        && index_readable
                        && !mine.iter().any(|r| r.names_decision)
                    {
                        run.add("accepted-rfc-without-decision", Level::Warning, path, Some(header.line), format!("RFC {number} is Accepted but names no decision, in its header or in its index row."), "Name the decision it became, or set the status back to Draft.");
                    }
                    run.cite(&known, path, &records::blank_code(&text), 1);
                    for row in mine {
                        run.cite(&known, &index_file, &row.text, row.line);
                    }
                }
                Status::Draft | Status::Refused => {}
            }
        }
        summary_parts.push(format!(
            "{} ({})",
            known.rfcs_label,
            count(rfc_files.len(), "RFC")
        ));
    }

    // Code and tests, each file once.
    let all: Vec<PathBuf> = code.iter().chain(&tests).cloned().collect();
    // A record file is read once, as a record, even when a listed folder holds it.
    let records: Vec<PathBuf> = [rules, Some(&cfg.decisions), rfcs]
        .into_iter()
        .flatten()
        .map(|l| files::normal(&l.path))
        .collect();
    let skipped: Vec<PathBuf> = ignored.iter().chain(&records).cloned().collect();
    let without_rfcs: Vec<PathBuf> = ignored
        .iter()
        .cloned()
        .chain(
            [rules, Some(&cfg.decisions)]
                .into_iter()
                .flatten()
                .map(|l| files::normal(&l.path)),
        )
        .collect();
    let scan = files::scan(root, &all, &skipped);
    for e in &scan.errors {
        run.add(
            "unreadable-file",
            Level::Error,
            &label(&e.path),
            None,
            format!("The folder can't be read: {}.", e.why),
            "Fix its permissions, or take it out of precedent.toml.",
        );
    }
    let mut read: BTreeSet<PathBuf> = BTreeSet::new();
    let mut not_text = 0;
    let mut folder_links = 0;
    for path in &scan.files {
        let full = root.join(path);
        let file = label(path);
        // A link to a folder is not followed.
        if fs::symlink_metadata(&full).is_ok_and(|m| m.is_symlink())
            && fs::metadata(&full).is_ok_and(|m| m.is_dir())
        {
            folder_links += 1;
            continue;
        }
        match load(&full) {
            Loaded::Text(text) => {
                run.cite(&known, &file, &text, 1);
                read.insert(path.clone());
            }
            Loaded::NotText => not_text += 1,
            Loaded::Failed(why) => {
                let fix = if why.starts_with("it is a link") {
                    "Remove the link, or point it at a file that exists."
                } else {
                    "Save it as UTF-8 text, or add its folder to ignore in precedent.toml."
                };
                run.add(
                    "unreadable-file",
                    Level::Error,
                    &file,
                    None,
                    format!("The file can't be read: {why}."),
                    fix,
                );
            }
        }
    }
    for p in code.iter().chain(&tests) {
        let n = read.iter().filter(|r| r.starts_with(p)).count();
        summary_parts.push(format!("{} ({})", label(p), count(n, "file")));
    }

    let mut summary = vec![format!("Scanned {}.", summary_parts.join(", "))];
    let ignore_list = ignored.iter().map(|p| label(p)).collect::<Vec<_>>();
    let are = if not_text == 1 { "isn't" } else { "aren't" };
    let mut left_out = vec![
        format!("{} named by .gitignore", count(scan.left_out, "file")),
        format!("{} that {are} text", count(not_text, "file")),
        if folder_links == 1 {
            "1 link to a folder".to_string()
        } else {
            format!("{folder_links} links to folders")
        },
    ];
    // Files in a listed code or tests folder that are read as RFC files instead.
    if rfcs.is_some() {
        let kept_out = files::scan(root, &all, &without_rfcs).files.len() - scan.files.len();
        left_out.push(format!(
            "{} in the {} folder",
            count(kept_out, "file"),
            known.rfcs_label
        ));
    }
    let last = left_out.pop().unwrap_or_default();
    summary.push(format!(
        "{} Left out {} and {last}.",
        if ignore_list.is_empty() {
            "Ignored nothing.".to_string()
        } else {
            format!("Ignored {}.", ignore_list.join(", "))
        },
        left_out.join(", "),
    ));
    let missing: Vec<&str> = [
        ("rules", cfg.rules.is_none()),
        ("rfcs", cfg.rfcs.is_none()),
        ("code", cfg.code.is_none()),
        ("tests", cfg.tests.is_none()),
        ("ignore", cfg.ignore.is_none()),
    ]
    .into_iter()
    .filter(|(_, left_out)| *left_out)
    .map(|(key, _)| key)
    .collect();
    if !missing.is_empty() {
        summary.push(format!(
            "Not listed in precedent.toml: {}.",
            missing.join(", ")
        ));
    }

    let mut findings = run.findings;
    // Findings on one line are made left to right, and the sort keeps their order.
    findings.sort_by(|a, b| (&a.file, a.line.unwrap_or(0)).cmp(&(&b.file, b.line.unwrap_or(0))));
    Ok(Report { findings, summary })
}
