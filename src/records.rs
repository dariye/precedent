//! Decisions, RFC headers and the RFC index, read from markdown by a real parser.

use crate::citations::{self, BLANKED, Cited};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::ops::Range;
use std::sync::LazyLock;

static DECISION_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\d+)\.\s").unwrap());
/// `N.` or `Decision N`, and not a section such as `5.1`.
static ALMOST_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:(\d+)\.(?:\s|$)|(?i:decision)\s+(\d+)(?:$|[^\d.]|\.(?:$|\D)))").unwrap()
});
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}").unwrap());
static STATUS_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(draft|accepted|refused)\b").unwrap());
static FOUR_DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{4})\b").unwrap());
/// The `RFC NNNN:` that an RFC's own title may start with.
static RFC_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*RFC\s+\d+\s*[:\x{2014}]").unwrap());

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

/// The text with code spans and code blocks blanked out, so a citation shown as an example is not read.
/// Length and line breaks stay the same, so line numbers still match.
pub fn blank_code(text: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for (event, range) in parser(text) {
        let code =
            matches!(event, Event::Code(_)) || matches!(event, Event::Start(Tag::CodeBlock(_)));
        if code {
            for b in &mut bytes[range] {
                if *b != b'\n' && *b != b'\r' {
                    *b = BLANKED as u8;
                }
            }
        }
    }
    String::from_utf8(bytes).expect("blanking whole spans keeps the text valid")
}

/// The line of the first marker of an unfinished merge: a line starting `<<<<<<< `, then `=======`,
/// then one starting `>>>>>>> `. A first marker in fenced code is an example. After one outside it,
/// fences don't count, because a side of a conflict may open a code block.
pub fn unfinished_merge(text: &str) -> Option<usize> {
    let lines = Lines::new(text);
    let fenced: Vec<(usize, usize)> = parser(text)
        .filter(|(event, _)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
        })
        .map(|(_, range)| (lines.of(range.start), lines.of(range.end - 1)))
        .collect();
    let mut first = None;
    let mut middle = false;
    // The fences come in order, so one pass over them goes with the pass over the lines.
    let mut fence = 0;
    for (i, line) in text.lines().enumerate() {
        let number = i + 1;
        while fenced.get(fence).is_some_and(|&(_, to)| to < number) {
            fence += 1;
        }
        let in_fence = fenced.get(fence).is_some_and(|&(from, _)| from <= number);
        if first.is_none() && in_fence {
            continue;
        }
        if first.is_none() {
            first = line.starts_with("<<<<<<< ").then_some(number);
        } else if !middle {
            middle = line == "=======";
        } else if line.starts_with(">>>>>>> ") {
            return first;
        }
    }
    None
}

#[derive(Clone, Debug)]
pub struct Decision {
    /// The digits as written, so a leading zero makes a different number.
    pub number: String,
    /// The heading's text between the number and the first colon or em dash.
    pub title: String,
    /// Line of its heading.
    pub line: usize,
    /// Last line of the entry, so a line can be told apart from the entries around it.
    pub end_line: usize,
    /// The entry as written, heading included.
    pub text: String,
    /// The bold text in the heading after the colon or em dash.
    pub choice: Option<String>,
    /// The first date in the entry.
    pub date: Option<String>,
    /// The reason on its `No test:` line, empty when the line gives none.
    pub no_test: Option<String>,
}

/// A numbered heading: its number, title and choice.
type Entry = (String, String, Option<String>);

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
                            let end = plain.find([':', '\u{2014}']);
                            let split = end.map(|i| plain[..i].chars().count() + 1);
                            let chosen = split.and_then(|s| bold_after(&plain, &bold, s));
                            let after_number = c.get(0).map_or(0, |m| m.end());
                            let title = plain
                                .get(after_number..end.unwrap_or(plain.len()))
                                .unwrap_or_default();
                            (c[1].to_string(), title.trim().to_string(), chosen)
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
    let no_test = no_test_lines(text);
    let mut out = Vec::new();
    for (i, (range, entry)) in headings.iter().enumerate() {
        let Some((number, title, choice)) = entry else {
            continue;
        };
        let end = headings
            .get(i + 1)
            .map_or(text.len(), |(next, _)| next.start);
        let body = &text[range.start..end];
        out.push(Decision {
            number: number.clone(),
            title: title.clone(),
            line: lines.of(range.start),
            end_line: lines.of(end.saturating_sub(1).max(range.start)),
            text: body.to_string(),
            choice: choice.clone(),
            date: DATE.find(body).map(|m| m.as_str().to_string()),
            no_test: no_test
                .iter()
                .find(|(at, _)| (range.start..end).contains(at))
                .map(|(_, reason)| reason.clone()),
        });
    }
    out
}

