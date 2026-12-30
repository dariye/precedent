//! Guided setup for plain `precedent` (§7, §14, §23, §24, §27).
//!
//! At the top of a git repo that has no `precedent.toml`, plain `precedent` shows what setup would
//! write, taken from `init`'s own plan and `skill`'s look. In a terminal it asks before writing a
//! byte; without a terminal it prints the same rows and the commands for each choice, writes
//! nothing, and exits with 2.

use crate::init::{
    self, Tracker,
    beads::{self, Beads, Look as BeadsLook, Unavailable},
    ci,
    git::Git,
    said::Said,
};
use crate::skill::{self, Look as SkillLook};
use crate::start;
use crate::style::{self, COMMAND, GOOD, HEADING, QUIET, WARNING, paint, visible, visible_lines};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitCode, ExitStatus, Stdio};

/// A terminal means both stdin and stdout are terminals, `TERM` isn't `dumb`, and `CI` isn't set
/// (§23, §27).
pub fn is_terminal(
    stdin_tty: bool,
    stdout_tty: bool,
    term: Option<&OsStr>,
    ci: Option<&OsStr>,
) -> bool {
    stdin_tty && stdout_tty && term != Some(OsStr::new("dumb")) && ci.is_none()
}

/// Builds the `brew install beads` command (§7), shared by the binary and the tests.
pub fn brew_command(brew: &Path) -> Command {
    let mut cmd = Command::new(brew);
    cmd.args(["install", "beads"]);
    cmd
}

trait Sink {
    fn out(&mut self, text: &str) -> io::Result<()>;
    fn err(&mut self, text: &str) -> io::Result<()>;
    fn drop_waiting_input(&mut self) {}
    fn pause_before_brew(&mut self) {}
}

struct RealSink;

impl Sink for RealSink {
    fn out(&mut self, text: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        style::write(&mut out, text)?;
        out.flush()
    }

    fn err(&mut self, text: &str) -> io::Result<()> {
        let mut err = io::stderr().lock();
        style::write(&mut err, text)?;
        err.flush()
    }

    fn drop_waiting_input(&mut self) {
        // Drop any typed-ahead lines waiting in the terminal queue before printing a question (§7).
        // SAFETY: `tcflush` on file descriptor 0 only discards unread terminal input if fd 0 is a
        // tty, and returns `-1` harmlessly otherwise.
        unsafe {
            let _ = libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH);
        }
    }

    fn pause_before_brew(&mut self) {
        // A quick double-press of Enter lands 5-250 ms apart; wait before flushing and printing the
        // brew question so the second Enter cannot start a download (§7, §14).
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

struct PlainSink<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl Sink for PlainSink<'_> {
    fn out(&mut self, text: &str) -> io::Result<()> {
        let stripped = anstream::adapter::strip_str(text).to_string();
        self.out.write_all(stripped.as_bytes())?;
        self.out.flush()
    }

    fn err(&mut self, text: &str) -> io::Result<()> {
        let stripped = anstream::adapter::strip_str(text).to_string();
        self.err.write_all(stripped.as_bytes())?;
        self.err.flush()
    }
}

struct Env<'a> {
    terminal: bool,
    home: Option<&'a OsStr>,
    path: Option<&'a OsStr>,
}

/// Runs plain `precedent` using the process's own terminal, streams and environment.
pub fn run() -> ExitCode {
    let env = Env {
        terminal: is_terminal(
            io::stdin().is_terminal(),
            io::stdout().is_terminal(),
            std::env::var_os("TERM").as_deref(),
            std::env::var_os("CI").as_deref(),
        ),
        home: None,
        path: None,
    };
    let home = std::env::var_os("HOME");
    let path_env = std::env::var_os("PATH");
    let env = Env {
        home: home.as_deref(),
        path: path_env.as_deref(),
        ..env
    };
    let mut sink = RealSink;
    let Ok(root) = std::env::current_dir() else {
        let _ = sink.err(&start::screen());
        return ExitCode::from(2);
    };
    let mut stdin = io::stdin().lock();
    let outcome = guide(&root, &mut stdin, &mut sink, &env, &mut |brew| {
        // Separate arguments, no shell, the terminal's own streams and the person's environment (§7).
        brew_command(brew)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
    });
    match outcome {
        Outcome::Code(code) => ExitCode::from(code),
        Outcome::Signal(sig) => {
            // SAFETY: restoring default disposition and raising `sig` ends the process by that
            // signal, as if `sig` had terminated it directly.
            unsafe {
                libc::signal(sig, libc::SIG_DFL);
                libc::raise(sig);
            }
            ExitCode::from(128u8.saturating_add(u8::try_from(sig).unwrap_or(2)))
        }
    }
}

