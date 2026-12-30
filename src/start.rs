//! What `precedent` with no arguments shows (§27): the commands, grouped by what you are doing.
//! A test fails when a command is missing here.

use crate::style::{COMMAND, HEADING, QUIET, paint};

const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Start",
        &[
            ("precedent init", "Set up this repo"),
            ("precedent skill install", "Give your agent the skill"),
        ],
    ),
    (
        "While you work",
        &[
            (
                "precedent check",
                "Find links to decisions that don't exist",
            ),
            ("precedent impact", "List what to reread before you merge"),
        ],
    ),
    (
        "Look around",
        &[
            ("precedent status", "Show what is in the repo"),
            ("precedent coverage", "List the decisions no test cites"),
            ("precedent entries", "List the decisions"),
        ],
    ),
];

pub fn screen() -> String {
    screen_with_hint(None)
}

pub fn screen_with_hint(hint: Option<&str>) -> String {
    let width = GROUPS
        .iter()
        .flat_map(|(_, commands)| *commands)
        .map(|(command, _)| command.len())
        .max()
        .unwrap_or(0);
    let mut out = format!(
        "{} {}\nKeeps your code and the decisions behind it in step.\n",
        paint(HEADING, "precedent"),
        paint(QUIET, env!("CARGO_PKG_VERSION"))
    );
    if let Some(hint) = hint {
        out.push_str(&format!("\n{hint}\n"));
    }
    for (heading, commands) in GROUPS {
        out.push_str(&format!("\n{}\n", paint(HEADING, heading)));
        for (command, what) in *commands {
            // Padded before it is painted, or the codes would count towards the width.
            let command = paint(COMMAND, format!("{command:width$}"));
            out.push_str(&format!("  {command}  {what}\n"));
        }
    }
    let help = paint(QUIET, "precedent help <command> says more about one.");
    out.push_str(&format!("\n{help}\n"));
    out
}
