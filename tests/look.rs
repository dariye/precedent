//! How the command line looks (§27): one layout everywhere, colour only in a terminal.
//! Every repo here is made up and lives in a temporary folder.

mod common;

use common::Temp;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const BIN: &str = env!("CARGO_BIN_EXE_precedent");

fn find_tool(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} is needed for tests"))
}

fn script_bin() -> &'static Path {
    static SCRIPT: OnceLock<PathBuf> = OnceLock::new();
    SCRIPT.get_or_init(|| find_tool("script"))
}

/// A pinned `PATH` folder holding only `git` and `sh`, so host `bd` or `brew` is never seen.
fn pinned_tools() -> Temp {
    static FOUND: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    let (git, sh) = FOUND.get_or_init(|| (find_tool("git"), find_tool("sh")));
    let tools = Temp::new("look-tools");
    std::os::unix::fs::symlink(git, tools.path().join("git")).unwrap();
    std::os::unix::fs::symlink(sh, tools.path().join("sh")).unwrap();
    tools
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

/// A clean environment, so nothing on this machine picks the colour or tools.
fn clean(command: &mut Command, cwd: &Path, tools: &Path, env: &[(&str, &str)]) {
    for name in ["NO_COLOR", "CLICOLOR", "CLICOLOR_FORCE", "CI"] {
        command.env_remove(name);
    }
    command
        .current_dir(cwd)
        .env("PATH", tools)
        .env("HOME", cwd.join(".home"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("TERM", "xterm-256color")
        .envs(env.iter().copied())
        .stdin(Stdio::null());
}

fn ran(out: std::process::Output) -> Ran {
    Ran {
        code: out.status.code().unwrap(),
        out: String::from_utf8(out.stdout).unwrap(),
        err: String::from_utf8(out.stderr).unwrap(),
    }
}

fn piped(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let tools = pinned_tools();
    let mut command = Command::new(BIN);
    command.args(args);
    clean(&mut command, cwd, tools.path(), env);
    ran(command.output().unwrap())
}

/// Runs precedent with a terminal on stdout and stderr, through `script`. Gives back what the
/// terminal showed, both streams together.
fn terminal(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let tools = pinned_tools();
    let mut command = Command::new(script_bin());
    if cfg!(target_os = "macos") {
        command.args(["-q", "/dev/null", BIN]).args(args);
    } else {
        let quoted = |word: &str| format!("'{}'", word.replace('\'', r"'\''"));
        let line: Vec<String> = std::iter::once(BIN)
            .chain(args.iter().copied())
            .map(quoted)
            .collect();
        command.args(["-qec", &line.join(" "), "/dev/null"]);
    }
    clean(&mut command, cwd, tools.path(), env);
    let ran = ran(command.output().unwrap());
    // A terminal ends lines with a carriage return, and a Mac's `script` echoes its end of input.
    let shown = ran.out.replace("^D\u{8}\u{8}", "").replace("\r\n", "\n");
    (ran.code, shown)
}

fn plain(text: &str) -> String {
    anstream::adapter::strip_str(text).to_string()
}

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **21 days**\n\nDecided 2026-03-04.\n\n## 2. Renewals: **one**\n\nDecided 2026-03-04.\n";

/// A repo whose code cites decision `cited`.
fn repo(tag: &str, cited: u32) -> Temp {
    let t = Temp::new(tag);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    t.write("DECISIONS.md", DECISIONS);
    t.write(
        "src/reminders.py",
        format!("REMINDER_DAYS = 2  # §{cited}: in time to renew\n"),
    );
    t
}

fn warned(tag: &str) -> Temp {
    let t = repo(tag, 1);
    t.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan length: **21 days**\n",
    );
    t
}

/// With the made-up home folder `skill install` writes to.
fn with_home(t: Temp) -> Temp {
    std::fs::create_dir_all(t.path().join(".home")).unwrap();
    t
}

/// Each way of running precedent that prints something, with the repo it runs in.
fn cases(tag: &str) -> Vec<(Temp, Vec<&'static str>)> {
    let clean = |n: &str| repo(&format!("{tag}-{n}"), 1);
    vec![
        (clean("bare"), vec![]),
        (clean("help"), vec!["--help"]),
        (clean("subhelp"), vec!["help", "check"]),
        (clean("usage"), vec!["no-such-command"]),
        (clean("check"), vec!["check"]),
        (repo(&format!("{tag}-error"), 4), vec!["check"]),
        (warned(&format!("{tag}-warning")), vec!["check"]),
        (clean("status"), vec!["status"]),
        (repo(&format!("{tag}-status-error"), 4), vec!["status"]),
        (clean("impact"), vec!["impact", "1"]),
        (clean("coverage"), vec!["coverage"]),
        (clean("entries"), vec!["entries"]),
        (Temp::new(&format!("{tag}-init")), vec!["init"]),
        (with_home(clean("skill")), vec!["skill", "install"]),
    ]
}

#[test]
fn a_terminal_gets_colour_and_the_same_words_as_a_pipe() {
    for ((a, args), (b, _)) in cases("tty").into_iter().zip(cases("pipe")) {
        let (code, shown) = terminal(a.path(), &args, &[]);
        let same = piped(b.path(), &args, &[]);
        assert!(
            shown.contains('\u{1b}'),
            "{args:?} has no colour: {shown:?}"
        );
        assert_eq!(plain(&shown), same.out + &same.err, "{args:?}");
        assert_eq!(code, same.code, "{args:?}");
    }
}

#[test]
fn a_pipe_never_gets_colour_even_when_the_environment_asks_for_it() {
    let asking = [("CLICOLOR_FORCE", "1"), ("CLICOLOR", "1"), ("CI", "true")];
    for (t, args) in cases("forced") {
        let ran = piped(t.path(), &args, &asking);
        let both = ran.out + &ran.err;
        assert!(!both.is_empty(), "{args:?}");
        assert!(!both.contains('\u{1b}'), "{args:?}: {both:?}");
    }
}

#[test]
fn no_color_and_a_dumb_terminal_get_no_colour() {
    for (name, value) in [("NO_COLOR", "1"), ("TERM", "dumb")] {
        for (t, args) in cases(&format!("off-{name}")) {
            let (_, shown) = terminal(t.path(), &args, &[(name, value)]);
            assert!(!shown.is_empty(), "{args:?}");
            assert!(!shown.contains('\u{1b}'), "{name} {args:?}: {shown:?}");
        }
    }
}

#[test]
fn json_is_never_coloured() {
    let t = repo("json", 1);
    for command in ["status", "entries"] {
        let (code, shown) = terminal(t.path(), &[command, "--json"], &[]);
        assert_eq!(code, 0, "{command}: {shown}");
        assert!(!shown.contains('\u{1b}'), "{command}: {shown:?}");
        assert_eq!(shown, piped(t.path(), &[command, "--json"], &[]).out);
    }
}

/// The command names clap lists in a help text, apart from `help` itself.
fn listed(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|l| *l != "Commands:")
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_string)
        .collect()
}