/// Runs plain `precedent` with injected streams, terminal flag, `HOME` and `PATH`, writing plain
/// uncoloured text to `out` and `err` so tests need no real terminal.
pub fn run_with(
    root: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
    terminal: bool,
    home: Option<&OsStr>,
    path_env: Option<&OsStr>,
) -> u8 {
    let env = Env {
        terminal: is_terminal(terminal, terminal, None, None),
        home,
        path: path_env,
    };
    let mut sink = PlainSink { out, err };
    let outcome = guide(root, input, &mut sink, &env, &mut |brew| {
        let mut cmd = brew_command(brew);
        cmd.current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(h) = home {
            cmd.env("HOME", h);
        }
        if let Some(p) = path_env {
            cmd.env("PATH", p);
        }
        cmd.status()
    });
    match outcome {
        Outcome::Code(code) => code,
        Outcome::Signal(sig) => 128u8.saturating_add(u8::try_from(sig).unwrap_or(2)),
    }
}

enum Outcome {
    Code(u8),
    Signal(i32),
}

enum FirstAnswer {
    SetUp,
    Choose,
    Leave,
}

enum Prompted<T> {
    Answered(T),
    Eof,
    NotUnderstood,
    ReadError(io::Error),
}

fn read_one_line(input: &mut dyn BufRead) -> io::Result<Option<String>> {
    let mut buf = String::new();
    let n = input.read_line(&mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    if !buf.ends_with('\n') && buf.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(buf.trim().to_ascii_lowercase()))
}

fn ask_first(
    input: &mut dyn BufRead,
    sink: &mut dyn Sink,
    can_choose: bool,
) -> Prompted<FirstAnswer> {
    let prompt = if can_choose {
        "Enter to set up, c to choose, n to cancel: "
    } else {
        "Enter to set up, n to cancel: "
    };
    for attempt in 0..3 {
        sink.drop_waiting_input();
        let _ = sink.out(prompt);
        match read_one_line(input) {
            Ok(None) => {
                let _ = sink.out("\n");
                return Prompted::Eof;
            }
            Ok(Some(answer)) => match answer.as_str() {
                "" | "y" | "yes" => return Prompted::Answered(FirstAnswer::SetUp),
                "c" if can_choose => return Prompted::Answered(FirstAnswer::Choose),
                "n" | "no" => return Prompted::Answered(FirstAnswer::Leave),
                _ if attempt == 2 => return Prompted::NotUnderstood,
                _ => {}
            },
            Err(e) => return Prompted::ReadError(e),
        }
    }
    Prompted::NotUnderstood
}

fn ask_yes_no(
    input: &mut dyn BufRead,
    sink: &mut dyn Sink,
    question: &str,
    default: bool,
) -> Prompted<bool> {
    for attempt in 0..3 {
        sink.drop_waiting_input();
        let _ = sink.out(question);
        match read_one_line(input) {
            Ok(None) => {
                let _ = sink.out("\n");
                return Prompted::Eof;
            }
            Ok(Some(answer)) => match answer.as_str() {
                "" => return Prompted::Answered(default),
                "y" | "yes" => return Prompted::Answered(true),
                "n" | "no" => return Prompted::Answered(false),
                _ if attempt == 2 => return Prompted::NotUnderstood,
                _ => {}
            },
            Err(e) => return Prompted::ReadError(e),
        }
    }
    Prompted::NotUnderstood
}

