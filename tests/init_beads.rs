//! `init --beads` (§14): how `bd` is run, and when it isn't. `bd` here is always a stand-in that
//! writes down how it was called.

mod common;

use common::under;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

/// A `bd` that records its call, does what `script` says and nothing else.
fn stand_in(w: &World, script: &str) {
    let record = w.root.join("record").display().to_string();
    let path = w.root.join("stub/bd");
    fs::write(
        &path,
        format!(
            "#!/bin/sh
{{
  echo \"args $*\"
  echo \"pwd $(pwd -P)\"
  echo \"HOME $HOME\"
  echo \"XDG_CONFIG_HOME $XDG_CONFIG_HOME\"
  echo \"BD_DISABLE_METRICS $BD_DISABLE_METRICS\"
  echo \"BEADS_DIR ${{BEADS_DIR-unset}}\"
  echo \"GIT_CONFIG_GLOBAL ${{GIT_CONFIG_GLOBAL-unset}}\"
  echo \"GIT_SSH_COMMAND ${{GIT_SSH_COMMAND-unset}}\"
  echo \"DOLT_ROOT_PATH ${{DOLT_ROOT_PATH-unset}}\"
  echo \"XDG_DATA_HOME $XDG_DATA_HOME\"
  echo \"XDG_STATE_HOME $XDG_STATE_HOME\"
  echo \"XDG_CACHE_HOME $XDG_CACHE_HOME\"
  for f in \"$HOME\"/* \"$HOME\"/.[!.]*; do [ -e \"$f\" ] && echo \"in home $f\"; done
  [ -e .git/hooks/pre-commit ] && echo \"the hook was already there\"
}} >> '{record}'
: > \"$HOME/state\"
{script}
"
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

const WORKS: &str = "mkdir .beads";

fn repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    stand_in(&w, WORKS);
    w
}

fn calls(w: &World) -> String {
    fs::read_to_string(w.root.join("record")).unwrap_or_default()
}

fn beads_in(w: &World, cwd: &Path) -> Ran {
    w.precedent_in(cwd, &["init", "--beads"])
}

fn beads(w: &World) -> Ran {
    beads_in(w, &w.repo())
}

/// `bd` is not run, `init` still finishes, and it says why.
fn not_run(w: &World, cwd: &Path, says: &str) -> Ran {
    let ran = beads_in(w, cwd);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out.contains(says),
        "missing {says:?} in:\n{}",
        ran.both()
    );
    assert_eq!(calls(w), "", "bd was run:\n{}", ran.both());
    ran
}

#[test]
fn bd_runs_with_a_home_of_its_own_and_reporting_off() {
    let w = repo("runs");
    let home_before = fs::read_dir(w.root.join("home")).unwrap().count();
    let mut command = w.command("precedent", &w.repo());
    command
        .args(["init", "--beads"])
        .env("BEADS_DIR", w.root.join("elsewhere"))
        .env("BD_DISABLE_METRICS", "0")
        .env("GIT_SSH_COMMAND", "theirs")
        .env("DOLT_ROOT_PATH", w.root.join("elsewhere"))
        .env("XDG_DATA_HOME", w.root.join("home/data"))
        .env("XDG_STATE_HOME", w.root.join("home/state"))
        .env("XDG_CACHE_HOME", w.root.join("home/cache"));
    let ran = World::finish(command);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        under(&ran.out, "Wrote")
            .contains(&"✓ .beads sets up beads, for your tasks".to_string())
            && ran.out.contains("  - Setting up beads also told git to ignore some files on this machine, such as *.db. See .git/info/exclude.\n"),
        "{}",
        ran.both()
    );
    let calls = calls(&w);
    let line = |name: &str| {
        calls
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .unwrap_or_else(|| panic!("no {name} in {calls}"))
            .trim()
            .to_string()
    };
    assert_eq!(
        line("args"),
        "init --stealth --skip-agents --skip-hooks --init-if-missing --non-interactive"
    );
    assert_eq!(line("pwd"), w.repo().display().to_string());
    assert_eq!(line("BD_DISABLE_METRICS"), "1");
    assert_eq!(line("BEADS_DIR"), "unset");
    assert_eq!(line("GIT_CONFIG_GLOBAL"), "unset");
    let home = line("HOME");
    assert_ne!(Path::new(&home), w.root.join("home"));
    assert_eq!(line("GIT_SSH_COMMAND"), "unset");
    assert_eq!(line("DOLT_ROOT_PATH"), "unset");
    for name in [
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
    ] {
        assert!(line(name).starts_with(&home), "{name}: {calls}");
    }
    assert!(!calls.contains("in home"), "{calls}");
    assert!(!calls.contains("the hook was already there"), "{calls}");
    assert!(
        !Path::new(&home).exists(),
        "the temporary home is left behind"
    );
    assert_eq!(
        fs::read_dir(w.root.join("home")).unwrap().count(),
        home_before
    );
    assert!(w.has(".git/hooks/pre-commit"), "{}", ran.both());
}

