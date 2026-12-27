//! Finds citations in a block of text: a decision as the section sign and a number, an RFC as RFC and a number.
//! A citation can be a list, such as two signs and `1, 2 and 9`, and every number in it is read (§9).

use regex::Regex;
use std::sync::{Arc, LazyLock};

/// Where reading starts: an RFC number, or a section sign. A link target after an RFC number is
/// passed over in code, so that a line with none that closes isn't searched again from each number.
static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bRFC\s+(\d+)|§").unwrap());

/// What may end a list of bare numbers after one sign. A comma or a colon doesn't.
const CLOSERS: [char; 22] = [
    '.', ';', '!', '?', ')', ']', '}', '|', '*', '_', '~', '"', '\'', '`', '“', '”', '‘', '’', '«',
    '»', '…', '\u{2014}',
];

/// The closers that can also open the next word.
const OPENERS: [char; 15] = [
    '!', '*', '_', '~', '"', '\'', '`', '“', '”', '‘', '’', '«', '»', '…', '\u{2014}',
];

/// A space, or the no-break space that some editors type.
const SPACES: [char; 2] = [' ', '\u{a0}'];

/// What code in a record is blanked to. It isn't a space, so a list still sees something there.
pub const BLANKED: char = '\u{1}';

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
    /// The range as written, for a number that was only inside one. Its numbers share it.
    pub range: Option<Arc<str>>,
    /// Followed by a dot and a digit, as a section of a standard is, or inside a range with such an end.
    pub dotted: bool,
}

/// One number of a list, where it was written.
#[derive(Clone, Copy)]
struct Number<'a> {
    /// Byte offsets in the line, from its sign if it has one to its last digit.
    start: usize,
    end: usize,
    digits: &'a str,
    /// It has a sign of its own.
    signed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Join {
    /// A comma, `and`, `or` or `&`.
    And,
    Plus,
    Dash,
}

struct Listing {
    digits: String,
    /// The range as written, when the number was only inside one.
    range: Option<Arc<str>>,
    dotted: bool,
}

struct List {
    numbers: Vec<Listing>,
    /// Byte offset in the line where the list stops.
    end: usize,
}

/// Every citation in `text`, line by line and left to right. An RFC number with no leading zero is not this repo's RFC and is left out.
pub fn find(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut push = |cited, range, dotted| {
            found.push(Found {
                line: i + 1,
                cited,
                range,
                dotted,
            })
        };
        let mut at = 0;
        // Whether a `)` may still be ahead. Once one isn't, none is from any later place either.
        let mut may_close = true;
        while let Some(m) = START.captures_at(line, at) {
            let start = m.get(0).map_or(0, |all| all.start());
            at = m.get(0).map_or(line.len(), |all| all.end());
            if let Some(rfc) = m.get(1) {
                if rfc.as_str().starts_with('0') {
                    push(Cited::Rfc(rfc.as_str().to_string()), None, false);
                }
                if may_close && let Some(target) = line[at..].strip_prefix("](") {
                    match target.find(')') {
                        Some(end) => at += "](".len() + end + 1,
                        None => may_close = false,
                    }
                }
                // A list right after an RFC number is the RFC's own sections, so it is passed over.
                let rest =
                    line[at..].trim_start_matches(|c: char| c.is_whitespace() || c == BLANKED);
                if let Some(list) = list(line, line.len() - rest.len()) {
                    at = list.end;
                }
            } else if let Some(list) = list(line, start) {
                at = list.end;
                for n in list.numbers {
                    push(Cited::Decision(n.digits), n.range, n.dotted);
                }
            }
        }
    }
    found
}

/// The list starting at the sign at `at`, or `None` when no number follows it.
fn list(line: &str, at: usize) -> Option<List> {
    let double = line[at..].starts_with("§§");
    let first = signed(line, at)?;
    let listing = |number: Number, range: Option<Arc<str>>, dotted: bool| Listing {
        digits: number.digits.to_string(),
        range,
        dotted,
    };
    // Only a signed number has its `.2` passed over, so only it can be dotted.
    let has_dot = |number: Number| after(line, number) > number.end;
    let mut numbers = vec![listing(first, None, has_dot(first))];
    // How many of the numbers are sure. Bare ones after one sign wait for the end of the list.
    let mut sure = 1;
    let mut end = after(line, first);
    let mut last = first;
    let mut pos = end;
    while let Some((join, next)) = step(line, pos, double) {
        let last_dotted = pos > last.end;
        // A bare number has to stand alone. A `+` only joins signed ones, and after `4.2` a dash
        // and a bare number is more likely a section than a decision.
        if !next.signed
            && (join == Join::Plus
                || (join == Join::Dash && last_dotted)
                || !stands_alone(line, next))
        {
            break;
        }
        // A range that starts from a sure number is sure too.
        let sure_range = join == Join::Dash && sure == numbers.len();
        if join == Join::Dash {
            let written: Arc<str> = line[last.start..next.end].into();
            let dotted = last_dotted || has_dot(next);
            for n in between(last.digits, next.digits) {
                numbers.push(Listing {
                    digits: n.to_string(),
                    range: Some(Arc::clone(&written)),
                    dotted,
                });
            }
        }
        numbers.push(listing(next, None, has_dot(next)));
        pos = after(line, next);
        last = next;
        if next.signed || double || sure_range {
            sure = numbers.len();
            end = pos;
        }
    }
    if sure < numbers.len() && closes(&line[pos..]) {
        sure = numbers.len();
        end = pos;
    }
    numbers.truncate(sure);
    Some(List { numbers, end })
}