fn beads_row(beads: &BeadsLook) -> (char, &'static str, String) {
    match beads {
        BeadsLook::Ready { .. } => ('+', "beads", "a to-do list for your agents".to_string()),
        BeadsLook::Missing { brew: Some(_) } => (
            '?',
            "beads",
            "a to-do list for your agents (not installed yet)".to_string(),
        ),
        BeadsLook::Missing { brew: None } => (
            '-',
            "beads",
            "not installed: https://github.com/gastownhall/beads".to_string(),
        ),
        BeadsLook::Unavailable(Unavailable::Already) => {
            ('-', "beads", "already set up, left as it is".to_string())
        }
        BeadsLook::Unavailable(Unavailable::Worktree { .. }) => (
            '-',
            "beads",
            "left out, beads lives in the main checkout".to_string(),
        ),
        BeadsLook::Unavailable(Unavailable::NoMainCheckout) => (
            '-',
            "beads",
            "left out, this repo has no main checkout".to_string(),
        ),
        BeadsLook::Unavailable(Unavailable::NoGit { .. } | Unavailable::GitFailed) => (
            '-',
            "beads",
            "left out, git couldn't read this repo".to_string(),
        ),
    }
}

fn render_preview(plan: &init::Plan, skill_look: SkillLook, terminal: bool) -> Option<String> {
    let guess = plan.guess.as_ref()?;
    let mut rows: Vec<(char, String, String)> = Vec::new();
    rows.push((
        '+',
        "precedent.toml".to_string(),
        guess.preview_toml.clone(),
    ));
    rows.push((
        guess.preview_decisions.0,
        guess.preview_decisions.1.clone(),
        guess.preview_decisions.2.to_string(),
    ));
    if let Some(ref hook) = plan.hook {
        rows.push(hook.preview.clone());
    }
    let (b_mark, b_name, b_what) = beads_row(&plan.beads);
    rows.push((b_mark, b_name.to_string(), b_what));
    if skill_look == SkillLook::NothingThere {
        rows.push((
            '+',
            "Claude Code skill".to_string(),
            "helps Claude write and follow decisions".to_string(),
        ));
    }
    rows.push(('-', "GitHub check".to_string(), plan.ci.preview(terminal)));

    let width = rows
        .iter()
        .map(|(_, name, _)| name.chars().count())
        .filter(|n| *n <= 30)
        .max()
        .unwrap_or(0);

    let mut text = format!("{}\n\n", paint(HEADING, "Set up precedent in this repo?"));
    for (mark, name, what) in &rows {
        let painted_mark = match mark {
            '+' => paint(GOOD, "+"),
            '?' => paint(WARNING, "?"),
            _ => paint(QUIET, "-"),
        };
        text.push_str(&format!("  {painted_mark} {name:width$}  {what}\n"));
    }
    text.push_str(
        "\nFiles you already have won't be replaced.\nWith beads, precedent can show which open tasks a changed decision affects.\n",
    );
    Some(text)
}

fn non_terminal_footer() -> String {
    format!(
        "\nThere is no terminal here to ask in, so nothing was written.\n{} doesn't install beads or the skill. Run what you need:\n\n  {}  Set up this repo (with beads when bd is installed)\n  {}  Set up this repo without beads\n  {}  Set up this repo with the GitHub Actions workflow\n  {}  Install the skill for Claude Code\n",
        paint(COMMAND, "precedent init"),
        paint(COMMAND, format!("{:<29}", "precedent init")),
        paint(COMMAND, format!("{:<29}", "precedent init --tracker none")),
        paint(COMMAND, format!("{:<29}", "precedent init --ci")),
        paint(COMMAND, format!("{:<29}", "precedent skill install")),
    )
}

fn say_starting_bd(sink: &mut dyn Sink, also_ci: bool, also_skill: bool) {
    let init = if also_ci {
        "precedent init --tracker beads --ci"
    } else {
        "precedent init --tracker beads"
    };
    let commands = if also_skill {
        format!(
            "{} and {}",
            paint(COMMAND, init),
            paint(COMMAND, "precedent skill install")
        )
    } else {
        paint(COMMAND, init)
    };
    let _ = sink.out(&format!(
        "\nSetting up beads, which takes a few seconds. If you stop it, delete .beads, then run {commands}.\n"
    ));
}

