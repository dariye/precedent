//! `precedent.toml`: where the rules, decisions, RFCs, code and tests are.

use serde::Deserialize;
use std::path::{Component, Path, PathBuf};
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

/// Reads `precedent.toml` in `root`. The error says why a command can't run.
pub fn load(root: &Path) -> Result<Config, String> {
    let path = root.join("precedent.toml");
    // A named pipe or a device would block or never end, so nothing but a regular file is read.
    if std::fs::metadata(&path).is_ok_and(|m| !m.is_file()) {
        return Err(format!(
            "precedent.toml in {} isn't a regular file. Make it a file you can read, or remove it and run precedent init.",
            root.display()
        ));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            if root.join("precedent.toml").is_symlink() {
                return format!("precedent.toml in {} is a link to a file that doesn't exist. Point it at a file that does, or remove it and run precedent init.", root.display());
            }
            if let Some(above) = above(root) {
                return format!("there is no precedent.toml in {}, but there is one in {above}. Run this from {above}.", root.display(), above = above.display());
            }
            return format!("there is no precedent.toml in {}. Run precedent init to create one, or go to the repo root and try again.", root.display());
        }
        format!("can't read precedent.toml in {}: {}. Make it a file you can read, or go to the repo root and try again.", root.display(), e.kind())
    })?;
    parse(&text)
}

/// The nearest folder above `root` with a `precedent.toml`, looking no higher than the top of the
/// git repo `root` is in. It is only named in an error, never used (§8, §21).
fn above(root: &Path) -> Option<PathBuf> {
    let root = std::fs::canonicalize(root).ok()?;
    let mut found = None;
    for folder in root.ancestors() {
        if found.is_none() && folder != root && folder.join("precedent.toml").is_file() {
            found = Some(folder.to_path_buf());
        }
        // The top of a repo. Outside one, nothing above is named.
        if folder.join(".git").symlink_metadata().is_ok() {
            return found;
        }
    }
    None
}

/// Reads the text of a `precedent.toml`, wherever it came from.
pub fn parse(text: &str) -> Result<Config, String> {
    shapes(text)?;
    let raw: Raw = toml::from_str(text).map_err(|e| unusable(text, &e))?;
    let at = |s: Spanned<String>| Listed {
        line: 1 + text[..s.span().start].matches('\n').count(),
        path: s.into_inner(),
    };
    let decisions = raw
        .decisions
        .ok_or("precedent.toml has no decisions key. Add decisions = \"DECISIONS.md\", the file of numbered entries.")?;
    let config = Config {
        rules: raw.rules.map(at),
        decisions: at(decisions),
        rfcs: raw.rfcs.map(at),
        code: raw.code.map(|v| v.into_iter().map(at).collect()),
        tests: raw.tests.map(|v| v.into_iter().map(at).collect()),
        ignore: raw.ignore.map(|v| v.into_iter().map(at).collect()),
    };
    // Paths are relative to the repo root. One that leaves it would be read by nothing and still pass.
    let all = [
        ("rules", config.rules.iter().collect::<Vec<_>>()),
        ("decisions", vec![&config.decisions]),
        ("rfcs", config.rfcs.iter().collect()),
        ("code", config.code.iter().flatten().collect()),
        ("tests", config.tests.iter().flatten().collect()),
        ("ignore", config.ignore.iter().flatten().collect()),
    ];
    for (key, listed) in all {
        for l in listed {
            let path = Path::new(&l.path);
            let why = if path.is_absolute() {
                "an absolute path"
            } else if path.components().any(|c| c == Component::ParentDir) {
                "a path that uses .. to go up"
            } else {
                continue;
            };
            return Err(format!(
                "precedent.toml line {}: {key} lists {}, which is {why}. Paths are relative to the repo root and stay inside it.",
                l.line, l.path
            ));
        }
    }
    Ok(config)
}

/// The parser's message and where it applies. Its own report quotes the line, which in a file
/// that turns out not to be `precedent.toml` can hold anything.
fn unusable(text: &str, e: &toml::de::Error) -> String {
    let at = e.span().and_then(|s| text.get(..s.start)).map(|before| {
        let line = 1 + before.matches('\n').count();
        let column = 1 + before
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count();
        format!(", at line {line}, column {column}")
    });
    format!(
        "precedent.toml can't be used{}: {}",
        at.unwrap_or_default(),
        e.message()
    )
}

/// Says which shape a key takes when it gets the other one. Other mistakes are left to the parser.
fn shapes(text: &str) -> Result<(), String> {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Ok(());
    };
    let one = [
        ("rules", "PRODUCT.md"),
        ("decisions", "DECISIONS.md"),
        ("rfcs", "rfcs"),
    ];
    let list = [
        ("code", "src"),
        ("tests", "tests"),
        ("ignore", "src/vendor"),
    ];
    for (key, example) in one {
        if table.get(key).is_some_and(|v| !v.is_str()) {
            return Err(format!(
                "precedent.toml: {key} takes one path, such as {key} = \"{example}\"."
            ));
        }
    }
    for (key, example) in list {
        let paths = |v: &toml::Value| {
            v.as_array()
                .is_some_and(|all| all.iter().all(toml::Value::is_str))
        };
        if table.get(key).is_some_and(|v| !paths(v)) {
            return Err(format!(
                "precedent.toml: {key} takes a list of paths, such as {key} = [\"{example}\"]."
            ));
        }
    }
    Ok(())
}
