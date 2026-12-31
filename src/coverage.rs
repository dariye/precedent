//! `coverage`: the decisions no test cites, split into deliberate and gaps (§12).

use crate::citations::Cited;
use crate::repo::Kind;
use crate::report::{self, Numbered};
use crate::style::{HEADING, PLAIN, WIDEST, numbers, paint, visible};
use std::collections::BTreeSet;
use std::path::Path;

/// The reason on the decision's `No test:` line: `None` without a line, empty when it gives none.
fn reason<'a>(decision: &Numbered<'a>) -> Option<&'a str> {
    let reasons = || decision.entries.iter().filter_map(|d| d.no_test.as_deref());
    reasons()
        .find(|r| !r.is_empty())
        .or_else(|| reasons().next())
}

/// A heading and one line per decision under it, or nothing without a decision. A blank line
/// sets it apart from what is above.
fn section(out: &mut Vec<String>, width: usize, heading: &str, lines: Vec<(&str, String)>) {
    if lines.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push(String::new());
    }
    out.push(paint(HEADING, heading));
    for (number, text) in lines {
        let row = format!("  §{number:width$}  {}", visible(&text));
        out.push(numbers(PLAIN, &row));
    }
}

/// The text of `coverage`.
pub fn coverage(root: &Path) -> Result<String, String> {
    let repo = report::open(root)?;
    let decisions = report::numbered(repo.decisions.as_deref().unwrap_or_default());
    let tested: BTreeSet<&str> = repo
        .citations
        .iter()
        .filter(|c| c.kind == Kind::Test)
        .filter_map(|c| match &c.cited {
            Cited::Decision(n) => Some(n.as_str()),
            Cited::Rfc(_) => None,
        })
        .collect();

    let (mut gaps, mut deliberate, mut outdated) = (Vec::new(), Vec::new(), Vec::new());
    let mut cited = 0;
    for d in &decisions {
        if tested.contains(d.number) {
            cited += 1;
            if reason(d).is_some() {
                outdated.push((d.number, d.title.to_string()));
            }
            continue;
        }
        match reason(d) {
            Some("") => gaps.push((
                d.number,
                format!("{}: its No test line gives no reason", d.title),
            )),
            Some(why) => deliberate.push((d.number, format!("{}: {why}", d.title))),
            None => gaps.push((d.number, d.title.to_string())),
        }
    }

    let total = decisions.len();
    let mut out = Vec::new();
    if total == 0 {
        out.push(report::no_entries(&repo.decisions_path));
    } else {
        if repo.config.tests.as_ref().is_none_or(|t| t.is_empty()) {
            out.push("precedent.toml lists no tests, so no decision counts as tested.".to_string());
        }
        let all_tested = cited == total;
        if gaps.is_empty() && !all_tested {
            out.push(
                "No gaps: every decision is cited by a test or says why it has none.".to_string(),
            );
        }
        // One width for every list, so the titles line up down the page.
        let width = [&gaps, &deliberate, &outdated]
            .into_iter()
            .flatten()
            .map(|(number, _)| number.len())
            .max()
            .unwrap_or(0)
            .min(WIDEST);
        section(&mut out, width, "Gaps: no test cites these.", gaps);
        section(&mut out, width, "No test, on purpose:", deliberate);
        section(
            &mut out,
            width,
            "Out of date: a test cites these, so remove their No test line.",
            outdated,
        );
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(match (all_tested, total) {
            (true, 1) => "The only decision is cited by a test.".to_string(),
            (true, _) => format!("All {total} decisions are cited by a test."),
            (false, 1) => "0 of 1 decision is cited by a test.".to_string(),
            (false, _) => format!(
                "{cited} of {total} decisions {} cited by a test.",
                if cited == 1 { "is" } else { "are" }
            ),
        });
    }
    out.extend(report::incomplete(&repo.check()));
    Ok(out.join("\n") + "\n")
}