/// The number at a sign: one sign, or two with at most one space. One sign and a space is a law's section, not a citation.
fn signed(line: &str, at: usize) -> Option<Number<'_>> {
    let rest = line[at..].strip_prefix('§')?;
    let rest = match rest.strip_prefix('§') {
        Some(two) => two.strip_prefix(SPACES).unwrap_or(two),
        None => rest,
    };
    let mut number = bare(line, line.len() - rest.len())?;
    number.start = at;
    number.signed = true;
    Some(number)
}

fn bare(line: &str, at: usize) -> Option<Number<'_>> {
    let rest = &line[at..];
    let length = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (length > 0).then(|| Number {
        start: at,
        end: at + length,
        digits: &rest[..length],
        signed: false,
    })
}

/// Where the list goes on after a number. The `.2` of a section number after a sign is passed over.
fn after(line: &str, number: Number) -> usize {
    let mut at = number.end;
    while number.signed
        && let Some(part) = line[at..]
            .strip_prefix('.')
            .and_then(|_| bare(line, at + 1))
    {
        at = part.end;
    }
    at
}

/// A separator and the number after it, with at most one space on each side.
fn step(line: &str, at: usize, double: bool) -> Option<(Join, Number<'_>)> {
    fn space(text: &str) -> &str {
        text.strip_prefix(SPACES).unwrap_or(text)
    }
    /// `and` or `or`, when it is a word of its own.
    fn word(text: &str) -> Option<&str> {
        let rest = text
            .strip_prefix("and")
            .or_else(|| text.strip_prefix("or"))?;
        (rest.starts_with(SPACES) || rest.starts_with('§')).then_some(rest)
    }
    let before = &line[at..];
    let text = space(before);
    let (join, rest) = if let Some(rest) = text.strip_prefix(['-', '–']) {
        // A dash with spaces around it is often just a dash, so only two signs allow them.
        if !double && (text != before || rest.starts_with(SPACES)) {
            return None;
        }
        (Join::Dash, space(rest))
    } else if let Some(rest) = text.strip_prefix(',') {
        (Join::And, word(space(rest)).map_or(space(rest), space))
    } else if let Some(rest) = word(text).or_else(|| text.strip_prefix('&')) {
        (Join::And, space(rest))
    } else {
        (Join::Plus, space(text.strip_prefix('+')?))
    };
    let next = line.len() - rest.len();
    Some((join, signed(line, next).or_else(|| bare(line, next))?))
}

/// False for a bare number that is part of something else: a year, a date, a time, a decimal,
/// a fraction, a percentage or a word such as `5th`.
fn stands_alone(line: &str, number: Number) -> bool {
    let mut rest = line[number.end..].chars();
    let (first, second) = (rest.next(), rest.next());
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let part = match first {
        Some('%' | '/') => true,
        // `_` also ends italics, so it is part of a word only when the word goes on.
        Some('_') => second.is_some_and(char::is_alphanumeric),
        // A comma is left out, because `1,2,9` is far more often a list than a decimal.
        Some('.' | ':') => digit(second),
        // One dash and a number is a range. Two make a date.
        Some('-' | '–') => bare(line, number.end + first.map_or(0, char::len_utf8))
            .and_then(|month| line[month.end..].strip_prefix(['-', '–']))
            .is_some_and(|day| day.starts_with(|c: char| c.is_ascii_digit())),
        Some(c) => c.is_alphabetic(),
        None => false,
    };
    number.digits.len() < 4 && !part
}

/// The numbers inside a range, without its ends. None unless both are short, have no leading zero and go up.
fn between(from: &str, to: &str) -> std::ops::Range<u16> {
    let value = |digits: &str| {
        let plain = digits.len() <= 3 && !digits.starts_with('0');
        plain.then(|| digits.parse::<u16>().ok()).flatten()
    };
    match (value(from), value(to)) {
        (Some(from), Some(to)) => from + 1..to,
        _ => 0..0,
    }
}

/// The line ends here, or closing punctuation follows with at most one space before it.
fn closes(rest: &str) -> bool {
    // A table's edge closes a list however wide the cell is padded.
    // Trimmed from the start, so that a wide space at the end isn't walked again for each list.
    if rest.trim_start().is_empty() || rest.trim_start().starts_with('|') {
        return true;
    }
    let next = rest.strip_prefix(SPACES).unwrap_or(rest);
    // After a space, a mark with a word behind it opens that word, as in `5 *minutes*`. With a
    // number right behind it, it belongs to that number, as in `5~10`.
    let behind = next.trim_start_matches(OPENERS);
    let spaced = next.len() < rest.len();
    let opens = next.starts_with(OPENERS)
        && (behind.starts_with(|c: char| c.is_ascii_digit())
            || (spaced && behind.starts_with(char::is_alphanumeric)));
    next.starts_with("-->") || next.starts_with("</") || (next.starts_with(CLOSERS) && !opens)
}