#[test]
fn the_start_screen_names_every_command() {
    let t = Temp::new("start");
    let bare = piped(t.path(), &[], &[]);
    assert_eq!(bare.code, 2);
    assert_eq!(bare.out, "");
    let top = listed(&piped(t.path(), &["--help"], &[]).out);
    assert!(top.len() > 5, "{top:?}");
    for name in top {
        let under = listed(&piped(t.path(), &["help", &name], &[]).out);
        let full: Vec<String> = if under.is_empty() {
            vec![format!("precedent {name} ")]
        } else {
            under
                .iter()
                .map(|u| format!("precedent {name} {u} "))
                .collect()
        };
        for command in full {
            assert!(
                bare.err.contains(&command),
                "no {command:?} in:\n{}",
                bare.err
            );
        }
    }
}

#[test]
fn the_start_screen_is_grouped_by_what_you_are_doing() {
    let t = Temp::new("groups");
    let version = env!("CARGO_PKG_VERSION");
    let expected = format!(
        "precedent {version}
Keeps your code and the decisions behind it in step.

Start
  precedent init           Set up this repo
  precedent skill install  Give your agent the skill

While you work
  precedent check          Find links to decisions that don't exist
  precedent impact         List what to reread before you merge

Look around
  precedent status         Show what is in the repo
  precedent coverage       List the decisions no test cites
  precedent entries        List the decisions

precedent help <command> says more about one.
"
    );
    assert_eq!(piped(t.path(), &[], &[]).err, expected);
}

