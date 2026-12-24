//! Whether a shell hook may pass itself to another program (§23). That program would read the
//! block as part of its own script, and every commit would stop.
//!
//! The few uses of `$0` that are safe are listed, never the programs that aren't. This isn't a
//! shell parser: it follows quotes, comments and substitutions far enough to tell which command
//! each `$0` belongs to, and anything it doesn't follow counts as not safe. A hook that goes
//! without the check and says so is fine; a broken hook isn't.

/// What these print is not the file, so `$0` is safe with them wherever they are.
const GIVE_NO_PATH: [&[u8]; 3] = [b"dirname", b"basename", b"["];

/// What these print holds the path, so inside `$(...)` the command around it has to be safe too.
const GIVE_IT_BACK: [&[u8]; 4] = [b"readlink", b"realpath", b"echo", b"printf"];

/// Words that come before a command rather than being one.
const BEFORE_A_COMMAND: [&[u8]; 9] = [
    b"if", b"then", b"elif", b"else", b"while", b"until", b"do", b"!", b"{",
];

/// The shell, a `$(...)` in it, or a backtick pair.
#[derive(Default)]
struct Level {
    backtick: bool,
    /// Brackets opened and not closed, so that theirs don't end a `$(`.
    brackets: usize,
    /// The command of the simple command being read, once its first word has ended.
    command: Option<Vec<u8>>,
    word: Vec<u8>,
    in_word: bool,
    in_double: bool,
}

impl Level {
    fn add(&mut self, bytes: &[u8]) {
        self.word.extend_from_slice(bytes);
        self.in_word = true;
    }

    fn end_word(&mut self) {
        let word = std::mem::take(&mut self.word);
        if std::mem::take(&mut self.in_word)
            && self.command.is_none()
            && !BEFORE_A_COMMAND.contains(&word.as_slice())
            && !is_assignment(&word)
        {
            self.command = Some(word);
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        self.command = None;
    }
}

fn is_assignment(word: &[u8]) -> bool {
    word.iter().position(|&b| b == b'=').is_some_and(|at| {
        at > 0
            && word[..at]
                .iter()
                .all(|&b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

/// Whether the `$0` being read now is given to a command that can't pass the file on.
fn safe(levels: &[Level]) -> bool {
    for level in levels.iter().rev() {
        let command = level.command.as_deref().unwrap_or_default();
        if GIVE_NO_PATH.contains(&command) {
            return true;
        }
        if !GIVE_IT_BACK.contains(&command) {
            return false;
        }
    }
    true
}

pub fn may_pass_itself_on(content: &[u8]) -> bool {
    let after_first = content
        .iter()
        .position(|&b| b == b'\n')
        .map_or(&[][..], |at| &content[at + 1..]);
    // Without a `$0` there is nothing to pass on, whatever else the hook holds.
    let has = |line: &[u8], what: &[u8]| line.windows(what.len()).any(|w| w == what);
    after_first
        .split(|&b| b == b'\n')
        .filter(|line| !line.trim_ascii_start().starts_with(b"#"))
        .any(|line| has(line, b"$0") || has(line, b"${0"))
        && !only_safe_uses(after_first)
}

/// Whether every `$0` is one of the safe uses, and all of the text could be followed.
fn only_safe_uses(text: &[u8]) -> bool {
    let mut levels = vec![Level::default()];
    let mut at = 0;
    while at < text.len() {
        let byte = text[at];
        let next = text.get(at + 1).copied();
        let in_backticks = levels.iter().any(|l| l.backtick);
        let depth = levels.len();
        let level = &mut levels[depth - 1];
        at += 1;
        match byte {
            b'\\' => match next {
                Some(b'\n') => at += 1,
                // An escaped `$` or backtick is filled in later, by something else.
                Some(b'$' | b'`') | None => return false,
                Some(_) if in_backticks => return false,
                Some(other) => {
                    level.add(&[other]);
                    at += 1;
                }
            },
            b'$' => match next {
                Some(b'(') => {
                    level.in_word = true;
                    levels.push(Level::default());
                    at += 1;
                }
                Some(b'0') => {
                    if !safe(&levels) {
                        return false;
                    }
                    levels[depth - 1].add(b"$0");
                    at += 1;
                }
                Some(b'{') if text.get(at + 1) == Some(&b'0') => {
                    let Some(length) = text[at..].iter().position(|&b| b == b'}') else {
                        return false;
                    };
                    let inside = &text[at + 2..at + length];
                    // `${0%/*}` and `${0##*/}` are the folder and the name, like `dirname`.
                    // Other cuts, such as `${0#./}`, can leave the whole path.
                    let cut = inside == b"%/*" || inside == b"##*/";
                    if !cut && !safe(&levels) {
                        return false;
                    }
                    levels[depth - 1].add(b"${0}");
                    at += length + 1;
                }
                // `$'...'` has escapes of its own.
                Some(b'\'') if !level.in_double => return false,
                Some(b'$' | b'#') => {
                    level.add(b"$$");
                    at += 1;
                }
                _ => level.add(b"$"),
            },
            b'`' => {
                if level.backtick {
                    level.end_word();
                    levels.pop();
                } else {
                    level.in_word = true;
                    levels.push(Level {
                        backtick: true,
                        ..Level::default()
                    });
                }
            }
            b'"' => {
                level.in_double = !level.in_double;
                level.in_word = true;
            }
            _ if level.in_double => level.add(&[byte]),
            b'\'' => {
                let Some(length) = text[at..].iter().position(|&b| b == b'\'') else {
                    return false;
                };
                level.add(&text[at..at + length]);
                at += length + 1;
            }
            b'#' if !level.in_word => {
                let rest = &text[at..];
                at += rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
            }
            // A heredoc's lines are not commands.
            b'<' if next == Some(b'<') => return false,
            b' ' | b'\t' => level.end_word(),
            // `>&2` is one redirection, not the end of a command.
            b'&' if at >= 2 && matches!(text[at - 2], b'<' | b'>') => level.add(b"&"),
            b'\n' | b';' | b'|' | b'&' => level.end_command(),
            b'(' => {
                level.end_command();
                level.brackets += 1;
            }
            b')' => {
                level.end_command();
                if level.brackets > 0 {
                    level.brackets -= 1;
                } else if depth > 1 && !level.backtick {
                    levels.pop();
                }
            }
            _ => level.add(&[byte]),
        }
    }
    levels.len() == 1 && !levels[0].in_double
}