#[test]
fn a_second_run_leaves_beads_as_it_is() {
    let w = repo("twice");
    assert_eq!(beads(&w).code, 0);
    let before = w.snapshot();
    let once = calls(&w);
    let ran = beads(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out
            .contains("Beads is already set up, so it was left as it is.\n"),
        "{}",
        ran.both()
    );
    assert!(ran.out.ends_with("Nothing changed.\n"), "{}", ran.both());
    assert_eq!(calls(&w), once);
    assert_eq!(before, w.snapshot());
}

#[test]
fn a_failing_bd_is_shown_and_everything_else_is_still_done() {
    let w = repo("fails");
    stand_in(&w, "echo 'Error: no database' >&2\nexit 3");
    let ran = beads(&w);
    assert_eq!(ran.code, 1, "{}", ran.both());
    assert!(
        ran.err
            .contains("Error: no database\nBeads wasn't set up. Everything else was.\n"),
        "{}",
        ran.both()
    );
    assert!(
        w.has("precedent.toml") && w.has(".git/hooks/pre-commit"),
        "{}",
        ran.both()
    );
}

const UNFINISHED: &str =
    "bd left an unfinished .beads folder. Delete it, then run precedent init --beads again.\n";

// A later run would take the folder as set up, so this run has to say what it is.
#[test]
fn a_bd_that_fails_half_way_says_to_delete_what_it_left() {
    let w = repo("half");
    stand_in(&w, "mkdir .beads\necho 'Error: disk full' >&2\nexit 1");
    let ran = beads(&w);
    assert_eq!(ran.code, 1, "{}", ran.both());
    assert!(
        ran.err.contains(&format!(
            "Error: disk full\nBeads wasn't set up. Everything else was.\n{UNFINISHED}"
        )),
        "{}",
        ran.both()
    );
    assert!(w.has(".beads"), "it isn't precedent's to delete");

    let w = repo("nothing-left");
    stand_in(&w, "exit 1");
    assert!(!beads(&w).both().contains("unfinished"));
}

#[test]
fn a_failing_bd_on_a_later_run_does_not_claim_that_the_rest_was_just_done() {
    let w = repo("later");
    assert_eq!(w.init().code, 0);
    stand_in(&w, "echo 'Error: no database' >&2\nexit 3");
    let ran = beads(&w);
    assert_eq!(ran.code, 1, "{}", ran.both());
    assert_eq!(ran.err, "Error: no database\nBeads wasn't set up.\n");
    assert!(ran.out.ends_with("Nothing changed.\n"), "{}", ran.both());

    // It did leave something, so that can't be said either.
    stand_in(&w, "mkdir .beads\nexit 3");
    let ran = beads(&w);
    assert!(!ran.out.contains("Nothing changed."), "{}", ran.both());
    assert!(ran.err.ends_with(UNFINISHED), "{}", ran.both());
}

// The empty lines in a real bd's internals hold a tab. The line that says what went wrong is last.
#[test]
fn bds_internals_are_left_out_but_the_line_that_says_why_is_shown() {
    let w = repo("panic");
    stand_in(
        &w,
        "printf \x27Error: disk full\\n\\t\\npanic: boom\\n\\t\\ngoroutine 1 [running]:\\nmain.main()\\n\\t\\n  fatal error: write x: file too large\\n\x27 >&2\nprintf \x27working\\ngoroutine 7 [select]:\\nruntime.gopark()\\n\x27\nexit 1",
    );
    let ran = beads(&w);
    assert_eq!(
        ran.err,
        "working\nError: disk full\nfatal error: write x: file too large\nBeads wasn\x27t set up. Everything else was.\n"
    );
}

// The real bd ends a failure with pages of its own internals, after an empty line.
#[test]
fn only_the_first_part_of_what_bd_says_is_shown() {
    let w = repo("long");
    stand_in(
        &w,
        "printf 'Setting up.\\n\\nmore progress\\n'\nprintf 'Error: disk full\\n\\ngoroutine 1 [running]:\\n' >&2\nexit 1",
    );
    let ran = beads(&w);
    assert!(
        ran.err
            .starts_with("Setting up.\nError: disk full\nBeads wasn't set up."),
        "{}",
        ran.both()
    );
    assert!(!ran.both().contains("goroutine"), "{}", ran.both());
}

