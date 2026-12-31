//! Turns what was read from a repo into findings and a summary.

use crate::citations::Cited;
use crate::records::{Decision, Status};
use crate::repo::{Kind, Repo, Rfc, RfcFolder};
use crate::report::count;
use crate::style::{
    BAD, COMMAND, GOOD, HEADING, PLAIN, QUIET, WARNING, WIDEST, numbers, paint, visible,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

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
            let (style, level) = if f.level == Level::Error {
                (BAD, "error:")
            } else {
                (WARNING, "warning:")
            };
            let at = match f.line {
                Some(line) => format!("{}:{line}:", f.file),
                None => format!("{}:", f.file),
            };
            // The problem and the fix name files and values from the repo.
            out.push_str(&format!(
                "{} {} {}\n  {}  {}\n",
                paint(HEADING, visible(&at)),
                paint(style, level),
                numbers(PLAIN, &visible(&f.problem)),
                paint(COMMAND, "fix"),
                numbers(PLAIN, &visible(&f.fix))
            ));
        }
        if !self.findings.is_empty() {
            out.push('\n');
        }
        for line in &self.summary {
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
        let errors = count(self.errors(), "error");
        let warnings = count(self.warnings(), "warning");
        if !self.failed(strict) {
            out.push_str(&format!(
                "{} {errors}, {warnings}.\n",
                paint(GOOD, "✓ The links and records hold up.")
            ));
        } else if self.errors() > 0 {
            out.push_str(&format!(
                "{}, {warnings}.\n",
                paint(BAD, format!("✗ {errors}"))
            ));
        } else {
            out.push_str(&format!(
                "{}.\nFailed only because of --strict, which fails on warnings. Without it, this passes.\n",
                paint(BAD, format!("✗ {errors}, {warnings}"))
            ));
        }
        out
    }
}

fn finding(
    kind: &'static str,
    level: Level,
    file: &str,
    line: Option<usize>,
    problem: String,
    fix: &str,
) -> Finding {
    Finding {
        kind,
        level,
        file: file.to_string(),
        line,
        problem,
        fix: fix.to_string(),
    }
}

fn rfc_list(repo: &Repo) -> &[Rfc] {
    match &repo.rfcs {
        RfcFolder::Read { rfcs, .. } => rfcs,
        _ => &[],
    }
}

fn duplicate_rfcs(repo: &Repo, out: &mut Vec<Finding>) {
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let mut first: BTreeMap<&str, String> = BTreeMap::new();
    for rfc in rfc_list(repo) {
        let file = name(&rfc.path);
        let Some(earlier) = first.get(rfc.number.as_str()) else {
            first.insert(&rfc.number, file);
            continue;
        };
        let problem = format!(
            "RFC {} appears in two files, {earlier} and {file}. The second file is the one reported.",
            rfc.number
        );
        out.push(finding(
            "duplicate-rfc",
            Level::Error,
            &rfc.path,
            None,
            problem,
            "Renumber one of the two RFCs.",
        ));
    }
}

fn entry_findings(file: &str, entries: &[Decision], out: &mut Vec<Finding>) {
    let mut seen = BTreeSet::new();
    for d in entries {
        if !seen.insert(&d.number) {
            out.push(finding(
                "duplicate-decision",
                Level::Error,
                file,
                Some(d.line),
                format!(
                    "Entry {} appears twice. The second heading is the one reported.",
                    d.number
                ),
                &format!(
                    "Renumber one of the two entries. Run precedent impact {} and point the citations that meant that one at its new number.",
                    d.number
                ),
            ));
        }
        if d.choice.is_none() {
            out.push(finding(
                "decision-without-choice",
                Level::Warning,
                file,
                Some(d.line),
                format!("Entry {} has a title but no bold choice.", d.number),
                &format!(
                    "Add the choice in bold after the title, as in ## {}. Title: **choice**.",
                    d.number
                ),
            ));
        }
        if d.date.is_none() {
            out.push(finding(
                "decision-without-date",
                Level::Warning,
                file,
                Some(d.line),
                format!("Entry {} has no date.", d.number),
                "Add a line starting Decided and the date, as in Decided YYYY-MM-DD.",
            ));
        }
    }
}

