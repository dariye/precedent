//! What a run of `init` says (§23), in the one layout (§27): what it wrote, what it didn't find,
//! what it left alone and why, and what to do next.

use crate::style::{GOOD, HEADING, QUIET, paint, visible, visible_lines};

struct Wrote {
    name: String,
    what: String,
    /// Lines that belong to it, such as the layout in `precedent.toml`.
    under: Vec<String>,
}

/// What a run says, and how it ends.
#[derive(Default)]
pub struct Said {
    wrote: Vec<Wrote>,
    /// What was looked for and isn't there, and what to do about it.
    pub missing: Vec<(&'static str, String)>,
    /// What was left as it is and why, one item each. An item may have more lines.
    pub left: Vec<String>,
    pub notes: Vec<String>,
    /// What to do now, in order.
    pub next: Vec<String>,
    /// Facts guided setup uses to build its shorter ending.
    pub commits_checked: bool,
    pub guide_hook_next: Vec<String>,
    pub toml_written: bool,
    pub new_workflow: bool,
    pub decisions_path: String,
    pub bd_failed: bool,
    pub bd_unfinished: bool,
    pub unchanged: bool,
    pub err: String,
    pub code: u8,
}

/// An item's lines, the first after `mark` and the rest in line with it.
fn item(out: &mut String, mark: &str, text: &str) {
    let indent = " ".repeat(mark.chars().count());
    for (i, line) in text.lines().enumerate() {
        let start = if i == 0 { mark } else { &indent };
        out.push_str(&format!("{start}{line}\n"));
    }
}

impl Said {
    pub fn wrote(&mut self, name: &str, what: &str) {
        self.wrote.push(Wrote {
            name: name.to_string(),
            what: what.to_string(),
            under: Vec::new(),
        });
    }

    /// Adds a line under what was written last.
    pub fn under(&mut self, line: String) {
        if let Some(last) = self.wrote.last_mut() {
            last.under.push(line);
        }
    }

    pub fn fail(&mut self, code: u8, why: impl AsRef<str>) {
        self.err.push_str(&visible_lines(why.as_ref()));
        self.err.push('\n');
        // Not being able to write matters more than a failing `bd`.
        self.code = self.code.max(code);
    }

    pub fn render(&self) -> String {
        // One width for what was written and what is missing, so their notes line up. A long
        // name, such as a worktree's hook, runs over rather than padding every other row.
        let width = self
            .wrote
            .iter()
            .map(|w| w.name.chars().count())
            .chain(self.missing.iter().map(|(name, _)| name.chars().count()))
            .filter(|n| *n <= 30)
            .max()
            .unwrap_or(0);
        let mut sections = Vec::new();
        let mut section = |heading: &str, body: String| {
            if !body.is_empty() {
                sections.push(format!("{}\n{body}", paint(HEADING, heading)));
            }
        };

        let mut body = String::new();
        for w in &self.wrote {
            body.push_str(&format!(
                "  {} {:width$}  {}\n",
                paint(GOOD, "✓"),
                visible(&w.name),
                paint(QUIET, &w.what)
            ));
            for line in &w.under {
                body.push_str(&format!("      {}\n", visible_lines(line)));
            }
        }
        section("Wrote", body);

        let mut body = String::new();
        for (name, hint) in &self.missing {
            body.push_str(&format!("  - {name:width$}  {}\n", paint(QUIET, hint)));
        }
        section("Not found", body);

        for (heading, items) in [("Left alone", &self.left), ("Note", &self.notes)] {
            let mut body = String::new();
            // Messages from git are among these, and names from the repo. Neither list holds
            // colour of precedent's own, which this would show.
            for text in items {
                item(&mut body, "  - ", &visible_lines(text));
            }
            section(heading, body);
        }

        let mut body = String::new();
        for (i, step) in self.next.iter().enumerate() {
            item(&mut body, &format!("  {}. ", i + 1), step);
        }
        section("Next", body);

        if self.unchanged {
            sections.push("Nothing changed.\n".to_string());
        }
        sections.join("\n")
    }
}
