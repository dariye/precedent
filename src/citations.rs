//! Finds citations in a block of text: a decision as the section sign and a number, an RFC as RFC and a number.

use regex::Regex;
use std::sync::LazyLock;

/// Either an RFC number with its optional link target and section (the section belongs to the RFC), or a bare decision.
static CITATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bRFC\s+(\d+)(?:\]\([^)]*\))?(?:\s*§\d+)?|§(\d+)").unwrap());

#[derive(Debug, PartialEq, Eq)]
pub enum Cited {
    /// The digits as written, with their leading zero.
    Rfc(String),
    /// The digits as written.
    Decision(String),
}

#[derive(Debug)]
pub struct Found {
    /// 1-based, counted from the first line of the text.
    pub line: usize,
    pub cited: Cited,
}

/// Every citation in `text`, line by line and left to right. An RFC number with no leading zero is not this repo's RFC and is left out.
pub fn find(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for m in CITATION.captures_iter(line) {
            let cited = if let Some(n) = m.get(1) {
                if !n.as_str().starts_with('0') {
                    continue;
                }
                Cited::Rfc(n.as_str().to_string())
            } else {
                Cited::Decision(m[2].to_string())
            };
            found.push(Found { line: i + 1, cited });
        }
    }
    found
}

/// A decision number with its leading zeros removed, so a citation and a heading can be compared.
pub fn number_key(digits: &str) -> String {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() { "0" } else { trimmed }.to_string()
}
