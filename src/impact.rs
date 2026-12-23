//! `impact`: every place citing a decision, so someone can check that it still holds (§11).

use crate::citations::Cited;
use crate::repo::{Kind, Repo};
use crate::report::{self, Numbered};
use std::collections::BTreeSet;
use std::path::Path;

/// The groups places are listed under, in this order.
const GROUPS: [&str; 3] = ["code", "tests", "records"];

/// A line that cites a decision: its group, file and line. One line is one place.
type Place<'a> = (&'static str, &'a str, usize);

/// Every place citing the decision. An entry naming its own number isn't one.
fn places<'a>(repo: &'a Repo, number: &str, entries: &[Numbered]) -> BTreeSet<Place<'a>> {
    let own: Vec<(usize, usize)> = entries
        .iter()
        .filter(|n| n.number == number)
        .flat_map(|n| n.entries.iter().map(|d| (d.line, d.end_line)))
        .collect();
    repo.citations
        .iter()
        .filter(|c| matches!(&c.cited, Cited::Decision(n) if n == number))
        .filter(|c| {
            c.kind != Kind::Decisions
                || !own
                    .iter()
                    .any(|&(first, last)| (first..=last).contains(&c.line))
        })
        .map(|c| {
            let group = match c.kind {
                Kind::Code => GROUPS[0],
                Kind::Test => GROUPS[1],
                Kind::Rules | Kind::Decisions | Kind::Rfc => GROUPS[2],
            };
            (group, c.file.as_str(), c.line)
        })
        .collect()
}

/// The places under their group names, each as file and line.
fn listed(places: &BTreeSet<Place>) -> Vec<String> {
    let mut out = Vec::new();
    for group in GROUPS {
        let mut under = places.iter().filter(|p| p.0 == group).peekable();
        if under.peek().is_some() {
            out.push(format!("  {group}"));
        }
        out.extend(under.map(|(_, file, line)| format!("    {file}:{line}")));
    }
    out
}

/// The number in `7` or `§7`.
fn number(asked: &str) -> Result<&str, String> {
    let number = asked.strip_prefix('§').unwrap_or(asked);
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "\"{asked}\" isn't a decision number. Write it as in precedent impact 7."
        ));
    }
    Ok(number)
}

/// The places citing one decision, changed or not. It needs no git.
fn one(repo: &Repo, entries: &[Numbered], asked: &str) -> Result<Vec<String>, String> {
    let number = number(asked)?;
    let path = &repo.decisions_path;
    let Some(decision) = entries.iter().find(|n| n.number == number) else {
        return Err(if entries.is_empty() {
            format!("{path} has no entry {number}. {}", report::no_entries(path))
        } else {
            format!("{path} has no entry {number}. Use a number from one of its headings.")
        });
    };
    let places = places(repo, number, entries);
    let mut out = vec![format!("§{number}: {}", decision.title)];
    if places.is_empty() {
        out.push("  Nothing cites it yet.".to_string());
    }
    out.extend(listed(&places));
    Ok(out)
}

/// The text of `impact` for one decision.
pub fn impact(root: &Path, asked: &str) -> Result<String, String> {
    let repo = report::open(root)?;
    let entries = report::numbered(repo.decisions.as_deref().unwrap_or_default());
    let mut out = one(&repo, &entries, asked)?;
    out.extend(report::incomplete(&repo.check()));
    Ok(out.join("\n") + "\n")
}
