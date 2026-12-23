//! Decisions, RFC headers and the RFC index, read from markdown by a real parser.

use crate::citations::{self, Cited};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::ops::Range;
use std::sync::LazyLock;

static DECISION_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\d+)\.\s").unwrap());
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}").unwrap());
static STATUS_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(draft|accepted|refused)\b").unwrap());
static FOUR_DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{4})\b").unwrap());

fn parser(text: &str) -> impl Iterator<Item = (Event<'_>, Range<usize>)> {
    Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter()
}

/// 1-based line of a byte offset.
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn new(text: &str) -> Lines {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Lines(starts)
    }
    pub fn of(&self, offset: usize) -> usize {
        self.0.partition_point(|&start| start <= offset)
    }
}

/// The text with code spans and code blocks replaced by spaces, so a citation shown as an example is not read.
/// Length and line breaks stay the same, so line numbers still match.
pub fn blank_code(text: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for (event, range) in parser(text) {
        let code =
            matches!(event, Event::Code(_)) || matches!(event, Event::Start(Tag::CodeBlock(_)));
        if code {
            for b in &mut bytes[range] {
                if *b != b'\n' && *b != b'\r' {
                    *b = b' ';
                }
            }
        }
    }
    String::from_utf8(bytes).expect("blanking whole spans keeps the text valid")
}

#[derive(Debug)]
pub struct Decision {
    /// The digits as written, so a leading zero makes a different number.
    pub number: String,
    /// Line of its heading.
    pub line: usize,
    pub has_choice: bool,
    pub has_date: bool,
}

/// A numbered heading: its number and whether it has a bold choice.
type Entry = (String, bool);

/// The `## N. Title: **choice**` entries of a decisions file, in order.
pub fn decisions(text: &str) -> Vec<Decision> {
    let lines = Lines::new(text);
    // Each heading of level 1 or 2 ends the entry before it.
    let mut headings: Vec<(Range<usize>, Option<Entry>)> = Vec::new();
    let mut open: Option<(Range<usize>, String, Vec<bool>, usize)> = None;
    let mut strong = 0;
    for (event, range) in parser(text) {
        match event {
            Event::Start(Tag::Heading { level, .. }) if (level as usize) <= 2 => {
                open = Some((range, String::new(), Vec::new(), level as usize));
                strong = 0;
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((range, plain, bold, level)) = open.take() {
                    let entry = (level == 2)
                        .then(|| DECISION_HEADING.captures(&plain))
                        .flatten()
                        .map(|c| {
                            // The choice is bold text after the first colon or em dash.
                            let split = plain
                                .find([':', '\u{2014}'])
                                .map(|i| plain[..i].chars().count() + 1);
                            let chosen = split.is_some_and(|s| bold.iter().skip(s).any(|&b| b));
                            (c[1].to_string(), chosen)
                        });
                    headings.push((range, entry));
                }
            }
            Event::Start(Tag::Strong) => strong += 1,
            Event::End(TagEnd::Strong) => strong -= 1,
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, plain, bold, _)) = open.as_mut() {
                    plain.push_str(&t);
                    bold.extend(t.chars().map(|_| strong > 0));
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (i, (range, entry)) in headings.iter().enumerate() {
        let Some((number, has_choice)) = entry else {
            continue;
        };
        let end = headings
            .get(i + 1)
            .map_or(text.len(), |(next, _)| next.start);
        out.push(Decision {
            number: number.clone(),
            line: lines.of(range.start),
            has_choice: *has_choice,
            has_date: DATE.is_match(&text[range.start..end]),
        });
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Draft,
    Accepted,
    Refused,
    Unknown,
}

#[derive(Debug)]
pub struct RfcHeader {
    pub status: Status,
    /// Line of the Status item, or of the first list, or 1.
    pub line: usize,
    /// True when the first list holds a decision citation.
    pub names_decision: bool,
}

/// The header of an RFC: its first list. The status is the first of draft, accepted or refused in the Status item.
pub fn rfc_header(text: &str) -> RfcHeader {
    let lines = Lines::new(text);
    let blanked = blank_code(text);
    let mut depth = 0;
    let mut list: Option<Range<usize>> = None;
    let mut done = false;
    let mut item: Option<(usize, String)> = None;
    let mut status = (Status::Unknown, None);
    for (event, range) in parser(text) {
        if done {
            break;
        }
        match event {
            Event::Start(Tag::List(_)) => {
                depth += 1;
                if list.is_none() {
                    list = Some(range);
                }
            }
            Event::End(TagEnd::List(_)) => {
                depth -= 1;
                done = depth == 0 && list.is_some();
            }
            Event::Start(Tag::Item) if depth == 1 => {
                item = Some((lines.of(range.start), String::new()));
            }
            Event::End(TagEnd::Item) if depth == 1 => {
                if let Some((line, plain)) = item.take() {
                    let plain = plain.trim_start();
                    let after_label = plain
                        .get(.."status".len())
                        .filter(|l| l.eq_ignore_ascii_case("status"))
                        .map(|_| &plain["status".len()..]);
                    if let (None, Some(rest)) = (status.1, after_label) {
                        let word = STATUS_WORD.find(rest).map(|m| m.as_str().to_lowercase());
                        let found = match word.as_deref() {
                            Some("draft") => Status::Draft,
                            Some("accepted") => Status::Accepted,
                            Some("refused") => Status::Refused,
                            _ => Status::Unknown,
                        };
                        status = (found, Some(line));
                    }
                }
            }
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, plain)) = item.as_mut() {
                    plain.push_str(&t);
                }
            }
            _ => {}
        }
    }
    let names_decision = list.as_ref().is_some_and(|r| {
        citations::find(&blanked[r.clone()])
            .iter()
            .any(|c| matches!(c.cited, Cited::Decision(_)))
    });
    let line = status.1.or(list.map(|r| lines.of(r.start))).unwrap_or(1);
    RfcHeader {
        status: status.0,
        line,
        names_decision,
    }
}