fn rfc_findings(repo: &Repo, out: &mut Vec<Finding>) {
    let RfcFolder::Read {
        rfcs,
        index_readable,
    } = &repo.rfcs
    else {
        return;
    };
    let index_file = format!("{}/README.md", repo.rfcs_path);
    for rfc in rfcs.iter().filter(|r| r.read) {
        let number = &rfc.number;
        if *index_readable && rfc.rows.is_empty() {
            out.push(finding(
                "rfc-not-in-index",
                Level::Warning,
                &rfc.path,
                None,
                format!("RFC {number} has no row in {index_file}."),
                &format!("Add a row for RFC {number} to the index."),
            ));
        }
        if rfc.status == Status::Unknown {
            out.push(finding(
                "rfc-unknown-status",
                Level::Warning,
                &rfc.path,
                Some(rfc.line),
                format!("RFC {number} has a status that is none of Draft, Accepted or Refused."),
                "Set the Status item in the header to Draft, Accepted or Refused.",
            ));
        }
        // With an index that can't be read, the decision may be named there.
        if rfc.status == Status::Accepted && *index_readable && rfc.decisions.is_empty() {
            out.push(finding(
                "accepted-rfc-without-decision",
                Level::Warning,
                &rfc.path,
                Some(rfc.line),
                format!("RFC {number} is Accepted but names no decision, in its header or in its index row."),
                "Name the decision it became, or set the status back to Draft.",
            ));
        }
    }
}

/// What to add to the fix when a heading in the decisions file is almost entry `number`.
fn almost(repo: &Repo, number: &str) -> Option<String> {
    let (_, line) = repo.almost.iter().find(|(n, _)| n == number)?;
    let path = &repo.decisions_path;
    Some(format!(
        " Line {line} of {path} may be meant as entry {number}. If so, write it as ## {number}. Title: **choice**."
    ))
}

/// One error for a decisions file with no entry, in place of one for each citation of it (§10).
fn no_decisions(repo: &Repo, out: &mut Vec<Finding>) {
    if !repo.decisions.as_ref().is_some_and(Vec::is_empty) {
        return;
    }
    let mut cited = repo
        .citations
        .iter()
        .filter(|c| matches!(c.cited, Cited::Decision(_)) && repo.counts(c));
    let Some(first) = cited.next() else {
        return;
    };
    // The first heading that is almost an entry something cites.
    let numbers: BTreeSet<&String> = repo
        .citations
        .iter()
        .filter(|c| repo.counts(c))
        .filter_map(|c| match &c.cited {
            Cited::Decision(n) => Some(n),
            Cited::Rfc(_) => None,
        })
        .collect();
    let near = repo
        .almost
        .iter()
        .find(|(n, _)| numbers.contains(n))
        .and_then(|(n, _)| almost(repo, n))
        .unwrap_or_default();
    let fix = format!(
        "Write each decision as ## 1. Title: **choice**, with the date under it, or point decisions in precedent.toml at the file that has them. For a law or a standard, put a space after the sign, as in § 5.{near}"
    );
    let (path, at) = (
        &repo.decisions_path,
        format!("{}:{}", first.file, first.line),
    );
    let need = match 1 + cited.count() {
        1 => format!("1 citation needs one. It is at {at}."),
        n => format!("{n} citations need one. The first is at {at}."),
    };
    out.push(finding(
        "no-decisions",
        Level::Error,
        path,
        None,
        format!("{path} has no numbered entries, but {need}"),
        &fix,
    ));
}

