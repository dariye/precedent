//! What `status`, `impact` and `coverage` share: they stop where `check` can't run, and they say
//! when their answer may be incomplete (§22).

use crate::repo::Repo;
use std::path::Path;

/// Reads the repo for a command that reports on decisions. Unlike `check`, it stops when the
/// decisions file can't be read, because an empty list would read as nothing to do.
pub(crate) fn open(root: &Path) -> Result<Repo, String> {
    let repo = Repo::load(root)?;
    if repo.decisions.is_some() {
        return Ok(repo);
    }
    let path = &repo.decisions_path;
    if let Some(problem) = repo.problems.iter().find(|p| p.file == *path) {
        return Err(format!(
            "{path}: {} Fix the file, then run this again.",
            problem.problem
        ));
    }
    let listed = repo
        .problems
        .iter()
        .find(|p| p.file == "precedent.toml" && p.line == Some(repo.config.decisions.line));
    Err(match listed {
        Some(p) if p.kind != "missing-path" => format!("{} {}", p.problem, p.fix),
        _ => format!(
            "precedent.toml lists {path} as the decisions file, but there is no such file. Create it, or point decisions at your file of numbered entries."
        ),
    })
}

/// What to say when the decisions file holds no entry, so nobody reads silence as all is well.
pub(crate) fn no_entries(path: &str) -> String {
    format!("{path} has no numbered entries yet. Add one as ## 1. Title: **choice**.")
}

pub(crate) fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