#[test]
fn a_missing_bd_says_how_to_install_it() {
    let w = repo("missing");
    fs::remove_file(w.root.join("stub/bd")).unwrap();
    let ran = not_run(
        &w,
        &w.repo(),
        "Beads isn't installed. Install it with brew install beads, then run precedent init --beads again. See https://github.com/gastownhall/beads\n",
    );
    assert!(w.has("precedent.toml"), "{}", ran.both());
}

#[test]
fn outside_a_git_repo_bd_is_not_run_because_it_would_make_one() {
    let w = World::new("plain");
    stand_in(&w, "exit 99");
    not_run(
        &w,
        &w.repo(),
        "This isn't a git repo, so beads wasn't set up. Run git init, then precedent init --beads.\n",
    );
    assert!(!w.has(".git"));

    let w = World::new("unreadable");
    stand_in(&w, "exit 99");
    w.write(".git", "gitdir: /nowhere/at/all\n");
    not_run(
        &w,
        &w.repo(),
        "Beads wasn't set up, because git couldn't read this repo.\n",
    );
}

#[test]
fn in_a_worktree_or_a_subfolder_bd_is_not_run() {
    let w = repo("linked");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let from_main = format!(
        "Run precedent init --beads from the main checkout, {}, because beads keeps its files there.\n",
        w.repo().display()
    );
    not_run(&w, &w.root.join("tree"), &from_main);
    assert!(!w.root.join("tree/.beads").exists());
    w.write("sub/a.py", "x = 1\n");
    not_run(&w, &w.repo().join("sub"), &from_main);

    // Beads in the main checkout is found from a worktree.
    fs::create_dir(w.repo().join(".beads")).unwrap();
    not_run(
        &w,
        &w.root.join("tree"),
        "Beads is already set up, so it was left as it is.\n",
    );
}

// A bare repo with worktrees has nowhere to keep beads.
#[test]
fn a_worktree_of_a_bare_repo_has_no_main_checkout_to_go_to() {
    let w = repo("barebeads");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["clone", "-q", "--bare", ".", "../bare.git"]);
    let bare = w.root.join("bare.git");
    w.git_in(&bare, &["worktree", "add", "-q", "../tree", "-b", "work"]);
    let tree = w.root.join("tree");
    not_run(
        &w,
        &tree,
        "Beads wasn't set up, because this repo has no main checkout.\n",
    );
    assert!(!bare.join(".beads").exists());
}

#[test]
fn a_worktree_of_a_bare_repo_with_its_own_beads_is_already_set_up() {
    let w = repo("barehas");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["clone", "-q", "--bare", ".", "../bare.git"]);
    w.git_in(
        &w.root.join("bare.git"),
        &["worktree", "add", "-q", "../tree", "-b", "work"],
    );
    fs::create_dir(w.root.join("tree/.beads")).unwrap();
    // From a folder inside, where the worktree's own folder has to be looked at.
    not_run(
        &w,
        &w.root.join("tree/src"),
        "Beads is already set up, so it was left as it is.\n",
    );
}

#[test]
fn without_the_flag_bd_is_never_run() {
    let w = repo("noflag");
    assert_eq!(w.init().code, 0);
    assert_eq!(calls(&w), "");
}

#[test]
fn a_hook_that_cannot_be_written_exits_2_and_still_says_what_happened_to_beads() {
    for (tag, script) in [
        ("lockedok", WORKS),
        ("lockedfail", "echo 'Error: no' >&2\nexit 1"),
    ] {
        let w = repo(tag);
        stand_in(&w, script);
        let hooks = w.repo().join(".git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(&hooks, fs::Permissions::from_mode(0o555)).unwrap();
        let ran = beads(&w);
        fs::set_permissions(&hooks, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(ran.code, 2, "{}", ran.both());
        assert!(
            under(&ran.out, "Wrote")
                .contains(&"✓ precedent.toml says what gets checked".to_string()),
            "{}",
            ran.both()
        );
        assert!(ran.err.contains("couldn't write"), "{}", ran.both());
        assert!(
            ran.both().contains("eads"),
            "nothing about beads:\n{}",
            ran.both()
        );
        assert_eq!(
            fs::read_to_string(hooks.join("pre-commit")).unwrap(),
            "#!/bin/sh\n"
        );
    }
}