#[test]
fn check_lists_findings_then_what_it_scanned_then_the_result() {
    let failing = piped(repo("layout-fail", 4).path(), &["check"], &[]);
    assert_eq!(failing.code, 1);
    assert_eq!(
        failing.out,
        "src/reminders.py:1: error: \u{a7}4 is cited but DECISIONS.md has no entry 4.
  fix  Cite an existing decision, or add entry 4 to DECISIONS.md.

Scanned
  DECISIONS.md    0 citations   2 decisions
  src             1 citation    1 file
Ignored nothing.
Left out nothing.
Not listed in precedent.toml: rules, rfcs, tests, ignore.

✗ 1 error, 0 warnings.
"
    );

    let t = repo("layout-pass", 1);
    t.write("src/logo.bin", [0u8, 1]);
    let passing = piped(t.path(), &["check"], &[]);
    assert_eq!(
        passing.out,
        "Scanned
  DECISIONS.md    0 citations   2 decisions
  src             1 citation    1 file
Ignored nothing.
Left out 0 files named by .gitignore, 1 file that isn't text and 0 links to folders.
Not listed in precedent.toml: rules, rfcs, tests, ignore.

✓ The links and records hold up. 0 errors, 0 warnings.
"
    );

    let strict = piped(warned("layout-strict").path(), &["check", "--strict"], &[]);
    assert_eq!(strict.code, 1);
    assert!(
        strict.out.ends_with(
            "\n✗ 0 errors, 1 warning.\nFailed only because of --strict, which fails on warnings. Without it, this passes.\n"
        ),
        "{}",
        strict.out
    );
}

#[test]
fn init_says_what_it_wrote_what_it_missed_and_what_is_next() {
    let t = Temp::new("init-plain");
    let git = Command::new("git")
        .args(["init", "-qb", "work"])
        .current_dir(t.path())
        .status()
        .unwrap();
    assert!(git.success());
    t.write("PRODUCT.md", "# Product\n");
    t.write("src/loans.py", "x = 1\n");
    t.write("tests/test_loans.py", "x = 1\n");
    let ran = piped(t.path(), &["init"], &[]);
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
    assert_eq!(
        ran.out,
        "Wrote
  ✓ DECISIONS.md           empty, for your decisions
  ✓ precedent.toml         says what gets checked
      rules      PRODUCT.md
      decisions  DECISIONS.md
      code       src
      tests      tests
  ✓ .git/hooks/pre-commit  runs precedent check before each commit

Not found
  - an rfcs folder         if you add one, list it in precedent.toml

Note
  - Beads isn't installed. Install it from https://github.com/gastownhall/beads, then run precedent init --tracker beads.

Next
  1. Read precedent.toml and correct anything it got wrong.
  2. Run precedent check.
  3. CI is optional. precedent init --ci adds a GitHub Actions workflow, which checks what the hook can't: other clones, pull requests and cloud sessions.
  4. Add the two lines at https://github.com/dariye/precedent/blob/main/skill/references/formats.md#a-line-for-the-projects-agent-file to your agent file, such as AGENTS.md, so an agent that never loads the skill still reads a decision before it changes the code.
  5. Write a decision and cite it where the code relies on it: https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it
"
    );
}

#[test]
fn init_says_what_it_left_alone() {
    let t = Temp::new("init-left");
    let git = Command::new("git")
        .args(["init", "-qb", "work"])
        .current_dir(t.path())
        .status()
        .unwrap();
    assert!(git.success());
    t.write("DECISIONS.md", DECISIONS);
    t.write(".git/hooks/pre-commit", "#!/usr/bin/env python3\n");
    let ran = piped(t.path(), &["init"], &[]);
    assert!(
        ran.out.contains(
            "\nLeft alone\n  - .git/hooks/pre-commit isn't a shell script, so it was left alone. Make it run precedent check and stop the commit if that fails.\n"
        ),
        "{}",
        ran.out
    );
}
