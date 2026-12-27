//! What `status`, `impact` and `coverage` share: they stop where `check` can't run, and they say
//! when their answer may be incomplete (§22).

use crate::check::Report;
use crate::records::Decision;
use crate::repo::Repo;
use crate::style::{COMMAND, paint, visible};
use std::path::Path;

/// Reads the repo for a command that reports on decisions. Unlike `check`, it stops when the
/// decisions file can't be read, because an empty list would read as nothing to do.
pub(crate) fn open(root: &Path) -> Result<Repo, String> {
    let repo = Repo::load(root)?;
    if repo.decisions.is_some() {
        return Ok(repo);
    }
    let path = &repo.decisions_path;
    // Said as one sentence each, ending in what to do next.
    if let Some(problem) = repo.problems.iter().find(|p| p.file == *path) {
        let why = &problem.problem;
        return Err(if problem.kind == "unfinished-merge" {
            format!(
                "{path} has an unfinished merge. Choose what to keep and delete the <<<<<<<, ======= and >>>>>>> lines, then run this again."
            )
        } else if why.contains("zero byte") {
            format!(
                "{path} has a zero byte, so it isn't text. Save it as plain text, then run this again."
            )
        } else if why.contains("UTF-8") {
            format!(
                "{path} isn't valid UTF-8, so it can't be read. Save it as UTF-8 text, then run this again."
            )
        } else {
            format!("{path}: {why} Fix the file, then run this again.")
        });
    }
    let listed = repo
        .problems
        .iter()
        .find(|p| p.file == "precedent.toml" && p.line == Some(repo.config.decisions.line));
    Err(match listed {
        Some(p) if p.kind == "folder-path" => format!(
            "{} {}, then run this again.",
            p.problem,
            p.fix.trim_end_matches('.')
        ),
        Some(p) if p.kind != "missing-path" => {
            // `check` ends its sentence with why the file couldn't be reached.
            let why = p
                .problem
                .rsplit(": ")
                .next()
                .unwrap_or_default()
                .trim_end_matches('.');
            let fix = if why == "permission denied" {
                "Fix the permissions on it and the folders above it"
            } else {
                "Point decisions at your file of numbered entries"
            };
            format!(
                "precedent.toml lists {path} as the decisions file, but it can't be read: {why}. {fix}, then run this again."
            )
        }
        _ => format!(
            "precedent.toml lists {path} as the decisions file, but there is no such file. Create it, or point decisions at your file of numbered entries."
        ),
    })
}

/// The entries that share one number. `check` reports the repeat, and here they are one decision.
pub(crate) struct Numbered<'a> {
    pub number: &'a str,
    /// The first entry's title.
    pub title: &'a str,
    pub entries: Vec<&'a Decision>,
}

/// The decisions in file order, each number once.
pub(crate) fn numbered(entries: &[Decision]) -> Vec<Numbered<'_>> {
    let mut out: Vec<Numbered> = Vec::new();
    for d in entries {
        match out.iter_mut().find(|n| n.number == d.number) {
            Some(n) => n.entries.push(d),
            None => out.push(Numbered {
                number: &d.number,
                title: &d.title,
                entries: vec![d],
            }),
        }
    }
    out
}

/// The last line of a list, when `check` finds errors that may have left something out.
pub(crate) fn incomplete(check: &Report) -> Option<String> {
    let errors = check.errors();
    (errors > 0).then(|| {
        format!(
            "check finds {}, so this list may be incomplete. Run {}.",
            count(errors, "error"),
            paint(COMMAND, "precedent check")
        )
    })
}

/// What to say when the decisions file holds no entry, so nobody reads silence as all is well.
pub(crate) fn no_entries(path: &str) -> String {
    let path = visible(path);
    format!("{path} has no numbered entries yet. Add one as ## 1. Title: **choice**.")
}

pub(crate) fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