/// The number and line of each heading that is almost an entry, such as `### 5.` or
/// `## Decision 5`. An error about a missing entry names it, and nothing else reads them.
pub fn almost_entries(text: &str) -> Vec<(String, usize)> {
    let lines = Lines::new(text);
    let mut out = Vec::new();
    let mut open: Option<(usize, usize, String)> = None;
    for (event, range) in parser(text) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                open = Some((lines.of(range.start), level as usize, String::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                let Some((line, level, plain)) = open.take() else {
                    continue;
                };
                // At level 2, `N.` is an entry already.
                if level == 2 && DECISION_HEADING.is_match(&plain) {
                    continue;
                }
                if let Some(found) = ALMOST_HEADING.captures(&plain)
                    && let Some(number) = found.get(1).or_else(|| found.get(2))
                {
                    out.push((number.as_str().to_string(), line));
                }
            }
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, _, plain)) = open.as_mut() {
                    plain.push_str(&t);
                }
            }
            _ => {}
        }
    }
    out
}

/// The bold text after the first `skip` characters of a heading, with separate bold parts spaced.
fn bold_after(plain: &str, bold: &[bool], skip: usize) -> Option<String> {
    let marked: Vec<(char, bool)> = plain.chars().zip(bold.iter().copied()).skip(skip).collect();
    let parts: Vec<String> = marked
        .split(|&(_, is_bold)| !is_bold)
        .filter(|part| !part.is_empty())
        .map(|part| part.iter().map(|&(c, _)| c).collect())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// Every line that starts with a bold `No test:`, as its offset and the rest of the line.
/// The parser finds the bold text, so a line shown in a code span or block doesn't count.
fn no_test_lines(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut open: Option<(Range<usize>, String)> = None;
    for (event, range) in parser(text) {
        match event {
            Event::Start(Tag::Strong) => open = Some((range, String::new())),
            Event::End(TagEnd::Strong) => {
                let Some((range, plain)) = open.take() else {
                    continue;
                };
                let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
                if plain.trim().eq_ignore_ascii_case("no test:")
                    && text[line_start..range.start].trim().is_empty()
                {
                    let rest = text[range.end..].lines().next().unwrap_or_default();
                    found.push((range.start, rest.trim().to_string()));
                }
            }
            Event::Text(t) => {
                if let Some((_, plain)) = open.as_mut() {
                    plain.push_str(&t);
                }
            }
            _ => {}
        }
    }
    found
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// The decisions cited in the first list.
    pub decisions: Vec<Named>,
    /// What the `Built:` item says, when it says anything.
    pub built: Option<String>,
}

/// A decision number in an RFC's header or index row, and whether it was written with a dot.
pub type Named = (String, bool);

/// The decision numbers cited in `text`, in order.
fn decisions_cited(text: &str) -> Vec<Named> {
    citations::find(text)
        .into_iter()
        .filter_map(|f| match f.cited {
            Cited::Decision(n) => Some((n, f.dotted)),
            Cited::Rfc(_) => None,
        })
        .collect()
}

/// The first heading of an RFC, without the RFC number it may start with.
pub fn rfc_title(text: &str) -> Option<String> {
    let mut title: Option<String> = None;
    for (event, _) in parser(text) {
        match event {
            Event::Start(Tag::Heading { .. }) => title = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => break,
            Event::Text(t) | Event::Code(t) => {
                if let Some(title) = title.as_mut() {
                    title.push_str(&t);
                }
            }
            _ => {}
        }
    }
    let title = RFC_PREFIX.replace(&title?, "").trim().to_string();
    (!title.is_empty()).then_some(title)
}

/// The header of an RFC: its first list. The status is the first of draft, accepted or refused in the Status item.
pub fn rfc_header(text: &str) -> RfcHeader {
    let lines = Lines::new(text);
    let blanked = blank_code(text);
    let mut depth = 0;
    let mut list: Option<Range<usize>> = None;
    let mut done = false;
    // The item's line, its text, and how much of that text is on its first line.
    let mut item: Option<(usize, String, Option<usize>)> = None;
    let mut status = (Status::Unknown, None);
    let mut built = None;
    for (event, range) in parser(text) {
        if done {
            break;
        }
        // An item's first line ends at a line break, or where a block inside the item starts.
        let ends_line = matches!(
            event,
            Event::SoftBreak
                | Event::HardBreak
                | Event::Start(
                    Tag::List(_)
                        | Tag::Paragraph
                        | Tag::CodeBlock(_)
                        | Tag::BlockQuote(_)
                        | Tag::Heading { .. }
                        | Tag::Table(_)
                )
        );
        if ends_line
            && let Some((_, plain, first_line)) = item.as_mut()
            && !plain.is_empty()
        {
            first_line.get_or_insert(plain.len());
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
                item = Some((lines.of(range.start), String::new(), None));
            }
            Event::End(TagEnd::Item) if depth == 1 => {
                if let Some((line, plain, first_line)) = item.take() {
                    let shown = plain[..first_line.unwrap_or(plain.len())].trim_start();
                    let after_built = shown
                        .get(.."built:".len())
                        .filter(|l| l.eq_ignore_ascii_case("built:"))
                        .map(|_| shown["built:".len()..].trim());
                    if built.is_none() {
                        built = after_built.filter(|v| !v.is_empty()).map(str::to_string);
                    }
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
                if let Some((_, plain, _)) = item.as_mut() {
                    plain.push_str(&t);
                }
            }
            _ => {}
        }
    }
    let decisions = list
        .as_ref()
        .map_or_else(Vec::new, |r| decisions_cited(&blanked[r.clone()]));
    let line = status.1.or(list.map(|r| lines.of(r.start))).unwrap_or(1);
    RfcHeader {
        status: status.0,
        line,
        decisions,
        built,
    }
}

#[derive(Clone, Debug)]
pub struct IndexRow {
    /// The four digits in the first cell, which may be a link.
    pub number: String,
    pub line: usize,
    /// The row as written, with code spans blanked.
    pub text: String,
    /// The Title column, when there is one.
    pub title: Option<String>,
    /// The decisions cited in the Decision column.
    pub decisions: Vec<Named>,
}

/// The rows of the tables in an RFC index.
pub fn index_rows(text: &str) -> Vec<IndexRow> {
    let lines = Lines::new(text);
    let blanked = blank_code(text);
    let mut rows = Vec::new();
    let mut decision_column: Option<usize> = None;
    let mut title_column: Option<usize> = None;
    // The row's range, its cells as text (code spans left out), and its first cell with code spans in.
    let mut in_row: Option<(Range<usize>, Vec<String>, String)> = None;
    // Where each cell of the row is written.
    let mut written: Vec<Range<usize>> = Vec::new();
    for (event, range) in parser(text) {
        match event {
            Event::Start(Tag::TableHead) => {
                in_row = Some((range, Vec::new(), String::new()));
            }
            Event::End(TagEnd::TableHead) => {
                if let Some((_, cells, _)) = in_row.take() {
                    let column = |name: &str| {
                        cells
                            .iter()
                            .position(|c| c.trim().eq_ignore_ascii_case(name))
                    };
                    decision_column = column("decision");
                    title_column = column("title");
                }
            }
            Event::Start(Tag::TableRow) => {
                in_row = Some((range, Vec::new(), String::new()));
                written.clear();
            }
            Event::Start(Tag::TableCell) => {
                written.push(range);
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
                    // Read from the text `check` reads, so the two can't disagree about a cell.
                    let decisions = decision_column
                        .and_then(|i| written.get(i))
                        .map_or_else(Vec::new, |cell| decisions_cited(&blanked[cell.clone()]));
                    let title = title_column
                        .and_then(|i| cells.get(i))
                        .map(|c| c.trim().to_string())
                        .filter(|c| !c.is_empty());
                    rows.push(IndexRow {
                        number: number[1].to_string(),
                        line: lines.of(range.start),
                        text: blanked[range].trim_end().to_string(),
                        title,
                        decisions,
                    });
                }
            }
            _ => {}
        }
    }
    rows
}
