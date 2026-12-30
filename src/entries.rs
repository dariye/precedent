//! `entries`: the decisions in file order, for a person or for another tool (§22).

use crate::records::Decision;
use crate::report::{self, count};
use crate::style::{HEADING, QUIET, paint, visible};
use serde::Serialize;
use std::path::Path;

/// The fields of `entries --json`, which `docs/json.md` lists. Fields are only added (§22).
#[derive(Serialize)]
struct List {
    file: String,
    decisions: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    number: String,
    title: String,
    choice: Option<String>,
    date: Option<String>,
    line: usize,
    end_line: usize,
    text: String,
}

/// The entry's last non-blank line and its text up to there. `Decision` itself keeps the blank
/// lines that follow, because `impact` compares entries as `records` reads them.
fn trimmed(d: &Decision) -> (usize, String) {
    let mut lines: Vec<&str> = d.text.lines().collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let end_line = d.line + lines.len().saturating_sub(1);
    (end_line, lines.join("\n"))
}

fn render(file: &str, decisions: &[Decision]) -> String {
    if decisions.is_empty() {
        return format!("{}\n", report::no_entries(file));
    }
    let mut lines: Vec<String> = decisions
        .iter()
        .map(|d| {
            let number = paint(HEADING, format!("§{}", d.number));
            let title = visible(&d.title);
            match &d.choice {
                Some(choice) => format!("{number}: {title}: {}", visible(choice)),
                None => format!("{number}: {title}"),
            }
        })
        .collect();
    lines.push(String::new());
    lines.push(paint(
        QUIET,
        format!(
            "{} in {}.",
            count(decisions.len(), "decision"),
            visible(file)
        ),
    ));
    lines.join("\n") + "\n"
}

/// The text of `entries`, or of `entries --json`.
pub fn entries(root: &Path, json: bool) -> Result<String, String> {
    let (file, decisions) = report::open_decisions(root)?;
    if !json {
        return Ok(render(&file, &decisions));
    }
    let list = List {
        file,
        decisions: decisions
            .into_iter()
            .map(|d| {
                let (end_line, text) = trimmed(&d);
                Entry {
                    number: d.number,
                    title: d.title,
                    choice: d.choice,
                    date: d.date,
                    line: d.line,
                    end_line,
                    text,
                }
            })
            .collect(),
    };
    let mut out = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}
