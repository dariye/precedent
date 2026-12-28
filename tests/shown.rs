//! Text from a repo, such as names, titles and messages from git, is shown as text: it can't
//! drive a terminal or be read by CI as a command. Everything here is made up.

mod common;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::PermissionsExt;

/// A folder name that GitHub would read as a command at the start of a line.
const FOLDER: &str = "::error title=x::spoof";
/// The same after spaces, which GitHub takes off before it looks.
const SPACED: &str = "  ::error title=y::spoof";
/// A file name that ends a code fence and starts a line of its own.
const FILE: &str = "b\n```\n::warning::spoof.py";

fn cite(n: u32) -> String {
    format!("x = 1  # \u{a7}{n}\n")
}

fn repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.write(
        "precedent.toml",
        format!("decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\", \"{FOLDER}\", \"{SPACED}\"]\n"),
    );
    w.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan ##[error]length: **two ##[error]weeks**\n\nDecided 2025-01-15.\n",
    );
    w.write(
        "rfcs/0001-a.md",
        "# RFC 0001: ##[error]title \u{1b}[31m\u{202e}\u{2067}\n\n- Status: Draft\n",
    );
    w.write("rfcs/README.md", "| # | Title |\n|---|---|\n| 0001 | a |\n");
    w.write(&format!("{FOLDER}/a.py"), cite(1) + &cite(9));
    w.write(&format!("{SPACED}/a.py"), cite(9));
    w.write(&format!("src/{FILE}"), cite(1));
    w.write("src/c\u{1b}[31m\u{9b}.py", cite(1));
    w.write(":", cite(9));
    w
}

fn inert(ran: &Ran) {
    for text in [&ran.out, &ran.err] {
        for line in text.lines() {
            assert!(!line.trim_start().starts_with("::"), "{line:?}\n{text}");
            assert!(!line.contains("##["), "{line:?}\n{text}");
        }
        let raw = |c: char| {
            (c.is_control() && c != '\n')
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        };
        assert!(!text.chars().any(raw), "{text:?}");
    }
}

#[test]
fn check_shows_names_as_text() {
    let w = repo("shown-check");
    let ran = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!(ran.code, 1, "{}", ran.both());
    inert(&ran);
    // The names are still there to be read.
    assert!(ran.out.contains("title=x"), "{}", ran.out);
}

#[test]
fn impact_status_and_coverage_show_names_and_titles_as_text() {
    let w = repo("shown-impact");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["branch", "main"]);
    w.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan ##[error]length: **three ##[error]weeks**\n\nDecided 2025-01-15.\n",
    );
    for args in [
        &["impact"][..],
        &["impact", "1"],
        &["status"],
        &["coverage"],
    ] {
        let ran = w.precedent_in(&w.repo(), args);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.both());
        inert(&ran);
        // A name with a line break in it is still one line of the list.
        if args[0] == "impact" {
            assert!(ran.out.contains("src/b\\u{a}```\\u{a}::"), "{}", ran.out);
        }
    }
}

#[test]
fn init_shows_folder_names_as_text() {
    let w = World::new("shown-init");
    w.git_init();
    for folder in [FOLDER, SPACED, "a\u{1b}[31mb", "docs\n::x", "c\u{2066}d"] {
        w.write(&format!("{folder}/a.py"), "x = 1\n");
    }
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    inert(&ran);
}

// A tab is as much a part of a file's name as a letter is.
#[test]
fn a_listed_path_is_read_as_it_is_and_shown_as_text() {
    let w = World::new("shown-tab");
    w.write("precedent.toml", "decisions = \"a\\tb.md\"\n");
    w.write(
        "a\tb.md",
        "# Decisions\n\n## 1. A: **b**\n\nDecided 2025-01-15.\n",
    );
    let ran = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let ran = w.precedent_in(&w.repo(), &["status", "--json"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let facts: serde_json::Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(facts["paths"]["decisions"], "a\tb.md");
    let ran = w.precedent_in(&w.repo(), &["status"]);
    inert(&ran);
    assert!(ran.out.contains("a\\u{9}b.md"), "{}", ran.out);
}

#[test]
fn an_error_shows_what_the_repo_holds_as_text() {
    let w = World::new("shown-error");
    w.write(
        "precedent.toml",
        "decisions = \"D.md\"\nrules = \"/x\\u001b[31m##[error]\"\n",
    );
    let ran = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!(ran.code, 2, "{}", ran.both());
    inert(&ran);
    assert!(ran.err.contains("/x\\u{1b}[31m"), "{}", ran.err);
}

/// A terminal keeps the sequences a pipe would have taken out.
#[test]
fn a_terminal_is_shown_a_title_as_text() {
    let w = World::new("shown-terminal");
    w.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    w.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. A\u{1b}]0;mine\u{7}: **b**\n\nDecided 2025-01-15.\n",
    );
    let bin = env!("CARGO_BIN_EXE_precedent");
    let mut command = std::process::Command::new("script");
    if cfg!(target_os = "macos") {
        command.args(["-q", "/dev/null", bin, "coverage"]);
    } else {
        command.args(["-qec", &format!("'{bin}' coverage"), "/dev/null"]);
    }
    let out = command
        .current_dir(w.repo())
        .env("TERM", "xterm-256color")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let shown = String::from_utf8_lossy(&out.stdout);
    assert!(shown.contains("A\\u{1b}]0;mine\\u{7}"), "{shown:?}");
    assert!(!shown.contains("\u{1b}]0;"), "{shown:?}");
}

// Git's messages have several lines, and the one to paste starts with a tab.
#[test]
fn a_message_from_git_keeps_its_lines() {
    let w = World::new("shown-git");
    w.write("precedent.toml", "decisions = \"D.md\"\n");
    w.write(
        "D.md",
        "# Decisions\n\n## 1. A: **b**\n\nDecided 2025-01-15.\n",
    );
    let message = "fatal: detected dubious ownership in repository at '/x\u{1b}'\nTo add an exception for this directory, call:\n\n\tgit config --global --add safe.directory /x\n";
    fs::write(w.root.join("message"), message).unwrap();
    let git = w.root.join("stub/git");
    fs::write(
        &git,
        format!(
            "#!/bin/sh\ncat '{}' >&2\nexit 128\n",
            w.root.join("message").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = w.precedent_in(&w.repo(), &["impact"]);
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert!(
        ran.err
            .contains("call:\n\n\tgit config --global --add safe.directory /x\n"),
        "{:?}",
        ran.err
    );
    assert!(ran.err.contains("/x\\u{1b}'\n"), "{:?}", ran.err);
}