#[derive(Debug)]
pub struct IndexRow {
    /// The four digits in the first cell, which may be a link.
    pub number: String,
    pub line: usize,
    /// The row as written, with code spans blanked.
    pub text: String,
    /// True when the Decision column holds a decision citation.
    pub names_decision: bool,
}

/// The rows of the tables in an RFC index.
pub fn index_rows(text: &str) -> Vec<IndexRow> {
    let lines = Lines::new(text);
    let blanked = blank_code(text);
    let mut rows = Vec::new();
    let mut decision_column: Option<usize> = None;
    // The row's range, its cells as text (code spans left out), and its first cell with code spans in.
    let mut in_row: Option<(Range<usize>, Vec<String>, String)> = None;
    for (event, range) in parser(text) {
        match event {
            Event::Start(Tag::TableHead) => {
                in_row = Some((range, Vec::new(), String::new()));
            }
            Event::End(TagEnd::TableHead) => {
                if let Some((_, cells, _)) = in_row.take() {
                    decision_column = cells
                        .iter()
                        .position(|c| c.trim().eq_ignore_ascii_case("decision"));
                }
            }
            Event::Start(Tag::TableRow) => in_row = Some((range, Vec::new(), String::new())),
            Event::Start(Tag::TableCell) => {
                if let Some((_, cells, _)) = in_row.as_mut() {
                    cells.push(String::new());
                }
            }
            Event::Text(t) => {
                if let Some((_, cells, first)) = in_row.as_mut() {
                    if cells.len() == 1 {
                        first.push_str(&t);
                    }
                    if let Some(cell) = cells.last_mut() {
                        cell.push_str(&t);
                    }
                }
            }
            // A number in backticks is still the row's number, but a code span never names a decision.
            Event::Code(t) => {
                if let Some((_, cells, first)) = in_row.as_mut()
                    && cells.len() == 1
                {
                    first.push_str(&t);
                }
            }
            Event::End(TagEnd::TableRow) => {
                if let Some((range, cells, first)) = in_row.take() {
                    let Some(number) = FOUR_DIGITS.captures(&first) else {
                        continue;
                    };
                    let names_decision =
                        decision_column.and_then(|i| cells.get(i)).is_some_and(|c| {
                            citations::find(c)
                                .iter()
                                .any(|f| matches!(f.cited, Cited::Decision(_)))
                        });
                    rows.push(IndexRow {
                        number: number[1].to_string(),
                        line: lines.of(range.start),
                        text: blanked[range].trim_end().to_string(),
                        names_decision,
                    });
                }
            }
            _ => {}
        }
    }
    rows
}
