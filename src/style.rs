//! The one place that decides colour (§27). Commands put these styles in the text they return,
//! and [`write`] takes them out again wherever colour doesn't belong, so the words and layout are
//! the same everywhere.

use anstream::stream::{AsLockedWrite, RawStream};
use anstream::{AutoStream, ColorChoice};
use anstyle::{AnsiColor, Style};
use std::ffi::OsStr;
use std::fmt::Display;
use std::io::{self, Write};

pub(crate) const HEADING: Style = Style::new().bold();
pub(crate) const QUIET: Style = Style::new().dimmed();
pub(crate) const GOOD: Style = AnsiColor::Green.on_default();
pub(crate) const BAD: Style = AnsiColor::Red.on_default().bold();
pub(crate) const WARNING: Style = AnsiColor::Yellow.on_default().bold();
/// A command to type.
pub(crate) const COMMAND: Style = AnsiColor::Cyan.on_default();

pub(crate) fn paint(style: Style, text: impl Display) -> String {
    format!("{style}{text}{style:#}")
}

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
    use super::colours;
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
}
