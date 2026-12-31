//! How the command line looks (§27): one layout everywhere, colour only in a terminal.
//! Every repo here is made up and lives in a temporary folder.

mod common;

use common::Temp;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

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

/// A pinned `PATH` folder holding only `git`, `sh` and `mkdir`, so host `bd` or `brew` is never seen.
fn pinned_tools() -> Temp {
    static FOUND: OnceLock<(PathBuf, PathBuf, PathBuf)> = OnceLock::new();
    let (git, sh, mkdir) =
        FOUND.get_or_init(|| (find_tool("git"), find_tool("sh"), find_tool("mkdir")));
    let tools = Temp::new("look-tools");
    std::os::unix::fs::symlink(git, tools.path().join("git")).unwrap();
    std::os::unix::fs::symlink(sh, tools.path().join("sh")).unwrap();
    std::os::unix::fs::symlink(mkdir, tools.path().join("mkdir")).unwrap();
    tools
}

struct Ran {
    code: Option<i32>,
    signal: Option<i32>,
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
        code: out.status.code(),
        signal: out.status.signal(),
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

fn script_command_for(program: &str, args: &[&str]) -> Command {
    let mut command = Command::new(script_bin());
    if cfg!(target_os = "macos") {
        command.args(["-q", "/dev/null", program]).args(args);
    } else {
        let quoted = |word: &str| format!("'{}'", word.replace('\'', r"'\''"));
        let line: Vec<String> = std::iter::once(program)
            .chain(args.iter().copied())
            .map(quoted)
            .collect();
        command.args(["-qec", &line.join(" "), "/dev/null"]);
    }
    command
}

fn script_command(args: &[&str]) -> Command {
    script_command_for(BIN, args)
}

fn clean_pty_text(raw: &str) -> String {
    raw.replace("^D\u{8}\u{8}", "").replace("\r\n", "\n")
}

/// Runs precedent with a terminal on stdout and stderr, through `script`. Gives back how it ended
/// (`code`, `signal`) and what the terminal showed, both streams together.
fn terminal_status(
    cwd: &Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> (Option<i32>, Option<i32>, String) {
    let tools = pinned_tools();
    let mut command = script_command(args);
    clean(&mut command, cwd, tools.path(), env);
    let ran = ran(command.output().unwrap());
    // A terminal ends lines with a carriage return, and a Mac's `script` echoes its end of input.
    (ran.code, ran.signal, clean_pty_text(&ran.out))
}

fn terminal(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> (Option<i32>, String) {
    let (code, _, shown) = terminal_status(cwd, args, env);
    (code, shown)
}

/// Runs `precedent` in a pseudo-terminal through `script`, waiting for each substring in `steps`
/// before sending its bytes, with a strict time limit so a stuck prompt never hangs the suite.
fn terminal_interactive_with(
    cwd: &Path,
    extra_bin: Option<&Path>,
    env: &[(&str, &str)],
    mut command: Command,
    steps: &[(&str, &[u8])],
) -> (Option<i32>, Option<i32>, String) {
    let tools = pinned_tools();
    let path = match extra_bin {
        Some(extra) => std::env::join_paths([extra, tools.path()]).unwrap(),
        None => tools.path().as_os_str().to_os_string(),
    };
    clean(&mut command, cwd, tools.path(), env);
    command
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 256];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut captured = Vec::new();

    for (wait_for, send) in steps {
        if let Some(ms) = wait_for.strip_prefix(":sleep_ms:") {
            std::thread::sleep(Duration::from_millis(ms.parse().unwrap()));
            let _ = stdin.write_all(send);
            let _ = stdin.flush();
            continue;
        }
        loop {
            let text = String::from_utf8_lossy(&captured);
            if plain(&clean_pty_text(&text)).contains(wait_for) {
                break;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "timed out waiting for {wait_for:?} in PTY output:\n{}",
                    String::from_utf8_lossy(&captured)
                );
            }
            match rx.recv_timeout(remaining.min(Duration::from_millis(50))) {
                Ok(chunk) => captured.extend_from_slice(&chunk),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!(
                        "PTY closed before showing {wait_for:?}:\n{}",
                        String::from_utf8_lossy(&captured)
                    );
                }
            }
        }
        let _ = stdin.write_all(send);
        let _ = stdin.flush();
    }

