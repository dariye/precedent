//! The one place that decides colour (§27). Commands put these styles in the text they return,
//! and [`write`] takes them out again wherever colour doesn't belong, so the words and layout are
//! the same everywhere.

use anstream::stream::{AsLockedWrite, RawStream};
use anstream::{AutoStream, ColorChoice};
use anstyle::{AnsiColor, Style};
use std::ffi::OsStr;
use std::fmt::Display;
use std::io::{self, Write};

pub(crate) const PLAIN: Style = Style::new();
pub(crate) const HEADING: Style = Style::new().bold();
pub(crate) const QUIET: Style = Style::new().dimmed();
pub(crate) const GOOD: Style = AnsiColor::Green.on_default();
pub(crate) const BAD: Style = AnsiColor::Red.on_default().bold();
pub(crate) const WARNING: Style = AnsiColor::Yellow.on_default().bold();
/// A command to type.
pub(crate) const COMMAND: Style = AnsiColor::Cyan.on_default();
/// A decision number: a section sign followed by digits.
pub(crate) const NUMBER: Style = AnsiColor::Magenta.on_default().bold();

pub(crate) fn paint(style: Style, text: impl Display) -> String {
    format!("{style}{text}{style:#}")
}

/// Paints each `§` followed by ASCII digits in [`NUMBER`], in text that has already been through
/// [`visible`], and gives everything else `around`.
pub(crate) fn numbers(around: Style, text: &str) -> String {
    let push_around = |out: &mut String, part: &str| {
        if !part.is_empty() {
            if around == PLAIN {
                out.push_str(part);
            } else {
                out.push_str(&paint(around, part));
            }
        }
    };
    let mut out = String::with_capacity(text.len());
    let mut plain_from = 0;
    let mut cursor = 0;
    while let Some(rel) = text[cursor..].find('§') {
        let at = cursor + rel;
        let after = at + '§'.len_utf8();
        let digits = text[after..].bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            cursor = after;
            continue;
        }
        push_around(&mut out, &text[plain_from..at]);
        out.push_str(&paint(NUMBER, &text[at..after + digits]));
        plain_from = after + digits;
        cursor = plain_from;
    }
    push_around(&mut out, &text[plain_from..]);
    out
}

/// Text from the repo, such as a name or a title, as it is shown (§27). Characters that drive a
/// terminal or reorder a line are shown as escapes, line breaks among them, and nothing in it is
/// read by CI as a command. It is for output only: what opens a file or goes to git or into JSON
/// stays as it is.
pub fn visible(text: &str) -> String {
    defused(&escaped(text, false))
}

/// As [`visible`], for a message that has lines of its own, such as one from git: its line breaks
/// and tabs stay.
pub fn visible_lines(text: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| defused(&escaped(line, true)))
        .collect();
    lines.join("\n")
}

fn escaped(text: &str, keep_tabs: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let hidden = c.is_control() && !(keep_tabs && c == '\t');
        if hidden || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// GitHub reads `::` at the start of a line, spaces aside, and `##[` anywhere, as a command.
fn defused(line: &str) -> String {
    let rest = line.trim_start();
    let line = match rest.strip_prefix("::") {
        Some(after) => format!("{}:\\:{after}", &line[..line.len() - rest.len()]),
        None => line.to_string(),
    };
    line.replace("##[", "#\\#[")
}

/// The widest column that can be padded to. A wider cell runs over, as a format width this big
/// would stop the program.
pub(crate) const WIDEST: usize = u16::MAX as usize;

/// Whether to colour (§27): only in a terminal, never with `NO_COLOR` set and not empty, and not
/// in a terminal that says it is dumb. Nothing turns colour on anywhere else, `CLICOLOR_FORCE`
/// included.
fn colours(terminal: bool, no_color: Option<&OsStr>, term: Option<&OsStr>) -> bool {
    terminal && no_color.is_none_or(OsStr::is_empty) && term.is_none_or(|t| t != "dumb")
}

/// Writes text to stdout or stderr, with its colours only when [`colours`] says so.
pub fn write<S: RawStream + AsLockedWrite>(stream: S, text: &str) -> io::Result<()> {
    let choice = if colours(
        stream.is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
    ) {
        ColorChoice::AlwaysAnsi
    } else {
        ColorChoice::Never
    };
    AutoStream::new(stream, choice).write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{HEADING, NUMBER, Style, colours, numbers, paint, visible};
    use std::ffi::OsStr;

    #[test]
    fn only_a_terminal_without_no_color_gets_colour() {
        let xterm = Some(OsStr::new("xterm"));
        assert!(colours(true, None, xterm));
        assert!(colours(true, None, None));
        assert!(colours(true, Some(OsStr::new("")), xterm));
        assert!(!colours(false, None, xterm));
        assert!(!colours(true, Some(OsStr::new("1")), xterm));
        assert!(!colours(true, Some(OsStr::new("0")), xterm));
        assert!(!colours(true, None, Some(OsStr::new("dumb"))));
    }

    #[test]
    fn numbers_paints_only_ascii_digits_after_the_sign_and_restores_the_style() {
        let plain = Style::new();
        let law = "For a law or a standard, write \u{a7} 5, not \u{a7}N or a trailing \u{a7}";
        assert_eq!(numbers(plain, law), law);
        assert_eq!(numbers(HEADING, law), paint(HEADING, law));

        assert_eq!(
            numbers(plain, "Changed: \u{a7}1, \u{a7}10 and \u{a7}\u{a7}12"),
            format!(
                "Changed: {}, {} and \u{a7}{}",
                paint(NUMBER, "\u{a7}1"),
                paint(NUMBER, "\u{a7}10"),
                paint(NUMBER, "\u{a7}12"),
            )
        );
        assert_eq!(
            numbers(HEADING, "\u{a7}1: cites \u{a7}2 and \u{a7}3 in its title"),
            format!(
                "{}{}{}{}{}{}",
                paint(NUMBER, "\u{a7}1"),
                paint(HEADING, ": cites "),
                paint(NUMBER, "\u{a7}2"),
                paint(HEADING, " and "),
                paint(NUMBER, "\u{a7}3"),
                paint(HEADING, " in its title"),
            )
        );

        let trailing = numbers(HEADING, "Loan length, see \u{a7}1");
        assert_eq!(
            trailing,
            format!(
                "{}{}",
                paint(HEADING, "Loan length, see "),
                paint(NUMBER, "\u{a7}1")
            )
        );
        assert!(trailing.ends_with("\u{1b}[0m"), "{trailing:?}");

        let title = visible("Loan \u{1b}[31mlength (\u{a7}2)");
        let got = numbers(HEADING, &format!("\u{a7}1: {title}"));
        assert!(!got.contains("\u{1b}[31m"), "{got:?}");
        assert!(got.contains("\\u{1b}[31m"), "{got:?}");
        assert_eq!(
            got,
            format!(
                "{}{}{}{}",
                paint(NUMBER, "\u{a7}1"),
                paint(HEADING, ": Loan \\u{1b}[31mlength ("),
                paint(NUMBER, "\u{a7}2"),
                paint(HEADING, ")"),
            )
        );
    }
}