/// Keeps `Wrote`, `Left alone` and single-line `Note` items (including any missing code folder),
/// dropping `Not found` and `init`'s own `Next` list in favour of guided setup's ending.
fn prepare_guide_report(said: &mut Said) {
    const FLAT_PREFIX: &str =
        "files at the top aren't listed. code = [\".\"] checks them, the README included";
    let mut code_note = None;
    for (name, hint) in std::mem::take(&mut said.missing) {
        if name == "a code folder" {
            let line = if hint == "add it to precedent.toml when you have it" {
                "No code folder found yet; add one to precedent.toml when you have it.".to_string()
            } else if let Some(rest) = hint.strip_prefix(FLAT_PREFIX) {
                format!(
                    "Files at the top of the repo aren't checked. If your code is there, set code = [\".\"] in precedent.toml. That checks the README too{rest}."
                )
            } else {
                format!("No code folder found: {hint}.")
            };
            code_note = Some(line);
        }
    }
    if let Some(line) = code_note {
        said.notes.insert(0, line);
    }
    for note in &mut said.notes {
        *note = note.lines().map(str::trim).collect::<Vec<_>>().join(" ");
    }
    said.next.clear();
}

fn has_working_skill(home: Option<&OsStr>) -> bool {
    home.is_some_and(|h| {
        fs::metadata(Path::new(h).join(".claude/skills/precedent/SKILL.md"))
            .is_ok_and(|m| m.is_file())
    })
}

fn render_next_only(steps: &[String]) -> String {
    let mut out = format!("\n{}\n", paint(HEADING, "Next"));
    for (i, step) in steps.iter().enumerate() {
        out.push_str(&format!("  {}. {step}\n", i + 1));
    }
    out
}

fn render_ending(root: &Path, home: Option<&OsStr>, said: &Said, fix_steps: &[String]) -> String {
    let status = if said.commits_checked {
        "precedent is set up."
    } else {
        "precedent is set up, but commits aren't checked yet."
    };

    let mut steps = Vec::new();
    steps.extend(fix_steps.iter().cloned());
    steps.extend(said.guide_hook_next.iter().cloned());
    steps.push("Check that precedent.toml looks right.".to_string());
    if said.new_workflow {
        let decisions = if said.decisions_path.is_empty() {
            "DECISIONS.md"
        } else {
            &said.decisions_path
        };
        steps.push(format!(
            "Commit precedent.toml, {decisions} and {}.",
            ci::PATH
        ));
    }

    let which = if init::has_a_decision(root) {
        "a decision"
    } else {
        "your first decision"
    };
    if has_working_skill(home) {
        steps.push(format!(
            "Open Claude Code and type {} to write {which}.",
            paint(COMMAND, "/precedent")
        ));
    } else {
        steps.push(format!(
            "Write {which}: https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it"
        ));
    }

    let mut out = format!("\n{status}\n\n{}\n", paint(HEADING, "Next"));
    for (i, step) in steps.iter().enumerate() {
        out.push_str(&format!("  {}. {step}\n", i + 1));
    }
    out.push_str(
        "\nOther agents, GitHub checks and more: https://github.com/dariye/precedent/blob/main/docs/setup.md\n",
    );
    out
}

fn stop_on_prompt_failure<T>(prompted: Prompted<T>, sink: &mut dyn Sink) -> Result<T, Outcome> {
    match prompted {
        Prompted::Answered(v) => Ok(v),
        Prompted::Eof => Err(Outcome::Code(0)),
        Prompted::NotUnderstood => {
            let _ =
                sink.err("precedent: didn't understand three answers, so nothing was written.\n");
            Err(Outcome::Code(2))
        }
        Prompted::ReadError(e) => {
            let _ = sink.err(&format!(
                "precedent: couldn't read your answer ({}), so nothing was written.\n",
                e.kind()
            ));
            Err(Outcome::Code(2))
        }
    }
}

