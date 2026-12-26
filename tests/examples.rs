//! Runs every folder in examples/ through the library and the real binary.

mod common;

use common::{examples_dir, run};
use precedent::{Level, check};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Expected {
    check: String,
    strict: String,
    #[serde(default)]
    finding: Vec<Want>,
}

#[derive(Deserialize)]
struct Want {
    kind: String,
    level: String,
    file: String,
    line: Option<usize>,
    cites: Option<String>,
    problem: String,
    fix: String,
}

/// Every folder in examples/, found by listing so none can be left out.
fn examples() -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(examples_dir()).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            found.push((
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            ));
        }
    }
    found.sort();
    found
}

fn expected(dir: &Path) -> Expected {
    let text =
        fs::read_to_string(dir.join("expected.toml")).expect("an example needs an expected.toml");
    toml::from_str(&text).unwrap()
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Error => "error",
        Level::Warning => "warning",
    }
}

#[test]
fn examples_are_found_by_listing() {
    let all = examples();
    assert!(all.len() >= 30, "only {} examples found", all.len());
    for (name, dir) in &all {
        assert!(
            dir.join("expected.toml").is_file(),
            "{name} has no expected.toml"
        );
        assert!(dir.join("repo").is_dir(), "{name} has no repo folder");
    }
}

#[test]
fn every_example_gives_exactly_its_findings() {
    for (name, dir) in examples() {
        let want = expected(&dir);
        let report =
            check(&dir.join("repo")).unwrap_or_else(|e| panic!("{name}: could not run: {e}"));
        assert_eq!(
            report.failed(false),
            want.check == "fail",
            "{name}: check result"
        );
        assert_eq!(
            report.failed(true),
            want.strict == "fail",
            "{name}: strict result"
        );
        // Both lists are in file, line, place-in-line order, so findings are compared pair by pair.
        assert_eq!(
            report.findings.len(),
            want.finding.len(),
            "{name}: expected {} findings, got {:#?}",
            want.finding.len(),
            report.findings
        );
        for (got, want) in report.findings.iter().zip(&want.finding) {
            let ctx = format!("{name}: {} in {}", want.kind, want.file);
            assert_eq!(got.kind, want.kind, "{ctx}: kind");
            assert_eq!(level_name(got.level), want.level, "{ctx}: level");
            assert_eq!(got.file, want.file, "{ctx}: file");
            assert_eq!(got.line, want.line, "{ctx}: line");
            assert!(
                !want.problem.is_empty() && !want.fix.is_empty(),
                "{ctx}: expected.toml needs problem and fix"
            );
            if let Some(cites) = &want.cites {
                assert!(
                    got.problem.contains(cites),
                    "{ctx}: message {:?} must contain {cites:?}",
                    got.problem
                );
            }
            assert!(!got.fix.trim().is_empty(), "{ctx}: no fix text");
        }
    }
}

// Errors fail, warnings fail only with `--strict`, and each finding has a fix (§10, §18).
#[test]
fn every_example_gives_the_same_result_through_the_binary() {
    for (name, dir) in examples() {
        let want = expected(&dir);
        let repo = dir.join("repo");
        for (args, result) in [
            (vec!["check"], &want.check),
            (vec!["check", "--strict"], &want.strict),
        ] {
            let run = run(&repo, &args);
            let ctx = format!("{name} {}", args.join(" "));
            assert_eq!(
                run.code,
                if result == "fail" { 1 } else { 0 },
                "{ctx}: exit code\n{}{}",
                run.out,
                run.err
            );
            let lines: Vec<&str> = run.out.lines().collect();
            for f in &want.finding {
                let place = match f.line {
                    Some(line) => format!("{}:{line}: {}: ", f.file, f.level),
                    None => format!("{}: {}: ", f.file, f.level),
                };
                // Two findings can share a place, so the number cited tells them apart.
                let cites = f.cites.as_deref().unwrap_or("");
                let at = lines
                    .iter()
                    .position(|l| l.starts_with(&place) && l.contains(cites))
                    .unwrap_or_else(|| {
                        panic!(
                            "{ctx}: no line starting {place:?} and containing {cites:?} in\n{}",
                            run.out
                        )
                    });
                let fix = lines.get(at + 1).unwrap_or(&"");
                assert!(
                    fix.starts_with("  fix  ") && fix.len() > "  fix  ".len(),
                    "{ctx}: no fix under {place:?}"
                );
            }
            let errors = want.finding.iter().filter(|f| f.level == "error").count();
            let warnings = want.finding.len() - errors;
            let summary = format!(
                "{} {}, {} {}.",
                errors,
                if errors == 1 { "error" } else { "errors" },
                warnings,
                if warnings == 1 { "warning" } else { "warnings" }
            );
            // The last line says which way it went, and then the counts.
            let summary = if result == "pass" {
                format!("✓ The links and records hold up. {summary}")
            } else {
                format!("✗ {summary}")
            };
            assert!(
                lines.contains(&summary.as_str()),
                "{ctx}: no line {summary:?} in\n{}",
                run.out
            );
            if result == "pass" {
                assert!(
                    run.out.contains("The links and records hold up."),
                    "{ctx}: no pass line"
                );
            }
        }
    }
}

/// Every file under `dir` as a relative path, with a link shown as its target.
fn tree(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let kind = entry.file_type().unwrap();
        if kind.is_symlink() {
            out.insert(
                rel,
                format!("link to {}", fs::read_link(&path).unwrap().display()),
            );
        } else if kind.is_dir() {
            tree(&path, base, out);
        } else {
            out.insert(rel, fs::read_to_string(&path).unwrap_or_default());
        }
    }
}

/// True when `b` is `a` with exactly one line added, removed or replaced.
fn one_line_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (gone, new) = (a.len() - prefix - suffix, b.len() - prefix - suffix);
    gone <= 1 && new <= 1 && gone + new >= 1
}

#[test]
fn broken_examples_are_clean_plus_a_small_edit() {
    let mut clean = BTreeMap::new();
    tree(
        &examples_dir().join("clean").join("repo"),
        &examples_dir().join("clean").join("repo"),
        &mut clean,
    );
    for (name, dir) in examples() {
        if name == "clean" || name == "clean-variations" {
            continue;
        }
        let mut mine = BTreeMap::new();
        tree(&dir.join("repo"), &dir.join("repo"), &mut mine);
        let added: Vec<_> = mine.keys().filter(|k| !clean.contains_key(*k)).collect();
        let gone: Vec<_> = clean.keys().filter(|k| !mine.contains_key(*k)).collect();
        let changed: Vec<_> = mine
            .iter()
            .filter(|(k, v)| clean.get(*k).is_some_and(|c| c != *v))
            .collect();
        assert!(gone.is_empty(), "{name}: removes files {gone:?}");
        assert!(added.len() <= 1, "{name}: adds {added:?}");
        assert!(
            changed.len() <= 2,
            "{name}: changes {} files",
            changed.len()
        );
        for (file, text) in changed {
            assert!(
                one_line_apart(&clean[file], text),
                "{name}: {file} differs by more than one line"
            );
        }
        assert!(
            !added.is_empty() || !mine.iter().all(|(k, v)| clean.get(k) == Some(v)),
            "{name}: is the same as clean"
        );
    }
}
