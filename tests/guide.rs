//! Guided setup for plain `precedent` (§7, §14, §23, §24, §27).
//! Every repo, home folder, `bd` and `brew` here is isolated in a temporary folder.

mod common;

use common::under;
use common::world::{Ran, World};
use precedent::guide;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, Cursor};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **21 days**\n\nDecided 2026-03-04.\n";

fn new_repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git(&["init", "-q", "-b", "main"]);
    w.keep_still(&w.repo());
    w.write("src/loans.py", "x = 1\n");
    w.write("tests/test_loans.py", "x = 1\n");
    fs::create_dir_all(w.root.join("home/.claude")).unwrap();
    w
}

fn stub_bd(w: &World, script: &str) {
    let record = w.root.join("bd-calls").display().to_string();
    let bd = w.root.join("stub/bd");
    fs::write(
        &bd,
        format!("#!/bin/sh\necho \"bd $*\" >> '{record}'\n{script}\n"),
    )
    .unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
}

fn stub_brew(w: &World, script: &str) {
    let record = w.root.join("brew-calls").display().to_string();
    let brew = w.root.join("stub/brew");
    fs::write(
        &brew,
        format!(
            "#!/bin/sh\nprintf 'argc=%d 1=%s 2=%s\\n' \"$#\" \"$1\" \"$2\" >> '{record}'\n{script}\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
}

fn bd_calls(w: &World) -> String {
    fs::read_to_string(w.root.join("bd-calls")).unwrap_or_default()
}

fn brew_calls(w: &World) -> String {
    fs::read_to_string(w.root.join("brew-calls")).unwrap_or_default()
}

fn world_path(w: &World) -> std::ffi::OsString {
    std::env::join_paths(["stub", "bin", "tools"].map(|d| w.root.join(d))).unwrap()
}

fn run_guide_in(w: &World, cwd: &Path, input: &str, terminal: bool) -> (u8, String, String) {
    let mut reader = Cursor::new(input.as_bytes());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let home = w.root.join("home");
    let path = world_path(w);
    let code = guide::run_with(
        cwd,
        &mut reader,
        &mut out,
        &mut err,
        terminal,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn run_guide(w: &World, input: &str, terminal: bool) -> (u8, String, String) {
    run_guide_in(w, &w.repo(), input, terminal)
}

/// The rows marked `+`, `?` or `-` on the setup preview screen: `(mark, name, what)`.
fn preview_rows(screen: &str) -> Vec<(char, String, String)> {
    screen
        .lines()
        .skip_while(|l| !l.starts_with("Set up precedent in this repo?"))
        .skip(2)
        .take_while(|l| !l.is_empty())
        .map(|line| {
            let trimmed = line.trim_start();
            let mark = trimmed.chars().next().unwrap();
            let rest = trimmed[mark.len_utf8()..].trim_start();
            let (name, what) = rest.split_once("  ").expect("two-space gutter in row");
            (mark, name.trim().to_string(), what.trim().to_string())
        })
        .collect()
}

#[test]
fn is_terminal_requires_both_streams_non_dumb_term_and_no_ci() {
    let xterm = Some(OsStr::new("xterm-256color"));
    assert!(guide::is_terminal(true, true, xterm, None));
    assert!(guide::is_terminal(true, true, None, None));
    assert!(!guide::is_terminal(false, true, xterm, None));
    assert!(!guide::is_terminal(true, false, xterm, None));
    assert!(!guide::is_terminal(false, false, xterm, None));
    assert!(!guide::is_terminal(
        true,
        true,
        Some(OsStr::new("dumb")),
        None
    ));
    assert!(!guide::is_terminal(
        true,
        true,
        xterm,
        Some(OsStr::new("true"))
    ));
    assert!(!guide::is_terminal(
        true,
        true,
        xterm,
        Some(OsStr::new("1"))
    ));
    assert!(!guide::is_terminal(true, true, xterm, Some(OsStr::new(""))));
}

#[test]
fn without_a_terminal_plain_precedent_writes_nothing_never_waits_and_exits_2() {
    for has_bd in [false, true] {
        for has_brew in [false, true] {
            let w = new_repo(&format!("notty-{has_bd}-{has_brew}"));
            if has_bd {
                stub_bd(&w, "mkdir .beads");
            }
            if has_brew {
                stub_brew(&w, "exit 0");
            }
            let before = w.snapshot();

            // Subprocess with open stdin pipe and CI / dumb terminal variations.
            for extra_env in [&[][..], &[("CI", "true")][..], &[("TERM", "dumb")][..]] {
                let mut cmd = w.command("precedent", &w.repo());
                cmd.envs(extra_env.iter().copied())
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                let mut child = cmd.spawn().unwrap();
                let _held_stdin = child.stdin.take().unwrap();
                let deadline = Instant::now() + Duration::from_secs(10);
                while child.try_wait().unwrap().is_none() {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!("plain precedent waited without a terminal");
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                let out = child.wait_with_output().unwrap();
                let ran = Ran {
                    code: out.status.code().unwrap_or(-1),
                    out: String::from_utf8_lossy(&out.stdout).into_owned(),
                    err: String::from_utf8_lossy(&out.stderr).into_owned(),
                };
                assert_eq!(ran.code, 2, "{}", ran.both());
                assert_eq!(ran.out, "");
                assert!(
                    ran.err
                        .contains("precedent init doesn't install beads or the skill."),
                    "{}",
                    ran.err
                );
                assert!(
                    ran.err.contains("precedent init --tracker none"),
                    "{}",
                    ran.err
                );
                assert!(ran.err.contains("precedent init --ci"), "{}", ran.err);
                assert!(ran.err.contains("precedent skill install"), "{}", ran.err);
                assert!(
                    !ran.err.contains("press c to add it"),
                    "no-terminal screen must omit 'press c':\n{}",
                    ran.err
                );
                assert!(!ran.err.contains("precedent is set up"), "{}", ran.err);
                assert_eq!(w.snapshot(), before);
                assert_eq!(bd_calls(&w), "");
                assert_eq!(brew_calls(&w), "");
            }
        }
    }
}

#[test]
fn enter_yes_c_n_and_eof_follow_every_choice() {
    // `n`, `NO` and EOF leave without writing anything and exit 0.
    for (tag, input) in [("n", "n\n"), ("no", "NO\n"), ("eof", "")] {
        let w = new_repo(tag);
        stub_bd(&w, "mkdir .beads");
        let before = w.snapshot();
        let (code, out, err) = run_guide(&w, input, true);
        assert_eq!((code, err.as_str()), (0, ""), "{tag}: {out}");
        assert_eq!(w.snapshot(), before, "{tag}");
        assert_eq!(bd_calls(&w), "", "{tag}");
    }

    // EOF during `c` or at the brew question also leaves without writing anything and exits 0.
    let w = new_repo("eof-c");
    stub_bd(&w, "mkdir .beads");
    let before = w.snapshot();
    let (code, _, err) = run_guide(&w, "c\ny\n", true);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(w.snapshot(), before);

    let w = new_repo("eof-brew");
    stub_brew(&w, "exit 0");
    let before = w.snapshot();
    let (code, _, err) = run_guide(&w, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(w.snapshot(), before);

    // Enter and `yes` set up every `+` row, announce `bd` before it starts, and leave CI out.
    for (tag, input) in [("enter", "\n"), ("yes", "YES\n")] {
        let w = new_repo(tag);
        stub_bd(&w, "mkdir .beads");
        let (code, out, err) = run_guide(&w, input, true);
        assert_eq!((code, err.as_str()), (0, ""), "{tag}: {out}");
        let starting = "Setting up beads, which takes a few seconds. If you stop it, delete .beads, then run precedent init --tracker beads and precedent skill install.";
        let ran_line = "Ran precedent init, then precedent skill install.";
        assert!(
            out.find(starting).expect("pre-bd line") < out.find(ran_line).expect("ran line"),
            "{out}"
        );
        assert!(w.has("precedent.toml") && w.has("DECISIONS.md"));
        assert!(w.has(".git/hooks/pre-commit") && w.has(".beads"));
        assert!(!w.has(".github/workflows/precedent.yml"));
        assert!(
            w.root
                .join("home/.claude/skills/precedent/SKILL.md")
                .is_file()
        );
    }

    // `c` with empty answers uses defaults: beads=yes, CI=no, skill=yes.
    let w = new_repo("c-defaults");
    stub_bd(&w, "mkdir .beads");
    let (code, out, err) = run_guide(&w, "C\n\n\n\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(w.has(".beads") && !w.has(".github/workflows/precedent.yml"));
    assert!(
        w.root
            .join("home/.claude/skills/precedent/SKILL.md")
            .is_file()
    );

    // `c` flipping all three defaults: beads=no, CI=yes, skill=no.
    let w = new_repo("c-flipped");
    stub_bd(&w, "mkdir .beads");
    let (code, out, err) = run_guide(&w, "c\nNo\nYes\nn\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains("Ran precedent init --tracker none --ci."),
        "{out}"
    );
    assert!(!w.has(".beads"));
    assert!(w.has(".github/workflows/precedent.yml"));
    assert!(!w.root.join("home/.claude/skills/precedent").exists());
    assert!(
        out.contains("Commit precedent.toml, DECISIONS.md and .github/workflows/precedent.yml."),
        "{out}"
    );
    assert!(
            out.contains(
                "Write your first decision: https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it"
            ),
            "{out}"
        );
    assert!(
            out.contains(
                "Other agents, GitHub checks and more: https://github.com/dariye/precedent/blob/main/docs/setup.md"
            ),
            "{out}"
        );

    // `c` saying `n` to CI omits the workflow commit step from Next.
    let w = new_repo("c-no-ci");
    stub_bd(&w, "mkdir .beads");
    let (code, out, _) = run_guide(&w, "c\ny\nn\ny\n", true);
    assert_eq!(code, 0);
    assert!(!out.contains("precedent.yml"), "{out}");

    // `c` choosing beads and CI names `--ci` in the pre-bd stop step (with and without the skill).
    for (tag, answer, expected_cmd) in [
        (
            "c-beads-ci-skill",
            "c\ny\ny\ny\n",
            "precedent init --tracker beads --ci and precedent skill install.",
        ),
        (
            "c-beads-ci-noskill",
            "c\ny\ny\nn\n",
            "precedent init --tracker beads --ci.",
        ),
    ] {
        let w = new_repo(tag);
        stub_bd(&w, "mkdir .beads");
        let (code, out, err) = run_guide(&w, answer, true);
        assert_eq!((code, err.as_str()), (0, ""), "{tag}: {out}");
        assert!(
            out.contains(&format!(
                "Setting up beads, which takes a few seconds. If you stop it, delete .beads, then run {expected_cmd}"
            )),
            "{tag}: {out}"
        );
    }
}

#[test]
fn c_is_not_offered_when_no_optional_choice_applies() {
    let w = new_repo("no-choices");
    // No `bd` and no `brew`, no `~/.claude`, and CI already present.
    fs::remove_dir_all(w.root.join("home/.claude")).unwrap();
    w.write(".github/workflows/ci.yml", "run: precedent check\n");
    let before = w.snapshot();

    // Prompt omits `c to choose`, and typing `c` three times is rejected as unrecognized.
    let (code, out, err) = run_guide(&w, "c\nc\nc\n", true);
    assert_eq!(code, 2);
    assert!(out.contains("Enter to set up, n to cancel: "), "{out}");
    assert!(!out.contains("c to choose"), "{out}");
    assert!(!out.contains("press c to add it"), "{out}");
    assert!(err.contains("didn't understand three answers"), "{err}");
    assert!(!out.contains("precedent is set up"), "{out}");
    assert_eq!(w.snapshot(), before);
}

#[test]
fn three_unrecognized_answers_stop_with_exit_2_and_two_still_recover() {
    // Two bad answers then Enter succeeds.
    let w = new_repo("recover");
    stub_bd(&w, "mkdir .beads");
    let (code, _, err) = run_guide(&w, "maybe\nlater\n\n", true);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(w.has("precedent.toml"));

    // Three bad answers at first prompt, under `c`, or at brew question stops with 2.
    for (tag, with_brew, input) in [
        ("bad-first", false, "one\ntwo\nthree\n"),
        ("bad-sub", false, "c\none\ntwo\nthree\n"),
        ("bad-brew", true, "\none\ntwo\nthree\n"),
    ] {
        let w = new_repo(tag);
        if with_brew {
            stub_brew(&w, "exit 0");
        } else {
            stub_bd(&w, "mkdir .beads");
        }
        let before = w.snapshot();
        let (code, _, err) = run_guide(&w, input, true);
        assert_eq!(code, 2, "{tag}");
        assert!(
            err.contains("didn't understand three answers"),
            "{tag}: {err}"
        );
        assert_eq!(w.snapshot(), before, "{tag}");
    }

    // Invalid UTF-8 on standard input stops with exit 2 and says that nothing was written.
    let w = new_repo("bad-utf8");
    stub_bd(&w, "mkdir .beads");
    let before = w.snapshot();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let home = w.root.join("home");
    let path = world_path(&w);
    let code = guide::run_with(
        &w.repo(),
        &mut Cursor::new(&b"\xff\n"[..]),
        &mut out,
        &mut err,
        true,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    let err_text = String::from_utf8(err).unwrap();
    assert_eq!(code, 2, "{err_text}");
    assert!(
        err_text.contains("couldn't read your answer")
            && err_text.contains("so nothing was written."),
        "{err_text}"
    );
    assert_eq!(w.snapshot(), before);
}

#[test]
fn preview_rows_match_what_is_written_across_repo_shapes() {
    // 1. Empty repo.
    let empty = World::new("shape-empty");
    empty.git(&["init", "-q", "-b", "main"]);
    empty.keep_still(&empty.repo());
    fs::create_dir_all(empty.root.join("home/.claude")).unwrap();
    let (code, out, err) = run_guide(&empty, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let rows = preview_rows(&out);
    assert_eq!(
        rows[0],
        (
            '+',
            "precedent.toml".to_string(),
            "your settings".to_string()
        )
    );
    assert_eq!(
        rows[1],
        (
            '+',
            "DECISIONS.md".to_string(),
            "where your decisions go".to_string()
        )
    );
    assert!(
        rows.contains(&(
            '-',
            "beads".to_string(),
            "not installed: https://github.com/gastownhall/beads".to_string()
        )),
        "{rows:?}"
    );
    assert!(
        rows.contains(&(
            '-',
            "GitHub check".to_string(),
            "off, press c to add it".to_string()
        )),
        "{rows:?}"
    );
    assert!(!out.contains("Not found\n"), "{out}");
    assert!(
        out.contains("No code folder found yet; add one to precedent.toml when you have it."),
        "{out}"
    );
    assert!(out.contains("\nprecedent is set up.\n"), "{out}");
    assert!(empty.has("precedent.toml") && empty.has("DECISIONS.md"));

    // 1b. Beads row marks and `precedent.toml` layout summary: `?` with brew, `+` with bd.
    let with_brew = new_repo("shape-with-brew");
    stub_brew(&with_brew, "exit 99");
    let (_, out_brew, _) = run_guide(&with_brew, "n\n", true);
    assert!(
        preview_rows(&out_brew).contains(&(
            '+',
            "precedent.toml".to_string(),
            "your settings (checks src, tests in tests)".to_string()
        )),
        "{:?}",
        preview_rows(&out_brew)
    );
    assert!(
        preview_rows(&out_brew).contains(&(
            '?',
            "beads".to_string(),
            "a to-do list for your agents (not installed yet)".to_string()
        )),
        "{:?}",
        preview_rows(&out_brew)
    );
    for line in out_brew.lines().take_while(|l| !l.starts_with("Enter to")) {
        assert!(line.chars().count() < 80, "line >= 80 cols: {line:?}");
    }
    let with_bd = new_repo("shape-with-bd");
    stub_bd(&with_bd, "mkdir .beads");
    let (_, out_bd, _) = run_guide(&with_bd, "n\n", true);
    assert!(
        preview_rows(&out_bd).contains(&(
            '+',
            "beads".to_string(),
            "a to-do list for your agents".to_string()
        )),
        "{:?}",
        preview_rows(&out_bd)
    );
    for line in out_bd.lines().take_while(|l| !l.starts_with("Enter to")) {
        assert!(line.chars().count() < 80, "line >= 80 cols: {line:?}");
    }

    // 2. Existing DECISIONS.md and existing shell hook (appended, not replaced).
    let own_hook = new_repo("shape-own-hook");
    own_hook.write("DECISIONS.md", DECISIONS);
    own_hook.write(".git/hooks/pre-commit", "#!/bin/sh\necho keep-me\n");
    fs::set_permissions(
        own_hook.repo().join(".git/hooks/pre-commit"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let (code, out, err) = run_guide(&own_hook, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let rows = preview_rows(&out);
    assert!(
        rows.contains(&(
            '-',
            "DECISIONS.md".to_string(),
            "already here, left as it is".to_string()
        )),
        "{rows:?}"
    );
    assert!(
        rows.contains(&(
            '+',
            ".git/hooks/pre-commit".to_string(),
            "adds precedent check to your hook".to_string()
        )),
        "{rows:?}"
    );
    assert_eq!(own_hook.read("DECISIONS.md"), DECISIONS);
    assert!(
        out.contains("Open Claude Code and type /precedent to write a decision."),
        "{out}"
    );
    assert!(!out.contains("your first decision"), "{out}");
    let hook_text = own_hook.read(".git/hooks/pre-commit");
    assert!(
        hook_text.contains("precedent check") && hook_text.ends_with("echo keep-me\n"),
        "{hook_text}"
    );

    // 3. Non-shell hook (left alone, `-`).
    let py_hook = new_repo("shape-py-hook");
    py_hook.write(
        ".git/hooks/pre-commit",
        "#!/usr/bin/env python3\nprint(1)\n",
    );
    fs::set_permissions(
        py_hook.repo().join(".git/hooks/pre-commit"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let (code, out, _) = run_guide(&py_hook, "\n", true);
    assert_eq!(code, 0);
    let rows = preview_rows(&out);
    assert!(
        rows.contains(&(
            '-',
            ".git/hooks/pre-commit".to_string(),
            "left alone, not a shell script".to_string()
        )),
        "{rows:?}"
    );
    assert_eq!(
        py_hook.read(".git/hooks/pre-commit"),
        "#!/usr/bin/env python3\nprint(1)\n"
    );
    assert!(
        out.contains("\nprecedent is set up, but commits aren't checked yet.\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "  1. Make .git/hooks/pre-commit run precedent check and stop the commit if that fails.\n"
        ),
        "{out}"
    );

    // 4. Husky repo (left alone, `-`).
    let husky = new_repo("shape-husky");
    husky.write(".husky/_/h", "#!/usr/bin/env sh\n");
    husky.write(".husky/pre-commit", "npm test\n");
    husky.git(&["config", "core.hooksPath", ".husky/_"]);
    let (code, out, _) = run_guide(&husky, "\n", true);
    assert_eq!(code, 0);
    let rows = preview_rows(&out);
    assert!(
        rows.contains(&(
            '-',
            ".husky/pre-commit".to_string(),
            "left alone, husky rewrites its hooks".to_string()
        )),
        "{rows:?}"
    );
    assert_eq!(husky.read(".husky/pre-commit"), "npm test\n");
    assert!(
        out.contains("\nprecedent is set up, but commits aren't checked yet.\n"),
        "{out}"
    );
    assert!(
        out.contains("  1. Add the lines above to .husky/pre-commit.\n"),
        "{out}"
    );

    // 5. Worktree (beads row says beads lives in the main checkout, `-`).
    let wt = new_repo("shape-worktree");
    stub_bd(&wt, "mkdir .beads");
    wt.git(&["add", "-A"]);
    wt.git(&["commit", "-q", "-m", "start"]);
    wt.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let tree = wt.root.join("tree");
    let (code, out, err) = run_guide_in(&wt, &tree, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let rows = preview_rows(&out);
    assert!(
        rows.contains(&(
            '-',
            "beads".to_string(),
            "left out, beads lives in the main checkout".to_string()
        )),
        "{rows:?}"
    );
    assert!(tree.join("precedent.toml").is_file());
    assert!(!tree.join(".beads").exists() && !wt.has(".beads"));
    assert_eq!(bd_calls(&wt), "");

    // 6. Bare repo's worktree (`-`, no main checkout).
    let bare_w = new_repo("shape-bare-wt");
    stub_bd(&bare_w, "mkdir .beads");
    bare_w.git(&["add", "-A"]);
    bare_w.git(&["commit", "-q", "-m", "start"]);
    bare_w.git(&["clone", "-q", "--bare", ".", "../bare.git"]);
    let bare = bare_w.root.join("bare.git");
    bare_w.git_in(&bare, &["worktree", "add", "-q", "../tree", "-b", "work"]);
    let bare_tree = bare_w.root.join("tree");
    let (code, out, err) = run_guide_in(&bare_w, &bare_tree, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let rows = preview_rows(&out);
    assert!(
        rows.contains(&(
            '-',
            "beads".to_string(),
            "left out, this repo has no main checkout".to_string()
        )),
        "{rows:?}"
    );
    assert!(bare_tree.join("precedent.toml").is_file());

    // 7. Subfolder, no git, bare repo, and already-set-up repo: command list on stderr, exit 2.
    let sub_w = new_repo("shape-sub");
    let sub = sub_w.repo().join("src");
    let (code, out, err) = run_guide_in(&sub_w, &sub, "\n", true);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(
        err.contains(&format!(
            "This is a subfolder of a git repo. Run precedent init at its top, {}.",
            sub_w.repo().display()
        )),
        "{err}"
    );

    let nogit = World::new("shape-nogit");
    let (code, out, err) = run_guide(&nogit, "\n", true);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(
        err.contains(
            "This isn't a git repo. Run git init, then precedent init at the top of the repo."
        ),
        "{err}"
    );

    let (code, out, err) = run_guide_in(&bare_w, &bare, "\n", true);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(
        err.contains(
            "There are no working files here. Run precedent init at the top of a checkout."
        ),
        "{err}"
    );

    // Already set up (`empty` now has `precedent.toml`).
    let (code, out, err) = run_guide(&empty, "\n", true);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("While you work\n"), "{err}");
    assert!(!err.contains("Set up precedent in this repo?"), "{err}");
}

#[test]
fn skill_row_appears_only_when_claude_folder_is_present_and_free() {
    // 1. No HOME or invalid HOME.
    let w = new_repo("skill-nohome");
    let path = world_path(&w);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = guide::run_with(
        &w.repo(),
        &mut Cursor::new(&b"n\n"[..]),
        &mut out,
        &mut err,
        true,
        None,
        Some(path.as_os_str()),
    );
    assert_eq!(code, 0);
    let shown = String::from_utf8(out).unwrap();
    assert!(!shown.contains("Claude Code skill"), "{shown}");

    // 2. HOME exists, no `.claude`.
    let w = new_repo("skill-noclaude");
    fs::remove_dir_all(w.root.join("home/.claude")).unwrap();
    let (_, shown, _) = run_guide(&w, "n\n", true);
    assert!(!shown.contains("Claude Code skill"), "{shown}");

    // 3. `~/.claude` exists and is free -> `+ Claude Code skill`.
    let w = new_repo("skill-free");
    let (_, shown, _) = run_guide(&w, "n\n", true);
    assert!(
        preview_rows(&shown).contains(&(
            '+',
            "Claude Code skill".to_string(),
            "helps Claude write and follow decisions".to_string()
        )),
        "{shown}"
    );

    // 4. Broken symlink at `~/.claude/skills/precedent` -> no skill row, untouched after Enter,
    // and `Next` uses the no-skill step rather than telling the user to type `/precedent`.
    let w = new_repo("skill-broken-link");
    fs::create_dir_all(w.root.join("home/.claude/skills")).unwrap();
    symlink(
        w.root.join("nowhere"),
        w.root.join("home/.claude/skills/precedent"),
    )
    .unwrap();
    let (code, shown, err) = run_guide(&w, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{shown}");
    assert!(!shown.contains("+ Claude Code skill"), "{shown}");
    assert!(!shown.contains("type /precedent"), "{shown}");
    assert!(
        shown.contains(
            "Write your first decision: https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it"
        ),
        "{shown}"
    );
    assert!(
        fs::symlink_metadata(w.root.join("home/.claude/skills/precedent"))
            .unwrap()
            .file_type()
            .is_symlink()
    );

    // 5. Working installed skill (`SKILL.md` exists) -> no skill row, and `Next` still says `/precedent`.
    let w = new_repo("skill-present");
    fs::create_dir_all(w.root.join("home/.claude/skills/precedent")).unwrap();
    fs::write(
        w.root.join("home/.claude/skills/precedent/SKILL.md"),
        "skill\n",
    )
    .unwrap();
    let (code, shown, err) = run_guide(&w, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{shown}");
    assert!(!shown.contains("+ Claude Code skill"), "{shown}");
    assert!(
        shown.contains("Open Claude Code and type /precedent to write your first decision."),
        "{shown}"
    );
}

#[test]
fn control_characters_and_ci_commands_in_folder_names_are_escaped_on_the_screen() {
    let w = World::new("shown-guide");
    w.git(&["init", "-q", "-b", "main"]);
    w.keep_still(&w.repo());
    for folder in ["::error::spoof", "a\u{1b}[31mb", "c##[error]d"] {
        w.write(&format!("{folder}/a.py"), "x = 1\n");
    }
    let (_, out, _) = run_guide(&w, "n\n", true);
    for line in out.lines() {
        assert!(!line.trim_start().starts_with("::"), "{line:?}\n{out}");
        assert!(!line.contains("##["), "{line:?}\n{out}");
    }
    assert!(!out.chars().any(|c| c.is_control() && c != '\n'), "{out:?}");
    assert!(out.contains("a\\u{1b}[31mb"), "{out}");
}

#[test]
fn brew_runs_last_only_after_yes_with_exact_args_and_no_leaves_beads_out() {
    // 1. Saying `n` to the brew question exits 0, runs no brew, and prints the two commands.
    let w = new_repo("brew-declined");
    stub_brew(&w, "exit 99");
    let (code, out, err) = run_guide(&w, "\nn\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(brew_calls(&w), "");
    assert!(w.has("precedent.toml") && !w.has(".beads"));
    assert!(
        out.contains(
            "Beads was left out. To add it later, run brew install beads, then precedent init --tracker beads."
        ),
        "{out}"
    );

    // 2. Saying yes (default Enter) sets up repo + skill first, prints pre-brew line, runs
    // `brew install beads`, then runs `bd init`.
    let w = new_repo("brew-yes");
    let bd_target = w.root.join("stub/bd");
    let check_order = w.root.join("brew-saw-repo");
    stub_brew(
        &w,
        &format!(
            "[ -f precedent.toml ] && [ -f DECISIONS.md ] && [ -f .git/hooks/pre-commit ] && [ -f '{}' ] && echo ready > '{}'\nprintf '#!/bin/sh\\nmkdir .beads\\n' > '{}'\n/bin/chmod +x '{}'\n",
            w.root
                .join("home/.claude/skills/precedent/SKILL.md")
                .display(),
            check_order.display(),
            bd_target.display(),
            bd_target.display(),
        ),
    );
    let (code, out, err) = run_guide(&w, "\n\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}\nERR:\n{err}");
    assert_eq!(brew_calls(&w), "argc=2 1=install 2=beads\n");
    assert!(
        check_order.is_file(),
        "repo and skill were not written before brew started"
    );
    assert!(w.has(".beads"), "{out}");
    let pre_brew = "The repo is set up. Now installing beads. If this stops, run brew install beads, then precedent init --tracker beads.";
    let pre_bd = "Setting up beads, which takes a few seconds. If you stop it, delete .beads, then run precedent init --tracker beads.";
    let beads_wrote = "✓ .beads  sets up beads, for your tasks";
    let ending = "\nprecedent is set up.\n";
    assert!(
        out.find(pre_brew).expect("pre-brew line") < out.find(pre_bd).expect("pre-bd line")
            && out.find(pre_bd).unwrap() < out.find(beads_wrote).expect("beads wrote")
            && out.find(beads_wrote).unwrap() < out.find(ending).expect("ending last"),
        "{out}"
    );

    // Under `c`, the brew question replaces the beads question, so it is asked once.
    let w = new_repo("brew-under-c");
    stub_brew(&w, "exit 99");
    let (code, out, err) = run_guide(&w, "c\nn\nn\ny\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(
        out.matches("Beads isn't installed yet. Install it with Homebrew?")
            .count(),
        1,
        "brew question asked more than once:\n{out}"
    );
    assert!(!out.contains("for all your repos"), "{out}");
    assert!(!out.contains("Track open work with beads?"), "{out}");
    assert_eq!(brew_calls(&w), "");
}

#[test]
fn step_failures_follow_the_plan_and_exit_code_table() {
    // 1. Repo files can't be written (2) -> stops before bd, skill and brew.
    let w = new_repo("fail-write");
    stub_bd(&w, "mkdir .beads");
    fs::set_permissions(w.repo(), fs::Permissions::from_mode(0o555)).unwrap();
    let (code, out, err) = run_guide(&w, "\n", true);
    fs::set_permissions(w.repo(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 2);
    assert!(err.contains("couldn't write DECISIONS.md"), "{err}");
    assert!(!out.contains("precedent is set up"), "{out}");
    assert_eq!(bd_calls(&w), "");
    assert!(!w.root.join("home/.claude/skills").exists());

    // 2. `bd` was there and failed (1) -> skill is still installed, result is 1, Next starts with fix.
    let w = new_repo("fail-bd");
    stub_bd(&w, "echo 'Error: corrupt store' >&2\nexit 1");
    let (code, out, err) = run_guide(&w, "\n", true);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(
        err.contains("Error: corrupt store\nBeads wasn't set up."),
        "{err}"
    );
    assert!(
        out.contains("\nprecedent is set up.\n\nNext\n  1. Run precedent init --tracker beads to try again.\n"),
        "{out}"
    );
    assert!(
        w.root
            .join("home/.claude/skills/precedent/SKILL.md")
            .is_file()
    );
    assert!(
        under(&out, "Wrote")
            .contains(&"✓ ~/.claude/skills/precedent the skill, for Claude Code".to_string()),
        "{out}"
    );

    // 3. Skill failed (2) -> brew is NOT run, and stderr says repo is set up and beads wasn't added.
    let w = new_repo("fail-skill-before-brew");
    stub_brew(&w, "exit 0");
    let claude = w.root.join("home/.claude");
    // Lock `.claude` after the initial look, via a custom BufRead that locks it when answering!
    struct LockOnRead<'a> {
        inner: Cursor<&'a [u8]>,
        lock_dir: std::path::PathBuf,
        reads: usize,
    }
    impl Read for LockOnRead<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.inner.read(buf)
        }
    }
    use std::io::Read;
    impl BufRead for LockOnRead<'_> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.inner.fill_buf()
        }
        fn consume(&mut self, amt: usize) {
            self.inner.consume(amt);
            self.reads += 1;
            if self.reads == 2 {
                // Lock `.claude` to read+execute only: `skill::look` still sees `NothingThere`,
                // and `skill::install` fails with permission denied when creating `skills`!
                fs::set_permissions(&self.lock_dir, fs::Permissions::from_mode(0o555)).unwrap();
            }
        }
    }
    let mut reader = LockOnRead {
        inner: Cursor::new(&b"\n\n"[..]),
        lock_dir: claude.clone(),
        reads: 0,
    };
    let mut out = Vec::new();
    let mut err = Vec::new();
    let home = w.root.join("home");
    let path = world_path(&w);
    let code = guide::run_with(
        &w.repo(),
        &mut reader,
        &mut out,
        &mut err,
        true,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let out_text = String::from_utf8(out).unwrap();
    let err_text = String::from_utf8(err).unwrap();
    assert_eq!(code, 2, "{err_text}");
    assert!(w.has("precedent.toml"));
    assert_eq!(brew_calls(&w), "");
    assert!(
        out_text.contains(
            "\nprecedent is set up.\n\nNext\n  1. Fix that, then run precedent skill install.\n  2. Run brew install beads, then precedent init --tracker beads.\n  3. Check that precedent.toml looks right.\n"
        ),
        "{out_text}"
    );

    // 3b. Skill failed alone (beads already set up) -> exit 2, normal ending with only the skill fix
    // step first.
    let w = new_repo("fail-skill-only");
    stub_bd(&w, "mkdir .beads");
    let claude = w.root.join("home/.claude");
    let mut reader = LockOnRead {
        inner: Cursor::new(&b"\n"[..]),
        lock_dir: claude.clone(),
        reads: 1,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let home = w.root.join("home");
    let path = world_path(&w);
    let code = guide::run_with(
        &w.repo(),
        &mut reader,
        &mut out,
        &mut err,
        true,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let out_text = String::from_utf8(out).unwrap();
    let err_text = String::from_utf8(err).unwrap();
    assert_eq!(code, 2, "{err_text}");
    assert!(
        out_text.contains(
            "\nprecedent is set up.\n\nNext\n  1. Fix that, then run precedent skill install.\n  2. Check that precedent.toml looks right.\n"
        ),
        "{out_text}"
    );

    // 3c. Skill failed AND `bd` failed -> exit 2, stderr does NOT claim "Everything else was.", and
    // Next lists the skill fix first and the beads retry step second.
    let w = new_repo("fail-skill-and-bd");
    stub_bd(&w, "mkdir .beads\necho 'Error: disk full' >&2\nexit 1");
    let claude = w.root.join("home/.claude");
    let mut reader = LockOnRead {
        inner: Cursor::new(&b"\n"[..]),
        lock_dir: claude.clone(),
        reads: 1,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let home = w.root.join("home");
    let path = world_path(&w);
    let code = guide::run_with(
        &w.repo(),
        &mut reader,
        &mut out,
        &mut err,
        true,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let out_text = String::from_utf8(out).unwrap();
    let err_text = String::from_utf8(err).unwrap();
    assert_eq!(code, 2, "{err_text}");
    assert!(!err_text.contains("Everything else was."), "{err_text}");
    assert!(
        out_text.contains(
            "\nprecedent is set up.\n\nNext\n  1. Fix that, then run precedent skill install.\n  2. Delete .beads, then run precedent init --tracker beads.\n"
        ),
        "{out_text}"
    );

    // 3d. Hook failed (`.git/hooks` read-only), both without and with the skill wanted -> exit 2,
    // empty line before `Wrote`, no `precedent is set up.`, and Next gives `precedent init` (plus
    // `precedent skill install` when the skill was wanted).
    for (tag, with_skill) in [("fail-hook-noskill", false), ("fail-hook-skill", true)] {
        let w = new_repo(tag);
        stub_bd(&w, "mkdir .beads");
        if !with_skill {
            fs::remove_dir_all(w.root.join("home/.claude")).unwrap();
        }
        let hooks = w.repo().join(".git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(&hooks, fs::Permissions::from_mode(0o555)).unwrap();
        let (code, out_text, err_text) = run_guide(&w, "\n", true);
        fs::set_permissions(&hooks, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(code, 2, "{tag}: {out_text}\n{err_text}");
        assert!(err_text.contains("couldn't write"), "{tag}: {err_text}");
        assert!(
            out_text.contains("\n\nWrote\n"),
            "missing blank line before Wrote in {tag}:\n{out_text}"
        );
        assert!(
            !out_text.contains("precedent is set up"),
            "{tag}: {out_text}"
        );
        assert!(
            out_text.contains(
                "\nNext\n  1. Fix that, then run precedent init. It adds what is missing.\n"
            ),
            "{tag}: {out_text}"
        );
        assert_eq!(
            out_text.contains("  2. Run precedent skill install.\n"),
            with_skill,
            "{tag}: {out_text}"
        );
    }

    // 3e. Hook or workflow failed AND `bd` failed too -> exit 2, Next includes the beads retry
    // step after `precedent init` (or `precedent init --ci`) and any skill step, and running those
    // steps after fixing the folder and `bd` restores everything.
    for (tag, with_skill, unfinished, fail_workflow) in [
        ("fail-hook-bd-noskill", false, false, false),
        ("fail-hook-bd-skill", true, false, false),
        ("fail-hook-bd-unfinished", true, true, false),
        ("fail-ci-bd-skill", true, false, true),
    ] {
        let w = new_repo(tag);
        let bd_body = if unfinished {
            "mkdir .beads\necho 'Error: disk full' >&2\nexit 1"
        } else {
            "echo 'Error: corrupt store' >&2\nexit 1"
        };
        stub_bd(&w, bd_body);
        if !with_skill {
            fs::remove_dir_all(w.root.join("home/.claude")).unwrap();
        }
        let locked = if fail_workflow {
            let gh = w.repo().join(".github");
            fs::create_dir_all(&gh).unwrap();
            fs::set_permissions(&gh, fs::Permissions::from_mode(0o555)).unwrap();
            gh
        } else {
            let hooks = w.repo().join(".git/hooks");
            fs::create_dir_all(&hooks).unwrap();
            fs::write(hooks.join("pre-commit"), "#!/bin/sh\n").unwrap();
            fs::set_permissions(&hooks, fs::Permissions::from_mode(0o555)).unwrap();
            hooks
        };
        let input = if fail_workflow { "c\ny\ny\ny\n" } else { "\n" };
        let (code, out_text, err_text) = run_guide(&w, input, true);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(code, 2, "{tag}: {out_text}\n{err_text}");
        assert!(
            err_text.contains("Beads wasn't set up."),
            "{tag}: {err_text}"
        );
        assert!(
            !err_text.contains("Everything else was."),
            "{tag}: {err_text}"
        );
        assert!(
            !out_text.contains("precedent is set up"),
            "{tag}: {out_text}"
        );
        let expected_init = if fail_workflow {
            "precedent init --ci"
        } else {
            "precedent init"
        };
        let expected_bd = if unfinished {
            "Delete .beads, then run precedent init --tracker beads."
        } else {
            "Run precedent init --tracker beads to try again."
        };
        let expected_next = if with_skill {
            format!(
                "\nNext\n  1. Fix that, then run {expected_init}. It adds what is missing.\n  2. Run precedent skill install.\n  3. {expected_bd}\n"
            )
        } else {
            format!(
                "\nNext\n  1. Fix that, then run {expected_init}. It adds what is missing.\n  2. {expected_bd}\n"
            )
        };
        assert!(
            out_text.contains(&expected_next),
            "{tag} missing expected Next:\n{expected_next}\nin:\n{out_text}"
        );

        // Following the printed steps restores the hook/workflow, the skill and beads.
        stub_bd(&w, "mkdir .beads");
        if unfinished {
            fs::remove_dir_all(w.repo().join(".beads")).unwrap();
        }
        let init_args: &[&str] = if fail_workflow {
            &["init", "--ci"]
        } else {
            &["init"]
        };
        let ran = w.precedent_in(&w.repo(), init_args);
        assert_eq!(ran.code, 0, "{tag}: {}", ran.both());
        if with_skill {
            let ran = w.precedent_in(&w.repo(), &["skill", "install"]);
            assert_eq!(ran.code, 0, "{tag}: {}", ran.both());
        }
        let ran = w.precedent_in(&w.repo(), &["init", "--tracker", "beads"]);
        assert_eq!(ran.code, 0, "{tag}: {}", ran.both());
        assert!(w.has(".git/hooks/pre-commit") && w.has(".beads"), "{tag}");
        assert_eq!(
            w.has(".github/workflows/precedent.yml"),
            fail_workflow,
            "{tag}"
        );
        assert_eq!(
            w.root
                .join("home/.claude/skills/precedent/SKILL.md")
                .is_file(),
            with_skill,
            "{tag}"
        );
    }

    // 4. `brew` fails (non-zero) -> exit 1, pre-brew line printed, Next starts with fix, no `.beads`.
    let w = new_repo("fail-brew");
    stub_brew(&w, "exit 1");
    let (code, out, err) = run_guide(&w, "\n\n", true);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(out.contains("Now installing beads."), "{out}");
    assert!(err.contains("brew install beads failed"), "{err}");
    assert!(
        out.contains(
            "\nprecedent is set up.\n\nNext\n  1. Run brew install beads, then precedent init --tracker beads.\n"
        ),
        "{out}"
    );
    assert!(w.has("precedent.toml") && !w.has(".beads"));

    // 5. `brew` exits 130 -> returns 130 with nothing more on stderr.
    let w = new_repo("brew-130");
    stub_brew(&w, "exit 130");
    let (code, _, err) = run_guide(&w, "\n\n", true);
    assert_eq!((code, err.as_str()), (130, ""));
    assert!(w.has("precedent.toml") && !w.has(".beads"));

    // 6. `brew` killed by signal (`SIGTERM`) -> returns 143 (never 1), with nothing added on stderr.
    let w = new_repo("brew-sigterm");
    stub_brew(&w, "kill -TERM $$");
    let (code, _, err) = run_guide(&w, "\n\n", true);
    assert_eq!((code, err.as_str()), (143, ""));
    assert!(w.has("precedent.toml") && !w.has(".beads"));

    // 7. `brew` exits 0 and leaves no runnable `bd` on PATH -> hint to open a new terminal, exit 1.
    let w = new_repo("brew-no-bd");
    stub_brew(&w, "exit 0");
    let (code, out, err) = run_guide(&w, "\n\n", true);
    assert_eq!(code, 1);
    assert!(err.contains("bd still isn't on PATH."), "{err}");
    assert!(
        out.contains(
            "\nprecedent is set up.\n\nNext\n  1. Open a new terminal, then run precedent init --tracker beads.\n"
        ),
        "{out}"
    );
    assert!(!err.contains("brew install beads"), "{err}");

    // 8. `brew` succeeds and installs `bd`, which then fails leaving an unfinished `.beads` folder ->
    // exit 1, and Next starts with `Delete .beads, then run precedent init --tracker beads.`
    let w = new_repo("brew-then-bd-unfinished");
    let bd_target = w.root.join("stub/bd");
    stub_brew(
        &w,
        &format!(
            "printf '#!/bin/sh\\nmkdir .beads\\necho \"Error: disk full\" >&2\\nexit 1\\n' > '{}'\n/bin/chmod +x '{}'\n",
            bd_target.display(),
            bd_target.display(),
        ),
    );
    let (code, out, err) = run_guide(&w, "\n\n", true);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(
        out.contains(
            "\nprecedent is set up.\n\nNext\n  1. Delete .beads, then run precedent init --tracker beads.\n"
        ),
        "{out}"
    );
}

#[test]
fn new_screen_copy_keeps_surviving_notes_and_stays_true_for_ci_hooks_and_flat_repos() {
    // 1. Existing workflow: `c` is still offered for skill/beads, while GitHub check row keeps its
    // real reason and never says `off` or `press c to add it`.
    let w = new_repo("copy-existing-ci");
    stub_bd(&w, "mkdir .beads");
    w.write(".github/workflows/ci.yml", "run: precedent check\n");
    let (_, out, _) = run_guide(&w, "n\n", true);
    assert!(out.contains("c to choose"), "{out}");
    assert!(
        preview_rows(&out).contains(&(
            '-',
            "GitHub check".to_string(),
            "already runs precedent check in .github/workflows/ci.yml".to_string()
        )),
        "{:?}",
        preview_rows(&out)
    );
    assert!(!out.contains("press c to add it"), "{out}");

    // 2. Tracked hook folder (`.githooks`) + decisions in `docs/DECISIONS.md` + old ADR folder +
    // workflow chosen: commits are checked, `Commit .githooks/pre-commit...` comes first under Next,
    // workflow commit step names `docs/DECISIONS.md`, and ADR / left-out notes survive.
    let w = new_repo("copy-tracked-hook");
    w.write("docs/DECISIONS.md", "# Decisions\n");
    w.write("docs/adr/0001.md", "# Old\n");
    w.git(&["config", "core.hooksPath", ".githooks"]);
    let (code, out, err) = run_guide(&w, "c\ny\ny\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("\nprecedent is set up.\n"), "{out}");
    assert!(
        out.contains("  1. Commit .githooks/pre-commit so others get it too.\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "  3. Commit precedent.toml, docs/DECISIONS.md and .github/workflows/precedent.yml.\n"
        ),
        "{out}"
    );
    assert!(out.contains("Left out docs"), "{out}");

    // 3. Flat repo with no code folder and an old `docs/adr` folder: `code = ["."]` advice (naming
    // `ignore = ["docs"]`) and ADR folder note both survive above the ending.
    let flat = World::new("copy-flat");
    flat.git(&["init", "-q", "-b", "main"]);
    flat.keep_still(&flat.repo());
    flat.write("app.py", "x = 1\n");
    flat.write("docs/adr/0001-start.md", "# Start\n");
    fs::create_dir_all(flat.root.join("home/.claude")).unwrap();
    let (code, out, err) = run_guide(&flat, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains(
            "Files at the top of the repo aren't checked. If your code is there, set code = [\".\"] in precedent.toml. That checks the README too. Add ignore = [\"docs\"] with it, or check reads it too."
        ),
        "{out}"
    );
    assert!(
        out.contains("docs/adr looks like a folder of decision records."),
        "{out}"
    );

    // 4. `core.hooksPath = /dev/null` vs another non-folder file.
    let off = new_repo("copy-hooks-off");
    off.git(&["config", "core.hooksPath", "/dev/null"]);
    let (code, out, err) = run_guide(&off, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains("precedent is set up, but commits aren't checked yet."),
        "{out}"
    );
    assert!(
        out.contains(
            "  1. Git hooks are turned off here. To check commits, point core.hooksPath at a folder, then run precedent init.\n"
        ),
        "{out}"
    );

    let file_hooks = new_repo("copy-hooks-file");
    file_hooks.write("not-a-dir", "plain\n");
    file_hooks.git(&["config", "core.hooksPath", "not-a-dir"]);
    let (code, out, err) = run_guide(&file_hooks, "\n", true);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains(
            "  1. Git's hooks path isn't a folder. To check commits, point core.hooksPath at a folder, then run precedent init.\n"
        ),
        "{out}"
    );
}

#[test]
fn orderings_stop_when_repo_or_skill_changes_and_leave_beads_appeared_during_brew() {
    struct MutateOnAnswer<F: FnMut()> {
        sent: bool,
        on_read: F,
    }
    impl<F: FnMut()> io::Read for MutateOnAnswer<F> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.sent {
                return Ok(0);
            }
            (self.on_read)();
            self.sent = true;
            buf[0] = b'\n';
            Ok(1)
        }
    }
    impl<F: FnMut()> BufRead for MutateOnAnswer<F> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            if !self.sent {
                (self.on_read)();
                self.sent = true;
                Ok(b"\n")
            } else {
                Ok(&[])
            }
        }
        fn consume(&mut self, _: usize) {}
    }

    // 1. A file appears in the repo between the screen and Enter -> stop, nothing written.
    let w = new_repo("race-repo");
    let repo_dir = w.repo();
    let mut reader = MutateOnAnswer {
        sent: false,
        on_read: || {
            fs::write(repo_dir.join("extra/new.py"), "x = 1\n").unwrap_or_else(|_| {
                fs::create_dir_all(repo_dir.join("extra")).unwrap();
                fs::write(repo_dir.join("extra/new.py"), "x = 1\n").unwrap();
            });
        },
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let home = w.root.join("home");
    let path = world_path(&w);
    let code = guide::run_with(
        &w.repo(),
        &mut reader,
        &mut out,
        &mut err,
        true,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    let err_text = String::from_utf8(err).unwrap();
    assert_eq!(code, 2, "{err_text}");
    assert!(
        err_text.contains("the repo changed while setup was waiting"),
        "{err_text}"
    );
    assert!(!w.has("precedent.toml") && !w.has("DECISIONS.md"));
    assert!(!w.root.join("home/.claude/skills").exists());

    // 2. The skill appears between the screen and Enter -> stop, nothing written.
    let w = new_repo("race-skill");
    let skill_dir = w.root.join("home/.claude/skills/precedent");
    let mut reader = MutateOnAnswer {
        sent: false,
        on_read: || {
            fs::create_dir_all(&skill_dir).unwrap();
        },
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let home = w.root.join("home");
    let path = world_path(&w);
    let code = guide::run_with(
        &w.repo(),
        &mut reader,
        &mut out,
        &mut err,
        true,
        Some(home.as_os_str()),
        Some(path.as_os_str()),
    );
    let err_text = String::from_utf8(err).unwrap();
    assert_eq!(code, 2, "{err_text}");
    assert!(
        err_text.contains("~/.claude/skills/precedent changed while setup was waiting"),
        "{err_text}"
    );
    assert!(!w.has("precedent.toml") && !w.has("DECISIONS.md"));

    // 3. `.beads` appears while `brew` runs -> left as it is, `bd` not run, exit 0.
    let w = new_repo("race-beads-during-brew");
    let bd_path = w.root.join("stub/bd");
    stub_brew(
        &w,
        &format!(
            "mkdir -p .beads\nprintf 'keep\\n' > .beads/theirs\nprintf '#!/bin/sh\\nexit 99\\n' > '{}'\n/bin/chmod +x '{}'\n",
            bd_path.display(),
            bd_path.display(),
        ),
    );
    let (code, out_text, err_text) = run_guide(&w, "\n\n", true);
    assert_eq!((code, err_text.as_str()), (0, ""), "{out_text}");
    assert!(
        out_text.contains("Beads is already set up, so it was left as it is."),
        "{out_text}"
    );
    assert_eq!(w.read(".beads/theirs"), "keep\n");

    // 4. Two concurrent guided setups with `bd` installed -> one finishes, one stops before `bd`.
    let w = Arc::new(new_repo("race-two-guides"));
    stub_bd(&w, "/bin/sleep 0.1\nmkdir .beads");
    let barrier = Arc::new(Barrier::new(2));
    let spawn = |w: Arc<World>, b: Arc<Barrier>| {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let home = w.root.join("home");
            let path = world_path(&w);
            b.wait();
            let code = guide::run_with(
                &w.repo(),
                &mut Cursor::new(&b"\n"[..]),
                &mut out,
                &mut err,
                true,
                Some(home.as_os_str()),
                Some(path.as_os_str()),
            );
            (
                code,
                String::from_utf8(out).unwrap(),
                String::from_utf8(err).unwrap(),
            )
        })
    };
    let a = spawn(Arc::clone(&w), Arc::clone(&barrier));
    let b = spawn(Arc::clone(&w), barrier);
    let ((ca, oa, ea), (cb, ob, eb)) = (a.join().unwrap(), b.join().unwrap());
    let mut codes = [ca, cb];
    codes.sort();
    assert_eq!(codes, [0, 2], "{oa}\n{ea}\n---\n{ob}\n{eb}");
    assert_eq!(bd_calls(&w).lines().count(), 1, "{}", bd_calls(&w));
}