fn guide(
    root: &Path,
    input: &mut dyn BufRead,
    sink: &mut dyn Sink,
    env: &Env<'_>,
    brew_runner: &mut dyn FnMut(&Path) -> io::Result<ExitStatus>,
) -> Outcome {
    let (terminal, home, path_env) = (env.terminal, env.home, env.path);
    if fs::symlink_metadata(root.join("precedent.toml")).is_ok() {
        let _ = sink.err(&start::screen());
        return Outcome::Code(2);
    }

    let git = Git::look(root);
    match &git {
        Git::None => {
            let hint = format!(
                "This isn't a git repo. Run {}, then {} at the top of the repo.",
                paint(COMMAND, "git init"),
                paint(COMMAND, "precedent init")
            );
            let _ = sink.err(&start::screen_with_hint(Some(&hint)));
            return Outcome::Code(2);
        }
        Git::NoFiles => {
            let hint = format!(
                "There are no working files here. Run {} at the top of a checkout.",
                paint(COMMAND, "precedent init")
            );
            let _ = sink.err(&start::screen_with_hint(Some(&hint)));
            return Outcome::Code(2);
        }
        Git::Failed(_) => {
            let hint = format!(
                "Git couldn't read this repo. Run {} at the top of a checkout.",
                paint(COMMAND, "precedent init")
            );
            let _ = sink.err(&start::screen_with_hint(Some(&hint)));
            return Outcome::Code(2);
        }
        Git::Repo(repo) if repo.folder().is_some() => {
            let top = visible(&repo.top.display().to_string());
            let hint = format!(
                "This is a subfolder of a git repo. Run {} at its top, {top}.",
                paint(COMMAND, "precedent init")
            );
            let _ = sink.err(&start::screen_with_hint(Some(&hint)));
            return Outcome::Code(2);
        }
        Git::Repo(_) => {}
    }

    let initial_plan = match init::plan(root, path_env) {
        Ok(plan) => plan,
        Err(why) => {
            let _ = sink.err(&format!("precedent: {}\n", visible_lines(&why)));
            return Outcome::Code(2);
        }
    };
    let initial_skill = skill::look(home);
    let Some(preview) = render_preview(&initial_plan, initial_skill, terminal) else {
        let _ = sink.err(&start::screen());
        return Outcome::Code(2);
    };

    if !terminal {
        let _ = sink.err(&format!("{preview}{}", non_terminal_footer()));
        return Outcome::Code(2);
    }

    let _ = sink.out(&format!("{preview}\n"));

    let beads_applicable = matches!(
        initial_plan.beads,
        BeadsLook::Ready { .. } | BeadsLook::Missing { brew: Some(_) }
    );
    let ci_applicable = matches!(initial_plan.ci, ci::Plan::Write { .. });
    let skill_applicable = initial_skill == SkillLook::NothingThere;
    let can_choose = beads_applicable || ci_applicable || skill_applicable;

    let first = match stop_on_prompt_failure(ask_first(input, sink, can_choose), sink) {
        Ok(FirstAnswer::Leave) => return Outcome::Code(0),
        Ok(ans) => ans,
        Err(done) => return done,
    };

    const BREW_QUESTION: &str =
        "Beads isn't installed yet. Install it with Homebrew? (brew install beads) [Y/n] ";

    let mut want_beads = false;
    let mut chose_no_beads = false;
    let mut want_brew = false;
    let mut declined_brew = false;
    let mut want_ci = false;
    let mut want_skill = false;

    macro_rules! check_prompt {
        ($expr:expr) => {
            match stop_on_prompt_failure($expr, sink) {
                Ok(v) => v,
                Err(done) => return done,
            }
        };
    }

    let ask_brew = |input: &mut dyn BufRead, sink: &mut dyn Sink| -> Result<bool, Outcome> {
        sink.pause_before_brew();
        stop_on_prompt_failure(ask_yes_no(input, sink, BREW_QUESTION, true), sink)
    };

    match first {
        FirstAnswer::Leave => return Outcome::Code(0),
        FirstAnswer::SetUp => {
            want_skill = skill_applicable;
            match &initial_plan.beads {
                BeadsLook::Ready { .. } => want_beads = true,
                BeadsLook::Missing { brew: Some(_) } => match ask_brew(input, sink) {
                    Ok(true) => want_brew = true,
                    Ok(false) => declined_brew = true,
                    Err(done) => return done,
                },
                _ => {}
            }
        }
        FirstAnswer::Choose => {
            match &initial_plan.beads {
                BeadsLook::Ready { .. } => {
                    if check_prompt!(ask_yes_no(
                        input,
                        sink,
                        "Track open work with beads? [Y/n] ",
                        true
                    )) {
                        want_beads = true;
                    } else {
                        chose_no_beads = true;
                    }
                }
                BeadsLook::Missing { brew: Some(_) } => match ask_brew(input, sink) {
                    Ok(true) => want_brew = true,
                    Ok(false) => declined_brew = true,
                    Err(done) => return done,
                },
                _ => {}
            }
            if ci_applicable
                && check_prompt!(ask_yes_no(
                    input,
                    sink,
                    "Add a GitHub Actions workflow that runs the check? [y/N] ",
                    false
                ))
            {
                want_ci = true;
            }
            if skill_applicable
                && check_prompt!(ask_yes_no(
                    input,
                    sink,
                    "Install the skill for Claude Code? [Y/n] ",
                    true
                ))
            {
                want_skill = true;
            }
        }
    }

    // Re-check everything that was shown before writing a byte (§23).
    let second_plan = match init::plan(root, path_env) {
        Ok(plan) if plan == initial_plan => plan,
        _ => {
            let _ = sink.err(
                "precedent: the repo changed while setup was waiting, so nothing was written. Run precedent again.\n",
            );
            return Outcome::Code(2);
        }
    };
    if skill::look(home) != initial_skill {
        let _ = sink.err(
            "precedent: ~/.claude/skills/precedent changed while setup was waiting, so nothing was written. Run precedent again.\n",
        );
        return Outcome::Code(2);
    }

    let tracker = if want_beads {
        Tracker::Beads
    } else if want_brew || declined_brew || chose_no_beads {
        Tracker::None
    } else {
        Tracker::Default
    };

    let brew_fix = || {
        format!(
            "Run {}, then {}.",
            paint(COMMAND, "brew install beads"),
            paint(COMMAND, "precedent init --tracker beads")
        )
    };
    let bd_fix = |unfinished: bool| {
        if unfinished {
            format!(
                "Delete .beads, then run {}.",
                paint(COMMAND, "precedent init --tracker beads")
            )
        } else {
            format!(
                "Run {} to try again.",
                paint(COMMAND, "precedent init --tracker beads")
            )
        }
    };

    let mut said = Said::default();
    init::apply_with(root, second_plan, tracker, want_ci, &mut said, &mut || {
        say_starting_bd(sink, want_ci, want_skill);
    });
    if said.code == 2 {
        prepare_guide_report(&mut said);
        let rendered = said.render();
        if !rendered.is_empty() {
            let _ = sink.out(&format!("\n{rendered}"));
        }
        let err_out = if want_skill {
            said.err.replace(" Everything else was.", "")
        } else {
            said.err.clone()
        };
        let _ = sink.err(&err_out);
        if said.toml_written {
            let retry = if want_ci {
                "precedent init --ci"
            } else {
                "precedent init"
            };
            let mut steps = vec![format!(
                "Fix that, then run {}. It adds what is missing.",
                paint(COMMAND, retry)
            )];
            if want_skill {
                steps.push(format!(
                    "Run {}.",
                    paint(COMMAND, "precedent skill install")
                ));
            }
            if want_brew {
                steps.push(brew_fix());
            } else if said.bd_failed {
                steps.push(bd_fix(said.bd_unfinished));
            }
            let _ = sink.out(&render_next_only(&steps));
        }
        return Outcome::Code(2);
    }

    if declined_brew {
        said.notes.push(
            "Beads was left out. To add it later, run brew install beads, then precedent init --tracker beads."
                .to_string(),
        );
    }
    prepare_guide_report(&mut said);

    let mut init_cmd = "precedent init".to_string();
    if chose_no_beads || declined_brew {
        init_cmd.push_str(" --tracker none");
    }
    if want_ci {
        init_cmd.push_str(" --ci");
    }

    if want_skill {
        let skill_res = skill::home_folder(home.map(OsStr::to_os_string))
            .and_then(|h| skill::install(&h, skill::FILES));
        match skill_res {
            Ok(_) => {
                said.wrote("~/.claude/skills/precedent", "the skill, for Claude Code");
                let _ = sink.out(&format!(
                    "\nRan {}, then {}.\n\n{}",
                    paint(COMMAND, &init_cmd),
                    paint(COMMAND, "precedent skill install"),
                    said.render()
                ));
            }
            Err(skill_why) => {
                let _ = sink.out(&format!(
                    "\nRan {}.\n\n{}",
                    paint(COMMAND, &init_cmd),
                    said.render()
                ));
                if !said.err.is_empty() {
                    let trimmed = said.err.replace(" Everything else was.", "");
                    let _ = sink.err(&trimmed);
                }
                let _ = sink.err(&format!("precedent: {}\n", visible_lines(&skill_why)));
                let mut fixes = vec![format!(
                    "Fix that, then run {}.",
                    paint(COMMAND, "precedent skill install")
                )];
                if want_brew {
                    fixes.push(brew_fix());
                } else if !said.err.is_empty() {
                    fixes.push(bd_fix(said.bd_unfinished));
                }
                let _ = sink.out(&render_ending(root, home, &said, &fixes));
                return Outcome::Code(2);
            }
        }
    } else {
        let _ = sink.out(&format!(
            "\nRan {}.\n\n{}",
            paint(COMMAND, &init_cmd),
            said.render()
        ));
    }

    if !want_brew {
        let fixes = if !said.err.is_empty() {
            let _ = sink.err(&said.err);
            vec![bd_fix(said.bd_unfinished)]
        } else {
            Vec::new()
        };
        let _ = sink.out(&render_ending(root, home, &said, &fixes));
        return Outcome::Code(said.code);
    }

    let _ = sink.out(&format!(
        "\nThe repo is set up. Now installing beads. If this stops, run {}, then {}.\n",
        paint(COMMAND, "brew install beads"),
        paint(COMMAND, "precedent init --tracker beads"),
    ));

    let Some(brew_path) = beads::find_runnable("brew", path_env) else {
        let _ = sink.err("precedent: brew isn't on PATH, so beads wasn't installed.\n");
        let _ = sink.out(&render_ending(root, home, &said, &[brew_fix()]));
        return Outcome::Code(1);
    };

    match brew_runner(&brew_path) {
        Err(e) => {
            let _ = sink.err(&format!(
                "precedent: brew couldn't be run: {}. Beads wasn't set up.\n",
                e.kind()
            ));
            let _ = sink.out(&render_ending(root, home, &said, &[brew_fix()]));
            return Outcome::Code(1);
        }
        Ok(status) => {
            if let Some(sig) = status.signal() {
                return Outcome::Signal(sig);
            }
            if status.code() == Some(130) {
                return Outcome::Code(130);
            }
            if !status.success() {
                let _ = sink.err("precedent: brew install beads failed, so beads wasn't set up.\n");
                let _ = sink.out(&render_ending(root, home, &said, &[brew_fix()]));
                return Outcome::Code(1);
            }
        }
    }

    let post_git = Git::look(root);
    match beads::look(root, &post_git, path_env) {
        BeadsLook::Missing { .. } => {
            let _ = sink.err("precedent: brew finished, and bd still isn't on PATH.\n");
            let fix = format!(
                "Open a new terminal, then run {}.",
                paint(COMMAND, "precedent init --tracker beads")
            );
            let _ = sink.out(&render_ending(root, home, &said, &[fix]));
            Outcome::Code(1)
        }
        BeadsLook::Unavailable(u) => {
            let mut after = Said::default();
            init::say_beads(&mut after, Some(&Beads::Left(u.message())), true, false);
            prepare_guide_report(&mut after);
            let rendered = after.render();
            if !rendered.is_empty() {
                let _ = sink.out(&format!("\n{rendered}"));
            }
            let _ = sink.out(&render_ending(root, home, &said, &[]));
            Outcome::Code(said.code)
        }
        BeadsLook::Ready { bd } => {
            say_starting_bd(sink, false, false);
            let outcome = beads::run(root, &bd);
            let mut after = Said::default();
            init::say_beads(&mut after, Some(&outcome), true, true);
            prepare_guide_report(&mut after);
            let rendered = after.render();
            if !rendered.is_empty() {
                let _ = sink.out(&format!("\n{rendered}"));
            }
            let fixes = if !after.err.is_empty() {
                let _ = sink.err(&after.err);
                vec![bd_fix(after.bd_unfinished)]
            } else {
                Vec::new()
            };
            let _ = sink.out(&render_ending(root, home, &said, &fixes));
            Outcome::Code(said.code.max(after.code))
        }
    }
}
