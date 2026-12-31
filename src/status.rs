//! `status`: the layout, the decisions and RFCs, and what `check` finds. It judges nothing (§7).

use crate::config::Listed;
use crate::records;
use crate::repo::{self, Repo, RfcFolder};
use crate::report::{self, count};
use crate::style::{BAD, COMMAND, GOOD, HEADING, PLAIN, WARNING, WIDEST, numbers, paint, visible};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

/// The fields of `status --json`, which `docs/json.md` lists.
#[derive(Serialize)]
struct Facts {
    paths: Paths,
    decisions: usize,
    rfcs: Vec<Rfc>,
    accepted_not_built: Vec<String>,
    check: Check,
}

/// The paths as `precedent.toml` lists them. A key left out is `null`.
#[derive(Serialize)]
struct Paths {
    rules: Option<String>,
    decisions: String,
    rfcs: Option<String>,
    code: Option<Vec<String>>,
    tests: Option<Vec<String>>,
    ignore: Option<Vec<String>>,
}

#[derive(Serialize)]
struct Rfc {
    number: String,
    title: String,
    status: &'static str,
    decisions: Vec<String>,
    built: Option<String>,
}

#[derive(Serialize)]
struct Check {
    errors: usize,
    warnings: usize,
}

fn facts(repo: &Repo) -> Facts {
    let config = &repo.config;
    let one = |l: &Option<Listed>| l.as_ref().map(repo::shown);
    let many = |l: &Option<Vec<Listed>>| l.as_ref().map(|v| v.iter().map(repo::shown).collect());
    let rfcs: Vec<Rfc> = match &repo.rfcs {
        RfcFolder::Read { rfcs, .. } => rfcs
            .iter()
            .map(|r| Rfc {
                number: r.number.clone(),
                title: r.title.clone(),
                status: match r.status {
                    records::Status::Draft => "draft",
                    records::Status::Accepted => "accepted",
                    records::Status::Refused => "refused",
                    records::Status::Unknown => "unknown",
                },
                decisions: r.decisions.clone(),
                built: r.built.clone(),
            })
            .collect(),
        _ => Vec::new(),
    };
    let check = repo.check();
    let numbers: BTreeSet<&str> = repo
        .decisions
        .iter()
        .flatten()
        .map(|d| d.number.as_str())
        .collect();
    Facts {
        paths: Paths {
            rules: one(&config.rules),
            decisions: repo.decisions_path.clone(),
            rfcs: one(&config.rfcs),
            code: many(&config.code),
            tests: many(&config.tests),
            ignore: many(&config.ignore),
        },
        decisions: numbers.len(),
        accepted_not_built: rfcs
            .iter()
            .filter(|r| r.status == "accepted" && r.built.is_none())
            .map(|r| r.number.clone())
            .collect(),
        rfcs,
        check: Check {
            errors: check.errors(),
            warnings: check.warnings(),
        },
    }
}

fn path(listed: &Option<String>) -> String {
    listed
        .as_deref()
        .map_or_else(|| "not listed".to_string(), visible)
}

fn paths(listed: &Option<Vec<String>>) -> String {
    match listed {
        None => "not listed".to_string(),
        Some(v) if v.is_empty() => "nothing".to_string(),
        Some(v) => visible(&v.join(", ")),
    }
}

/// One line per RFC, in columns.
fn table(rfcs: &[Rfc]) -> Vec<String> {
    let rows: Vec<[String; 5]> = rfcs
        .iter()
        .map(|r| {
            let decisions: Vec<String> = r.decisions.iter().map(|n| format!("§{n}")).collect();
            let mut status = r.status.to_string();
            status[..1].make_ascii_uppercase();
            let built = match &r.built {
                Some(built) => format!("built {}", visible(built)),
                None if r.status == "accepted" => "not marked built".to_string(),
                None => String::new(),
            };
            [
                format!("RFC {}", r.number),
                status,
                if decisions.is_empty() {
                    "-".to_string()
                } else {
                    decisions.join(", ")
                },
                visible(&r.title),
                built,
            ]
        })
        .collect();
    let width = |i: usize| {
        let widest = rows.iter().map(|r| r[i].chars().count()).max();
        widest.unwrap_or(0).min(WIDEST)
    };
    let widths = [width(0), width(1), width(2), width(3)];
    rows.iter()
        .map(|[number, status, decisions, title, built]| {
            let [a, b, c, d] = widths;
            let row = format!("{number:a$}  {status:b$}  {decisions:c$}  {title:d$}  {built}");
            numbers(PLAIN, row.trim_end())
        })
        .collect()
}

fn render(repo: &Repo, facts: &Facts) -> String {
    let p = &facts.paths;
    let rfc_folder = match (&repo.rfcs, &p.rfcs) {
        (RfcFolder::Read { .. }, Some(folder)) => {
            format!("{}, {}", visible(folder), count(facts.rfcs.len(), "RFC"))
        }
        (_, Some(folder)) => format!("{}, missing or can't be read", visible(folder)),
        (_, None) => path(&p.rfcs),
    };
    let mut lines = vec![
        paint(HEADING, "Layout"),
        format!("  Rules      {}", path(&p.rules)),
        format!(
            "  Decisions  {}, {}",
            visible(&p.decisions),
            count(facts.decisions, "decision")
        ),
        format!("  RFCs       {rfc_folder}"),
        format!("  Code       {}", paths(&p.code)),
        format!("  Tests      {}", paths(&p.tests)),
        format!("  Ignored    {}", paths(&p.ignore)),
        String::new(),
    ];
    if facts.decisions == 0 {
        lines.push(report::no_entries(&p.decisions));
        lines.push(String::new());
    }
    if !facts.rfcs.is_empty() {
        lines.push(paint(HEADING, "RFCs"));
        lines.extend(table(&facts.rfcs).iter().map(|row| format!("  {row}")));
        lines.push(String::new());
    }
    if !facts.accepted_not_built.is_empty() {
        let numbers: Vec<String> = facts
            .accepted_not_built
            .iter()
            .map(|n| format!("RFC {n}"))
            .collect();
        lines.push(format!(
            "Accepted, not marked built: {}.",
            numbers.join(", ")
        ));
    } else if facts.rfcs.iter().any(|r| r.status == "accepted") {
        lines.push("Every accepted RFC is marked built.".to_string());
    }
    let Check { errors, warnings } = facts.check;
    let style = match (errors, warnings) {
        (0, 0) => GOOD,
        (0, _) => WARNING,
        _ => BAD,
    };
    let found = format!(
        "Check: {}, {}",
        count(errors, "error"),
        count(warnings, "warning")
    );
    let found = paint(style, found);
    let check = paint(COMMAND, "precedent check");
    lines.push(match (errors, warnings) {
        (0, 0) => format!("{found}."),
        (0, 1) => format!("{found}. Run {check} to see it."),
        (0, _) => format!("{found}. Run {check} to see them."),
        _ => format!("{found}, so this may be incomplete. Run {check}."),
    });
    lines.join("\n") + "\n"
}

/// The text of `status`, or of `status --json`.
pub fn status(root: &Path, json: bool) -> Result<String, String> {
    let repo = report::open(root)?;
    let facts = facts(&repo);
    if !json {
        return Ok(render(&repo, &facts));
    }
    let mut out = serde_json::to_string_pretty(&facts).map_err(|e| e.to_string())?;
    out.push('\n');
    Ok(out)
}