    let status = loop {
        while let Ok(chunk) = rx.try_recv() {
            captured.extend_from_slice(&chunk);
        }
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "timed out waiting for precedent in PTY to exit:\n{}",
                String::from_utf8_lossy(&captured)
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    drop(stdin);
    let _ = reader.join();
    while let Ok(chunk) = rx.try_recv() {
        captured.extend_from_slice(&chunk);
    }
    let shown = clean_pty_text(&String::from_utf8_lossy(&captured));
    (status.code(), status.signal(), shown)
}

fn terminal_interactive(
    cwd: &Path,
    extra_bin: Option<&Path>,
    steps: &[(&str, &[u8])],
) -> (Option<i32>, Option<i32>, String) {
    terminal_interactive_with(cwd, extra_bin, &[], script_command(&[]), steps)
}

fn plain(text: &str) -> String {
    anstream::adapter::strip_str(text).to_string()
}

fn painted_number(number: &str) -> String {
    let style = anstyle::AnsiColor::Magenta.on_default().bold();
    let out = format!("{style}{number}{style:#}");
    assert!(out.contains("35") && !out.contains("95"), "{out:?}");
    out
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
        assert_eq!(code, Some(0), "{command}: {shown}");
        assert!(!shown.contains('\u{1b}'), "{command}: {shown:?}");
        assert_eq!(shown, piped(t.path(), &[command, "--json"], &[]).out);
    }
}