/// An error for every citation of a decision or RFC that doesn't exist.
fn citation_findings(repo: &Repo, out: &mut Vec<Finding>) {
    // With no entry at all, `no_decisions` says so once.
    let decisions: Option<BTreeSet<&String>> = repo
        .decisions
        .as_ref()
        .filter(|d| !d.is_empty())
        .map(|d| d.iter().map(|d| &d.number).collect());
    let rfcs: BTreeSet<&String> = rfc_list(repo).iter().map(|r| &r.number).collect();
    let dl = &repo.decisions_path;
    let rl = &repo.rfcs_path;
    for c in repo.citations.iter().filter(|c| repo.counts(c)) {
        let line = Some(c.line);
        match &c.cited {
            Cited::Decision(n) => {
                if decisions.as_ref().is_some_and(|d| !d.contains(n)) {
                    // A number inside a range is not on the line, so the finding shows the range.
                    let (by, fix) = match &c.range {
                        Some(range) => (
                            format!(" by the range {range}"),
                            format!(
                                "Split the range so it leaves out {n}, or add entry {n} to {dl}."
                            ),
                        ),
                        None => (
                            String::new(),
                            format!("Cite an existing decision, or add entry {n} to {dl}."),
                        ),
                    };
                    let fix = fix + &almost(repo, n).unwrap_or_default();
                    out.push(finding(
                        "unknown-decision",
                        Level::Error,
                        &c.file,
                        line,
                        format!("§{n} is cited{by} but {dl} has no entry {n}."),
                        &fix,
                    ));
                }
            }
            Cited::Rfc(n) => match &repo.rfcs {
                RfcFolder::Read { .. } if !rfcs.contains(n) => {
                    let fix = if n.len() == 4 {
                        format!("Cite an existing RFC, or add RFC {n} to {rl}.")
                    } else {
                        format!(
                            "RFC numbers have four digits, so pad the number with zeros to four digits, or cite an RFC that exists in {rl}."
                        )
                    };
                    out.push(finding(
                        "unknown-rfc",
                        Level::Error,
                        &c.file,
                        line,
                        format!("RFC {n} is cited but {rl} has no RFC {n}."),
                        &fix,
                    ));
                }
                RfcFolder::NotListed => out.push(finding(
                    "unknown-rfc",
                    Level::Error,
                    &c.file,
                    line,
                    format!("RFC {n} is cited but precedent.toml lists no RFC folder."),
                    "Add an rfcs key to precedent.toml, or cite something else.",
                )),
                _ => {}
            },
        }
    }
}

/// One path that was scanned. A file that wasn't read has no count, because 0 would say it was.
struct Scanned {
    path: String,
    citations: Option<usize>,
    /// What else there is at the path, such as its decisions.
    holds: Option<String>,
}

/// What was scanned, one path to a line, with the citations found under each.
fn scanned(repo: &Repo) -> Vec<String> {
    let cited = |kind| {
        repo.citations
            .iter()
            .filter(|c| c.kind == kind && repo.counts(c))
            .count()
    };
    let mut rows = Vec::new();
    let mut row = |path: &str, citations, holds| {
        rows.push(Scanned {
            path: visible(path),
            citations,
            holds,
        });
    };
    if let Some(rules) = &repo.rules {
        row(&rules.path, rules.read.then(|| cited(Kind::Rules)), None);
    }
    if let Some(entries) = &repo.decisions {
        row(
            &repo.decisions_path,
            Some(cited(Kind::Decisions)),
            Some(count(entries.len(), "decision")),
        );
    }
    if let RfcFolder::Read { rfcs, .. } = &repo.rfcs {
        row(
            &repo.rfcs_path,
            Some(cited(Kind::Rfc)),
            Some(count(rfcs.len(), "RFC")),
        );
    }
    for folder in &repo.folders {
        row(
            &folder.path,
            Some(folder.citations),
            Some(count(folder.files, "file")),
        );
    }

    let width = rows
        .iter()
        .map(|r| r.path.chars().count())
        .max()
        .unwrap_or(0)
        .min(WIDEST);
    let digits = rows
        .iter()
        .filter_map(|r| r.citations)
        .map(|n| n.to_string().len())
        .max()
        .unwrap_or(0)
        .max(3);
    let mut lines = vec![paint(HEADING, "Scanned")];
    lines.extend(rows.iter().map(|r| {
        let mut line = format!("  {:width$}", r.path);
        if let Some(n) = r.citations {
            let word = if n == 1 { "citation" } else { "citations" };
            line.push_str(&format!("  {n:>digits$} {word:9}"));
        }
        if let Some(holds) = &r.holds {
            line.push_str(&format!("   {holds}"));
        }
        line.trim_end().to_string()
    }));
    if rows.is_empty() {
        lines.push("  nothing".to_string());
    }
    lines
}

