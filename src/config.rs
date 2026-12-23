//! `precedent.toml`: where the rules, decisions, RFCs, code and tests are.

use serde::Deserialize;
use std::path::Path;
use toml::Spanned;

/// A path as written in `precedent.toml`, with its line there.
#[derive(Clone, Debug)]
pub struct Listed {
    pub path: String,
    pub line: usize,
}

#[derive(Debug)]
pub struct Config {
    pub rules: Option<Listed>,
    pub decisions: Listed,
    pub rfcs: Option<Listed>,
    pub code: Option<Vec<Listed>>,
    pub tests: Option<Vec<Listed>>,
    pub ignore: Option<Vec<Listed>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    rules: Option<Spanned<String>>,
    decisions: Option<Spanned<String>>,
    rfcs: Option<Spanned<String>>,
    code: Option<Vec<Spanned<String>>>,
    tests: Option<Vec<Spanned<String>>>,
    ignore: Option<Vec<Spanned<String>>>,
}

/// Reads `precedent.toml` in `root`. The error says why `check` can't run.
pub fn load(root: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(root.join("precedent.toml")).map_err(|e| {
        format!("can't read precedent.toml in {}: {e}. Create one that lists decisions, and the other keys you use.", root.display())
    })?;
    let raw: Raw =
        toml::from_str(&text).map_err(|e| format!("precedent.toml can't be used: {e}"))?;
    let at = |s: Spanned<String>| Listed {
        line: 1 + text[..s.span().start].matches('\n').count(),
        path: s.into_inner(),
    };
    let decisions = raw
        .decisions
        .ok_or("precedent.toml has no decisions key. Add decisions = \"DECISIONS.md\", the file of numbered entries.")?;
    Ok(Config {
        rules: raw.rules.map(at),
        decisions: at(decisions),
        rfcs: raw.rfcs.map(at),
        code: raw.code.map(|v| v.into_iter().map(at).collect()),
        tests: raw.tests.map(|v| v.into_iter().map(at).collect()),
        ignore: raw.ignore.map(|v| v.into_iter().map(at).collect()),
    })
}