#[test]
fn section_numbers_have_their_own_colour_across_every_command() {
    let n1 = painted_number("\u{a7}1");
    let n2 = painted_number("\u{a7}2");
    let n4 = painted_number("\u{a7}4");
    let n9 = painted_number("\u{a7}9");

    // 1. `check` with a broken citation paints section numbers in problem and fix, and keeps spaced `\u{a7} 5` plain.
    let check_repo = Temp::new("num-check");
    check_repo.write(
        "precedent.toml",
        "decisions = \"\u{a7}9.md\"\ncode = [\"src\"]\n",
    );
    check_repo.write("\u{a7}9.md", DECISIONS);
    check_repo.write("src/reminders.py", "REMINDER_DAYS = 2  # \u{a7}4\n");
    let (code, shown) = terminal(check_repo.path(), &["check"], &[]);
    assert_eq!(code, Some(1), "{shown}");
    assert!(
        shown.contains(&format!("{n4} is cited")),
        "missing NUMBER on problem citation:\n{shown:?}"
    );
    assert!(
        shown.contains(&format!("add entry 4 to {n9}.md.")),
        "missing NUMBER on fix citation:\n{shown:?}"
    );
    assert_eq!(plain(&shown), piped(check_repo.path(), &["check"], &[]).out);

    let empty_decisions = Temp::new("num-check-law");
    empty_decisions.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    empty_decisions.write("DECISIONS.md", "# Decisions\n");
    empty_decisions.write("src/reminders.py", "REMINDER_DAYS = 2  # \u{a7}4\n");
    let (_, law_shown) = terminal(empty_decisions.path(), &["check"], &[]);
    assert!(
        law_shown.contains("as in \u{a7} 5."),
        "spaced \u{a7} 5 must stay plain:\n{law_shown:?}"
    );

    // 2. `impact 1`.
    let one = repo("num-impact-one", 1);
    let (code, shown) = terminal(one.path(), &["impact", "1"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(
        shown.contains(&n1),
        "missing NUMBER in impact 1:\n{shown:?}"
    );
    assert_eq!(plain(&shown), piped(one.path(), &["impact", "1"], &[]).out);

    // 3. `impact` on a branch: headings and both `Changed:` and `To reread:` lists.
    let branch = Temp::new("num-impact-branch");
    let run_git = |args: &[&str]| {
        let status = Command::new("git")
            .args(args)
            .current_dir(branch.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    run_git(&["init", "-qb", "main"]);
    branch.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    branch.write("DECISIONS.md", DECISIONS);
    branch.write("src/loans.py", "LOAN_DAYS = 21  # \u{a7}1\n");
    branch.write("src/renewals.py", "MAX_RENEWALS = 1  # \u{a7}2\n");
    run_git(&["add", "-A"]);
    run_git(&["commit", "-qm", "start"]);
    run_git(&["checkout", "-qb", "work"]);
    branch.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan length: **28 days**\n\nDecided 2026-03-04.\n\n## 2. Renewals: **one**\n\nDecided 2026-03-04.\n",
    );
    branch.write("src/renewals.py", "MAX_RENEWALS = 2  # \u{a7}2\n");
    let (code, shown) = terminal(branch.path(), &["impact"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(
        shown.contains(&format!("Changed: {n1}\n")),
        "missing NUMBER in Changed list:\n{shown:?}"
    );
    assert!(
        shown.contains(&format!("To reread: {n2}\n")),
        "missing NUMBER in To reread list:\n{shown:?}"
    );
    let changed_heading = shown
        .lines()
        .find(|l| plain(l) == "\u{a7}1 changed: Loan length")
        .unwrap_or_else(|| panic!("no changed heading in:\n{shown}"));
    assert!(
        changed_heading.contains(&n1),
        "missing NUMBER in changed heading: {changed_heading:?}"
    );
    let reread_heading = shown
        .lines()
        .find(|l| plain(l) == "\u{a7}2: Renewals: one")
        .unwrap_or_else(|| panic!("no reread heading in:\n{shown}"));
    assert!(
        reread_heading.contains(&n2),
        "missing NUMBER in reread heading: {reread_heading:?}"
    );
    assert_eq!(plain(&shown), piped(branch.path(), &["impact"], &[]).out);

    // 4. `entries`.
    let entries_repo = repo("num-entries", 1);
    let (code, shown) = terminal(entries_repo.path(), &["entries"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(
        shown.contains(&format!("{n1}: Loan length: 21 days\n")),
        "missing NUMBER in entries:\n{shown:?}"
    );
    assert!(
        shown.contains(&format!("{n2}: Renewals: one\n")),
        "missing NUMBER in entries:\n{shown:?}"
    );
    assert_eq!(
        plain(&shown),
        piped(entries_repo.path(), &["entries"], &[]).out
    );

    // 5. `coverage`.
    let cov_repo = repo("num-coverage", 1);
    let (code, shown) = terminal(cov_repo.path(), &["coverage"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(
        shown.contains(&n1) && shown.contains(&n2),
        "missing NUMBER in coverage:\n{shown:?}"
    );
    assert_eq!(
        plain(&shown),
        piped(cov_repo.path(), &["coverage"], &[]).out
    );

    // 6. `status` with an RFC that cites a decision.
    let status_repo = repo("num-status", 1);
    status_repo.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    status_repo.write(
        "rfcs/0001-loans.md",
        "# RFC 0001: Loans\n\n- Status: Accepted\n- Decision: \u{a7}1\n- Built: 2026-03-05\n",
    );
    status_repo.write(
        "rfcs/README.md",
        "| # | Title | Status | Decision |\n|---|---|---|---|\n| 0001 | Loans | Accepted | \u{a7}1 |\n",
    );
    let (code, shown) = terminal(status_repo.path(), &["status"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(shown.contains(&n1), "missing NUMBER in status:\n{shown:?}");
    assert_eq!(
        plain(&shown),
        piped(status_repo.path(), &["status"], &[]).out
    );
}

#[test]
fn open_work_bead_titles_paint_section_numbers_in_a_terminal_and_keep_pipe_words() {
    let t = Temp::new("num-open-work");
    let repo_dir = t.path().join("repo");
    let stub_dir = t.path().join("stub");
    fs::create_dir_all(&repo_dir).unwrap();
    fs::create_dir_all(&stub_dir).unwrap();

    t.write(
        "repo/precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    t.write("repo/DECISIONS.md", DECISIONS);
    t.write("repo/src/reminders.py", "REMINDER_DAYS = 2  # \u{a7}1\n");
    t.write(
        "repo/.beads/embeddeddolt/library/.dolt/noms/manifest",
        "m\n",
    );
    t.write(
        "repo/.beads/metadata.json",
        "{\"database\":\"dolt\",\"backend\":\"dolt\",\"dolt_mode\":\"embedded\",\"dolt_database\":\"library\",\"project_id\":\"proj-123\"}\n",
    );

    let bd = stub_dir.join("bd");
    let expected_json = "[{\"id\":\"lib-4f2\",\"title\":\"Align \\u001b[31mreminders with \\u00a71, \\u00a72 and \\u00a7 5\"}]\n";
    fs::write(
        &bd,
        "#!/bin/sh\nprintf '%s\\n' '[{\"id\":\"lib-4f2\",\"title\":\"Align \\u001b[31mreminders with \\u00a71, \\u00a72 and \\u00a7 5\"}]'\n",
    )
    .unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();

    let host_path = std::env::var_os("PATH").expect("PATH is set");
    for shell in ["sh", "bash", "zsh", "ksh", "dash"] {
        if let Some(bin) = std::env::split_paths(&host_path)
            .map(|dir| dir.join(shell))
            .find(|p| p.is_file())
        {
            let out = Command::new(bin).arg(&bd).output().unwrap();
            assert!(out.status.success(), "{shell}");
            let text = String::from_utf8(out.stdout).unwrap();
            assert_eq!(text, expected_json, "{shell}");
            let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(parsed[0]["id"], "lib-4f2", "{shell}");
        }
    }

    let tools = pinned_tools();
    let path = std::env::join_paths([stub_dir.as_path(), tools.path()]).unwrap();

    let mut tty_cmd = script_command(&["impact", "1"]);
    clean(&mut tty_cmd, &repo_dir, tools.path(), &[]);
    tty_cmd.env("PATH", &path);
    let tty_ran = ran(tty_cmd.output().unwrap());
    let shown = clean_pty_text(&tty_ran.out);
    assert_eq!(tty_ran.code, Some(0), "{shown}");

    let mut pipe_cmd = Command::new(BIN);
    pipe_cmd.args(["impact", "1"]);
    clean(&mut pipe_cmd, &repo_dir, tools.path(), &[]);
    pipe_cmd.env("PATH", &path);
    let same = ran(pipe_cmd.output().unwrap());
    assert_eq!(same.code, Some(0), "{}{}", same.out, same.err);
    assert_eq!(same.err, "");
    assert!(!same.out.contains('\u{1b}'), "{:?}", same.out);

    let n1 = painted_number("\u{a7}1");
    let n2 = painted_number("\u{a7}2");
    assert!(
        !shown.contains("\u{1b}[31m"),
        "raw escape from bead title leaked:\n{shown:?}"
    );
    assert!(
        shown.contains(&format!(
            "    lib-4f2  Align \\u{{1b}}[31mreminders with {n1}, {n2} and \u{a7} 5\n"
        )),
        "missing NUMBER in open work bead title:\n{shown:?}"
    );
    assert_eq!(plain(&shown), same.out);
}

#[test]
fn coloured_numbers_keep_column_widths_in_coverage_and_status() {
    let n1 = painted_number("\u{a7}1");
    let n2 = painted_number("\u{a7}2");
    let n10 = painted_number("\u{a7}10");

    // `coverage` with 1-digit and 2-digit numbers.
    let cov = Temp::new("pad-coverage");
    cov.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    cov.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan length: **21 days**\n\nDecided 2026-03-04.\n\n## 10. Late notice: **email**\n\nDecided 2026-03-04.\n**No test:** checked by hand.\n",
    );
    let (code, shown) = terminal(cov.path(), &["coverage"], &[]);
    let same = piped(cov.path(), &["coverage"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(
        shown.contains(&n1) && shown.contains(&n10),
        "missing NUMBER in coverage:\n{shown:?}"
    );
    assert_eq!(plain(&shown), same.out);
    assert!(
        same.out.contains("  \u{a7}1   Loan length\n"),
        "expected padded row in:\n{}",
        same.out
    );
    assert!(
        same.out
            .contains("  \u{a7}10  Late notice: checked by hand.\n"),
        "expected two-digit row in:\n{}",
        same.out
    );

    // `status` with one decision, two decisions and `-`.
    let st = repo("pad-status", 1);
    st.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    st.write(
        "rfcs/0001-loans.md",
        "# RFC 0001: Loans\n\n- Status: Accepted\n- Decision: \u{a7}1\n- Built: 2026-03-05\n",
    );
    st.write(
        "rfcs/0002-both.md",
        "# RFC 0002: Both\n\n- Status: Accepted\n- Decision: \u{a7}1, \u{a7}2\n",
    );
    st.write(
        "rfcs/0003-holds.md",
        "# RFC 0003: Holds\n\n- Status: Draft\n",
    );
    st.write(
        "rfcs/README.md",
        "| # | Title | Status | Decision |\n|---|---|---|---|\n| 0001 | Loans | Accepted | \u{a7}1 |\n| 0002 | Both | Accepted | \u{a7}1, \u{a7}2 |\n| 0003 | Holds | Draft | - |\n",
    );
    let (code, shown) = terminal(st.path(), &["status"], &[]);
    let same = piped(st.path(), &["status"], &[]);
    assert_eq!(code, Some(0), "{shown}");
    assert!(
        shown.contains(&n1) && shown.contains(&n2),
        "missing NUMBER in status:\n{shown:?}"
    );
    assert_eq!(plain(&shown), same.out);
    assert!(
        same.out
            .contains("  RFC 0001  Accepted  \u{a7}1      Loans  built 2026-03-05\n"),
        "misaligned one-decision row in:\n{}",
        same.out
    );
    assert!(
        same.out
            .contains("  RFC 0002  Accepted  \u{a7}1, \u{a7}2  Both   not marked built\n"),
        "misaligned two-decision row in:\n{}",
        same.out
    );
    assert!(
        same.out.contains("  RFC 0003  Draft     -       Holds\n"),
        "misaligned - row in:\n{}",
        same.out
    );
}

#[test]
fn a_stopped_commit_shows_colour_only_in_a_real_terminal_and_makes_no_commit() {
    let t = Temp::new("commit-colour");
    let repo_dir = t.path().join("repo");
    let bin_dir = t.path().join("bin");
    fs::create_dir_all(&repo_dir).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();
    std::os::unix::fs::symlink(BIN, bin_dir.join("precedent")).unwrap();

    let git = find_tool("git");
    let git_str = git.to_str().unwrap();
    let run_git_setup = |args: &[&str]| {
        let status = Command::new(&git)
            .args(args)
            .current_dir(&repo_dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("HOME", repo_dir.join(".home"))
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    run_git_setup(&["init", "-qb", "main"]);
    t.write("repo/DECISIONS.md", DECISIONS);
    t.write("repo/src/bad.py", "REMINDER_DAYS = 2  # \u{a7}4\n");

    let init_ran = piped(&repo_dir, &["init", "--tracker", "none"], &[]);
    assert_eq!(init_ran.code, Some(0), "{}{}", init_ran.out, init_ran.err);
    run_git_setup(&["add", "-A"]);

    let commit_env = [
        ("GIT_AUTHOR_NAME", "Tester"),
        ("GIT_AUTHOR_EMAIL", "tester"),
        ("GIT_COMMITTER_NAME", "Tester"),
        ("GIT_COMMITTER_EMAIL", "tester"),
    ];
    let no_head = || {
        let out = Command::new(&git)
            .args(["rev-parse", "--verify", "HEAD"])
            .current_dir(&repo_dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(!out.status.success(), "a commit was made when check failed");
    };

    let commit_tty = |extra_env: &[(&str, &str)]| -> (Option<i32>, String) {
        let tools = pinned_tools();
        let path = std::env::join_paths([bin_dir.as_path(), tools.path()]).unwrap();
        let mut command = script_command_for(git_str, &["commit", "-m", "broken"]);
        clean(&mut command, &repo_dir, tools.path(), &commit_env);
        command.env("PATH", path).envs(extra_env.iter().copied());
        let out = ran(command.output().unwrap());
        (out.code, clean_pty_text(&out.out))
    };

    // 1. Terminal gets colour (including BAD on error and NUMBER on the number), and makes no commit.
    let (tty_code, tty_shown) = commit_tty(&[]);
    assert_ne!(tty_code, Some(0), "{tty_shown}");
    no_head();
    let n4 = painted_number("\u{a7}4");
    let bad_style = anstyle::AnsiColor::Red.on_default().bold();
    let painted_err = format!("{bad_style}error:{bad_style:#}");
    assert!(
        tty_shown.contains(&n4),
        "missing NUMBER in terminal commit failure:\n{tty_shown:?}"
    );
    assert!(
        tty_shown.contains(&painted_err),
        "missing error colour in terminal commit failure:\n{tty_shown:?}"
    );
    let words = plain(&tty_shown);
    assert!(
        words.contains("src/bad.py:1: error: \u{a7}4 is cited but DECISIONS.md has no entry 4.\n"),
        "{words}"
    );
    assert!(
        words.contains(
            "precedent: the commit was stopped. Fix what is listed above and commit again.\n"
        ),
        "{words}"
    );

    // 2. Pipe gets no colour, same words, no commit.
    let pipe_ran = {
        let tools = pinned_tools();
        let path = std::env::join_paths([bin_dir.as_path(), tools.path()]).unwrap();
        let mut command = Command::new(&git);
        command.args(["commit", "-m", "broken"]);
        clean(&mut command, &repo_dir, tools.path(), &commit_env);
        command.env("PATH", path);
        ran(command.output().unwrap())
    };
    assert_ne!(pipe_ran.code, Some(0), "{}{}", pipe_ran.out, pipe_ran.err);
    no_head();
    let pipe_both = pipe_ran.out + &pipe_ran.err;
    assert!(!pipe_both.contains('\u{1b}'), "{pipe_both:?}");
    assert_eq!(pipe_both, words);

    // 3. NO_COLOR in a terminal gets no colour, same words, no commit.
    let (nc_code, nc_shown) = commit_tty(&[("NO_COLOR", "1")]);
    assert_ne!(nc_code, Some(0), "{nc_shown}");
    no_head();
    assert!(!nc_shown.contains('\u{1b}'), "{nc_shown:?}");
    assert_eq!(nc_shown, words);

    // 4. TERM=dumb in a terminal gets no colour, same words, no commit.
    let (dumb_code, dumb_shown) = commit_tty(&[("TERM", "dumb")]);
    assert_ne!(dumb_code, Some(0), "{dumb_shown}");
    no_head();
    assert!(!dumb_shown.contains('\u{1b}'), "{dumb_shown:?}");
    assert_eq!(dumb_shown, words);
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
    assert_eq!(bare.code, Some(2));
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
    let t = repo("groups", 1);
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

    let nogit = Temp::new("groups-nogit");
    let err = piped(nogit.path(), &[], &[]).err;
    assert!(
        err.contains(
            "This isn't a git repo. Run git init, then precedent init at the top of the repo.\n"
        ),
        "{err}"
    );
}

#[test]
fn check_lists_findings_then_what_it_scanned_then_the_result() {
    let failing = piped(repo("layout-fail", 4).path(), &["check"], &[]);
    assert_eq!(failing.code, Some(1));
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
    assert_eq!(strict.code, Some(1));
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
    assert_eq!(ran.code, Some(0), "{}{}", ran.out, ran.err);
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

fn fresh_git_repo(tag: &str) -> (Temp, PathBuf, PathBuf) {
    let t = Temp::new(tag);
    let repo = t.path().join("repo");
    fs::create_dir_all(repo.join(".home/.claude")).unwrap();
    let stub = t.path().join("stub");
    fs::create_dir_all(&stub).unwrap();
    let git = Command::new("git")
        .args(["init", "-qb", "main"])
        .current_dir(&repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("HOME", repo.join(".home"))
        .status()
        .unwrap();
    assert!(git.success());
    t.write("repo/src/loans.py", "x = 1\n");
    t.write("repo/tests/test_loans.py", "x = 1\n");
    (t, repo, stub)
}

#[test]
fn real_terminal_guided_setup_handles_enter_c_n_and_ctrl_c() {
    // 1. Enter sets up repo, beads and skill.
    let (_t, repo, stub) = fresh_git_repo("pty-enter");
    let bd = stub.join("bd");
    fs::write(&bd, "#!/bin/sh\nmkdir .beads\n").unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
    let (code, signal, shown) =
        terminal_interactive(&repo, Some(&stub), &[("n to cancel: ", b"\n")]);
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert!(
        shown.contains('\u{1b}'),
        "expected colour in PTY: {shown:?}"
    );
    assert!(repo.join("precedent.toml").is_file(), "{shown}");
    assert!(repo.join("DECISIONS.md").is_file(), "{shown}");
    assert!(repo.join(".git/hooks/pre-commit").is_file(), "{shown}");
    assert!(repo.join(".beads").is_dir(), "{shown}");
    assert!(
        repo.join(".home/.claude/skills/precedent/SKILL.md")
            .is_file(),
        "{shown}"
    );

    // 2. `c` chooses: no beads, yes CI, yes skill.
    let (_t, repo, stub) = fresh_git_repo("pty-choose");
    let bd = stub.join("bd");
    fs::write(&bd, "#!/bin/sh\nmkdir .beads\n").unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("n to cancel: ", b"c\n"),
            ("Track open work with beads? [Y/n] ", b"n\n"),
            (
                "Add a GitHub Actions workflow that runs the check? [y/N] ",
                b"y\n",
            ),
            ("Install the skill for Claude Code? [Y/n] ", b"\n"),
        ],
    );
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert!(repo.join("precedent.toml").is_file(), "{shown}");
    assert!(!repo.join(".beads").exists(), "{shown}");
    assert!(
        repo.join(".github/workflows/precedent.yml").is_file(),
        "{shown}"
    );
    assert!(
        repo.join(".home/.claude/skills/precedent/SKILL.md")
            .is_file(),
        "{shown}"
    );

    // 3. `n` cancels without writing anything.
    let (_t, repo, stub) = fresh_git_repo("pty-leave");
    let (code, signal, shown) =
        terminal_interactive(&repo, Some(&stub), &[("n to cancel: ", b"n\n")]);
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert!(!repo.join("precedent.toml").exists(), "{shown}");
    assert!(!repo.join("DECISIONS.md").exists(), "{shown}");
    assert!(!repo.join(".home/.claude/skills").exists(), "{shown}");

    // 4. Ctrl-C at the prompt ends by signal and writes nothing.
    let (_t, repo, stub) = fresh_git_repo("pty-ctrlc");
    let (code, signal, shown) =
        terminal_interactive(&repo, Some(&stub), &[("n to cancel: ", b"\x03")]);
    assert!(
        matches!((code, signal), (Some(2 | 130), _) | (_, Some(2))),
        "unexpected Ctrl-C status ({code:?}, {signal:?}):\n{shown}"
    );
    assert!(!repo.join("precedent.toml").exists(), "{shown}");
    assert!(!repo.join("DECISIONS.md").exists(), "{shown}");
}

#[test]
fn ctrl_c_during_slow_brew_in_real_terminal_leaves_repo_whole_and_stops_brew() {
    let (t, repo, stub) = fresh_git_repo("pty-brew-ctrlc");
    let pid_file = t.path().join("brew.pid");
    struct Guard(PathBuf);
    impl Drop for Guard {
        fn drop(&mut self) {
            if let Ok(pid) = fs::read_to_string(&self.0) {
                let pid = pid.trim();
                if !pid.is_empty() {
                    let _ = Command::new("/bin/kill")
                        .args(["-KILL", pid])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
        }
    }
    let _guard = Guard(pid_file.clone());

    let brew = stub.join("brew");
    fs::write(
        &brew,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nprintf 'brew-running\\n'\ni=0\nwhile [ \"$i\" -lt 100 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone\n",
            pid_file.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();

    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("n to cancel: ", b"\n"),
            ("(brew install beads) [Y/n] ", b"\n"),
            ("brew-running", b"\x03"),
        ],
    );
    assert!(
        matches!((code, signal), (Some(2 | 130), _) | (_, Some(2))),
        "unexpected Ctrl-C status ({code:?}, {signal:?}):\n{shown}"
    );
    assert!(repo.join("precedent.toml").is_file(), "{shown}");
    assert!(repo.join("DECISIONS.md").is_file(), "{shown}");
    assert!(repo.join(".git/hooks/pre-commit").is_file(), "{shown}");
    assert!(
        repo.join(".home/.claude/skills/precedent/SKILL.md")
            .is_file(),
        "{shown}"
    );
    assert!(!repo.join(".beads").exists(), "{shown}");

    let pid = fs::read_to_string(&pid_file).expect("stand-in brew recorded its pid");
    let pid = pid.trim();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let alive = Command::new("/bin/kill")
            .args(["-0", pid])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        if !alive {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("stand-in brew pid {pid} is still running after Ctrl-C");
}

#[test]
fn typing_ahead_in_a_real_terminal_does_not_answer_the_brew_question() {
    // 1. Two Enters sent at once at the first prompt: the second Enter is dropped before the brew
    // question is printed, so setup waits at the brew question and a subsequent `n` leaves brew
    // untouched.
    let (t, repo, stub) = fresh_git_repo("pty-typeahead-at-prompt");
    let ran_brew = t.path().join("brew-ran");
    let brew = stub.join("brew");
    fs::write(
        &brew,
        format!("#!/bin/sh\necho ran > '{}'\nexit 0\n", ran_brew.display()),
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();

    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("n to cancel: ", b"\n\n"),
            ("(brew install beads) [Y/n] ", b"n\n"),
        ],
    );
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert!(
        !ran_brew.exists(),
        "type-ahead answered brew question:\n{shown}"
    );
    assert!(repo.join("precedent.toml").is_file(), "{shown}");
    assert!(!repo.join(".beads").exists(), "{shown}");

    // 2. Two Enters sent before anything is printed at all: both are dropped before the first
    // prompt, so setup still waits for an explicit answer at the first prompt and then at brew.
    let (t, repo, stub) = fresh_git_repo("pty-typeahead-early");
    let ran_brew = t.path().join("brew-ran");
    let brew = stub.join("brew");
    fs::write(
        &brew,
        format!("#!/bin/sh\necho ran > '{}'\nexit 0\n", ran_brew.display()),
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();

    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("", b"\n\n"),
            ("n to cancel: ", b"\n"),
            ("(brew install beads) [Y/n] ", b"n\n"),
        ],
    );
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert!(
        !ran_brew.exists(),
        "early type-ahead answered brew question:\n{shown}"
    );
    assert!(repo.join("precedent.toml").is_file(), "{shown}");

    // 3. A second Enter sent 100 ms after the first (a fast human double-press): the 500 ms pause
    // before the brew question catches and flushes it, so brew still waits for an explicit answer.
    let (t, repo, stub) = fresh_git_repo("pty-double-enter-100ms");
    let ran_brew = t.path().join("brew-ran");
    let brew = stub.join("brew");
    fs::write(
        &brew,
        format!("#!/bin/sh\necho ran > '{}'\nexit 0\n", ran_brew.display()),
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();

    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("n to cancel: ", b"\n"),
            (":sleep_ms:100", b"\n"),
            ("(brew install beads) [Y/n] ", b"n\n"),
        ],
    );
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert!(
        !ran_brew.exists(),
        "second Enter 100 ms later started brew:\n{shown}"
    );
    assert!(repo.join("precedent.toml").is_file(), "{shown}");
    assert!(!repo.join(".beads").exists(), "{shown}");
}

#[test]
fn real_terminal_checks_ci_dumb_term_piped_stdout_brew_args_and_brew_signal() {
    // 1. In a real PTY with `CI` set (non-empty or empty) or `TERM=dumb`, plain `precedent` in an
    // uninitialized repo exits 2 immediately without waiting and writes nothing.
    for (tag, env) in [
        ("pty-ci-true", &[("CI", "true")][..]),
        ("pty-ci-empty", &[("CI", "")][..]),
        ("pty-term-dumb", &[("TERM", "dumb")][..]),
    ] {
        let (_t, repo, stub) = fresh_git_repo(tag);
        let (code, signal, shown) =
            terminal_interactive_with(&repo, Some(&stub), env, script_command(&[]), &[]);
        assert_eq!((code, signal), (Some(2), None), "{tag}:\n{shown}");
        assert!(
            plain(&shown).contains("There is no terminal here to ask in, so nothing was written."),
            "{tag}:\n{shown}"
        );
        assert!(!repo.join("precedent.toml").exists(), "{tag}");
    }

    // 2. Real PTY on stdin and stderr, with stdout redirected to a file (not a terminal):
    // plain `precedent` exits 2 immediately without waiting and writes nothing.
    let (t, repo, stub) = fresh_git_repo("pty-piped-stdout");
    let out_file = t.path().join("stdout.txt");
    let sh = find_tool("sh");
    let wrap = script_command_for(
        sh.to_str().unwrap(),
        &[
            "-c",
            "exec \"$1\" > \"$2\"",
            "sh",
            BIN,
            out_file.to_str().unwrap(),
        ],
    );
    let (code, signal, shown) = terminal_interactive_with(&repo, Some(&stub), &[], wrap, &[]);
    assert_eq!((code, signal), (Some(2), None), "{shown}");
    assert!(
        plain(&shown).contains("There is no terminal here to ask in, so nothing was written."),
        "{shown}"
    );
    assert_eq!(fs::read_to_string(&out_file).unwrap(), "");
    assert!(!repo.join("precedent.toml").exists());

    // 3. Real PTY running `guide::run()` passes exact `install beads` arguments to `brew`.
    let (t, repo, stub) = fresh_git_repo("pty-brew-args");
    let calls = t.path().join("brew.calls");
    let bd = stub.join("bd");
    let brew = stub.join("brew");
    fs::write(
        &brew,
        format!(
            "#!/bin/sh\nprintf 'argc=%d 1=%s 2=%s 3=%s\\n' \"$#\" \"$1\" \"$2\" \"${{3-}}\" > '{}'\nprintf '#!/bin/sh\\nmkdir .beads\\n' > '{}'\n/bin/chmod +x '{}'\n",
            calls.display(),
            bd.display(),
            bd.display(),
        ),
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();

    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("n to cancel: ", b"\n"),
            ("(brew install beads) [Y/n] ", b"y\n"),
        ],
    );
    assert_eq!((code, signal), (Some(0), None), "{shown}");
    assert_eq!(
        fs::read_to_string(&calls).unwrap(),
        "argc=2 1=install 2=beads 3=\n"
    );
    assert!(
        plain(&shown).contains("Setting up beads, which takes a few seconds."),
        "{shown}"
    );
    assert!(repo.join(".beads").is_dir(), "{shown}");

    // 4. Real PTY where `brew` terminates itself by signal (`SIGTERM`): `precedent` propagates
    // the signal exit instead of returning exit code 1.
    let (_t, repo, stub) = fresh_git_repo("pty-brew-self-signal");
    let brew = stub.join("brew");
    fs::write(&brew, "#!/bin/sh\nkill -TERM $$\n").unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();

    let (code, signal, shown) = terminal_interactive(
        &repo,
        Some(&stub),
        &[
            ("n to cancel: ", b"\n"),
            ("(brew install beads) [Y/n] ", b"y\n"),
        ],
    );
    assert!(
        matches!((code, signal), (Some(15 | 143), _) | (_, Some(15))),
        "expected SIGTERM exit, got ({code:?}, {signal:?}):\n{shown}"
    );
    assert_ne!(code, Some(1), "{shown}");
    assert!(repo.join("precedent.toml").is_file(), "{shown}");
    assert!(!repo.join(".beads").exists(), "{shown}");
}