fn ignored(repo: &Repo) -> String {
    if repo.ignored.is_empty() {
        "Ignored nothing.".to_string()
    } else {
        format!("Ignored {}.", visible(&repo.ignored.join(", ")))
    }
}

/// "Left out nothing" when every count is zero, or else each count.
fn left_out(repo: &Repo) -> String {
    let out = &repo.left_out;
    let counts = [
        out.by_gitignore,
        out.not_text,
        out.folder_links,
        out.in_rfcs.unwrap_or(0),
    ];
    if counts == [0; 4] {
        return "Left out nothing.".to_string();
    }
    let are = if out.not_text == 1 { "isn't" } else { "aren't" };
    let mut parts = vec![
        format!("{} named by .gitignore", count(out.by_gitignore, "file")),
        format!("{} that {are} text", count(out.not_text, "file")),
        if out.folder_links == 1 {
            "1 link to a folder".to_string()
        } else {
            format!("{} links to folders", out.folder_links)
        },
    ];
    if let Some(n) = out.in_rfcs {
        parts.push(format!(
            "{} in the {} folder",
            count(n, "file"),
            visible(&repo.rfcs_path)
        ));
    }
    let last = parts.pop().unwrap_or_default();
    format!("Left out {} and {last}.", parts.join(", "))
}

fn summary(repo: &Repo) -> Vec<String> {
    let mut summary = scanned(repo);
    let mut unread = vec![ignored(repo), left_out(repo)];
    let config = &repo.config;
    let missing: Vec<&str> = [
        ("rules", config.rules.is_none()),
        ("rfcs", config.rfcs.is_none()),
        ("code", config.code.is_none()),
        ("tests", config.tests.is_none()),
        ("ignore", config.ignore.is_none()),
    ]
    .into_iter()
    .filter(|(_, left_out)| *left_out)
    .map(|(key, _)| key)
    .collect();
    if !missing.is_empty() {
        unread.push(format!(
            "Not listed in precedent.toml: {}.",
            missing.join(", ")
        ));
    }
    summary.extend(unread.into_iter().map(|line| paint(QUIET, line)));
    summary
}

impl Repo {
    /// What `check` finds in this repo.
    pub fn check(&self) -> Report {
        // Findings on one line keep this order, and the citations on a line stay left to right.
        let mut findings = Vec::new();
        duplicate_rfcs(self, &mut findings);
        findings.extend(self.problems.iter().cloned());
        if let Some(entries) = &self.decisions {
            entry_findings(&self.decisions_path, entries, &mut findings);
        }
        rfc_findings(self, &mut findings);
        no_decisions(self, &mut findings);
        citation_findings(self, &mut findings);
        findings
            .sort_by(|a, b| (&a.file, a.line.unwrap_or(0)).cmp(&(&b.file, b.line.unwrap_or(0))));
        Report {
            findings,
            summary: summary(self),
        }
    }
}

/// Checks the repo at `root`. An `Err` means it couldn't run, and says why.
pub fn check(root: &Path) -> Result<Report, String> {
    Ok(Repo::load(root)?.check())
}
