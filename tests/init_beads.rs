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
    w.precedent_in(cwd, &["init", "--tracker", "beads"])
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
        .args(["init", "--tracker", "beads"])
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
            && ran.out.contains("  - Git now ignores some files here, such as *.db. To remove beads, delete .beads, the Beads lines in .git/info/exclude and [beads] in .git/config.\n"),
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

const UNFINISHED: &str = "bd left an unfinished .beads folder. Delete it, then run precedent init --tracker beads again.\n";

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
    assert_eq!(
        w.precedent_in(&w.repo(), &["init", "--tracker", "none"])
            .code,
        0
    );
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
fn a_missing_bd_says_how_to_install_it_and_names_brew_only_when_brew_is_there() {
    let w = repo("missing-nobrew");
    fs::remove_file(w.root.join("stub/bd")).unwrap();
    let ran = not_run(
        &w,
        &w.repo(),
        "Beads isn't installed. Install it from https://github.com/gastownhall/beads, then run precedent init --tracker beads.\n",
    );
    assert!(!ran.both().contains("brew install beads"), "{}", ran.both());
    assert!(w.has("precedent.toml"), "{}", ran.both());

    let w = repo("missing-brew");
    fs::remove_file(w.root.join("stub/bd")).unwrap();
    let brew = w.root.join("stub/brew");
    fs::write(&brew, "#!/bin/sh\nexit 99\n").unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = not_run(
        &w,
        &w.repo(),
        "Beads isn't installed. Install it with brew install beads, then run precedent init --tracker beads. See https://github.com/gastownhall/beads\n",
    );
    assert!(w.has("precedent.toml"), "{}", ran.both());
}

#[test]
fn outside_a_git_repo_bd_is_not_run_because_it_would_make_one() {
    let w = World::new("plain");
    stand_in(&w, "exit 99");
    let ran = not_run(
        &w,
        &w.repo(),
        "This isn't a git repo, so no hook was added and beads wasn't set up. Run git init, then precedent init --tracker beads.\n",
    );
    assert_eq!(
        ran.out.matches("This isn't a git repo").count(),
        1,
        "{}",
        ran.both()
    );
    assert!(!w.has(".git"));

    let w_default = World::new("plain-default-with-bd");
    stand_in(&w_default, "exit 99");
    let ran_default = w_default.init();
    assert_eq!(ran_default.code, 0, "{}", ran_default.both());
    assert_eq!(
        ran_default.out.matches("This isn't a git repo").count(),
        1,
        "{}",
        ran_default.both()
    );

    let w_nobd = World::new("plain-default-no-bd");
    let ran_nobd = w_nobd.init();
    assert_eq!(ran_nobd.code, 0, "{}", ran_nobd.both());
    assert_eq!(
        ran_nobd.out.matches("This isn't a git repo").count(),
        1,
        "{}",
        ran_nobd.both()
    );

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
        "Run precedent init --tracker beads from the main checkout, {}, because beads keeps its files there.\n",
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
fn without_a_flag_beads_is_set_up_on_the_first_run_and_never_on_a_later_one() {
    let w = repo("default-first");
    let first = w.init();
    assert_eq!(first.code, 0, "{}", first.both());
    assert!(w.has(".beads"), "{}", first.both());
    assert!(
        under(&first.out, "Wrote").contains(&"✓ .beads sets up beads, for your tasks".to_string()),
        "{}",
        first.both()
    );

    // Removing `.beads` after `precedent.toml` exists: a later plain `init` changes nothing more.
    fs::remove_dir_all(w.repo().join(".beads")).unwrap();
    let once = calls(&w);
    let second = w.init();
    assert_eq!(second.code, 0, "{}", second.both());
    assert!(
        second.out.ends_with("Nothing changed.\n"),
        "{}",
        second.both()
    );
    assert_eq!(calls(&w), once);
    assert!(!w.has(".beads"));
}

#[test]
fn without_a_flag_a_failing_bd_is_a_note_and_exits_0() {
    let w = repo("default-fails");
    stand_in(&w, "echo 'Error: no database' >&2\nexit 3");
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert_eq!(ran.err, "");
    assert!(
        ran.out.contains("Beads wasn't set up.\n    Error: no database\n    Run precedent init --tracker beads to try again.\n"),
        "{}",
        ran.both()
    );
    assert!(w.has("precedent.toml") && w.has(".git/hooks/pre-commit"));

    let w = repo("default-unfinished");
    stand_in(&w, "mkdir .beads\necho 'Error: disk full' >&2\nexit 1");
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert_eq!(ran.err, "");
    assert!(
        ran.out
            .contains("bd left an unfinished .beads folder. Delete it, then run precedent init --tracker beads."),
        "{}",
        ran.both()
    );
}

#[test]
fn without_a_flag_outside_the_main_checkout_it_leaves_beads_out_and_says_why() {
    let w = repo("default-worktree");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let ran = w.precedent_in(&w.root.join("tree"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert_eq!(calls(&w), "");
    let expected = format!(
        "Run precedent init --tracker beads from the main checkout, {}, because beads keeps its files there.\n",
        w.repo().display()
    );
    assert!(ran.out.contains(&expected), "{}", ran.both());
}

#[test]
fn tracker_flags_and_hidden_beads_flag_follow_the_rules() {
    // `--tracker none` leaves beads out even when `bd` is installed.
    let w = repo("tracker-none");
    let ran = w.precedent_in(&w.repo(), &["init", "--tracker", "none"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert_eq!(calls(&w), "");
    assert!(!w.has(".beads"));
    assert!(!ran.both().contains("Beads"), "{}", ran.both());

    // `--beads` and `--tracker beads --beads` work the same as `--tracker beads`.
    for (tag, args) in [
        ("legacy-beads", &["init", "--beads"][..]),
        ("both-beads", &["init", "--tracker", "beads", "--beads"]),
    ] {
        let w = repo(tag);
        let ran = w.precedent_in(&w.repo(), args);
        assert_eq!(ran.code, 0, "{tag}: {}", ran.both());
        assert!(w.has(".beads"), "{tag}: {}", ran.both());
    }

    // `--tracker none` with `--beads` is refused.
    let w = repo("conflict");
    let ran = w.precedent_in(&w.repo(), &["init", "--tracker", "none", "--beads"]);
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert!(!w.has("precedent.toml") && !w.has(".beads"));

    // Unknown tracker is refused with the names it knows.
    let ran = w.precedent_in(&w.repo(), &["init", "--tracker", "linear"]);
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert!(
        ran.err.contains("beads") && ran.err.contains("none"),
        "{}",
        ran.err
    );

    // `--beads` is hidden from `init --help`, while `--tracker` and the default are shown.
    let help = w.precedent_in(&w.repo(), &["init", "--help"]);
    assert_eq!(help.code, 0);
    assert!(help.out.contains("--tracker"), "{}", help.out);
    assert!(
        help.out.contains("with beads when bd is installed"),
        "{}",
        help.out
    );
    assert!(help.out.contains("beads by default"), "{}", help.out);
    assert!(!help.out.contains("--beads"), "{}", help.out);
}

#[test]
fn empty_and_relative_path_entries_never_run_a_repos_own_bd_or_brew() {
    let w = repo("rel-path");
    fs::remove_file(w.root.join("stub/bd")).unwrap();
    for rel in ["bd", "brew", "bin/bd", "bin/brew"] {
        w.write(
            rel,
            format!(
                "#!/bin/sh\necho ran > '{}'\nexit 99\n",
                w.root.join("hijacked").display()
            ),
        );
        fs::set_permissions(w.repo().join(rel), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let abs_tools = std::env::join_paths(["bin", "tools"].map(|d| w.root.join(d))).unwrap();
    let bad_path = format!(":.:bin:./bin:{}", abs_tools.to_string_lossy());
    let mut cmd = w.command("precedent", &w.repo());
    cmd.arg("init").env("PATH", bad_path);
    let ran = World::finish(cmd);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(!w.root.join("hijacked").exists(), "{}", ran.both());
    assert!(!w.has(".beads"));
    assert!(
        !ran.out.contains("brew install beads"),
        "relative brew should not be offered:\n{}",
        ran.both()
    );
}

#[test]
fn existing_beads_folder_is_not_offered_for_precedent_toml() {
    let w = repo("already-beads-hidden");
    w.write(".beads/config.yaml", "prefix: test\n");
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out
            .contains("Beads is already set up, so it was left as it is.\n"),
        "{}",
        ran.both()
    );
    assert!(!ran.out.contains("Left out .beads"), "{}", ran.both());
    assert!(
        !ran.out.contains("Add it to precedent.toml"),
        "{}",
        ran.both()
    );
}

#[test]
fn ctrl_c_during_bd_removes_its_temp_folders() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let w = repo("sigint-cleanup");
    let tmp = w.root.join("isolated-tmp");
    fs::create_dir_all(&tmp).unwrap();
    let ready = w.root.join("bd-started");
    stand_in(
        &w,
        &format!(
            "echo $$ > '{}'\ni=0\nwhile [ \"$i\" -lt 100 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone",
            ready.display()
        ),
    );
    let mut cmd = w.command("precedent", &w.repo());
    cmd.arg("init")
        .env("TMPDIR", &tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    unsafe {
        cmd.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut child = cmd.spawn().unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready.is_file() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("stand-in bd never started");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let active_dirs = fs::read_dir(&tmp).unwrap().count();
    assert!(
        active_dirs >= 2,
        "expected precedent-bd-* folders in {tmp:?}"
    );

    let pid = i32::try_from(child.id()).unwrap();
    unsafe {
        libc::kill(pid, libc::SIGINT);
    }

    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("precedent did not exit after SIGINT");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.signal(), Some(libc::SIGINT), "{status:?}");

    if let Ok(bd_pid) = fs::read_to_string(&ready) {
        let _ = std::process::Command::new("/bin/kill")
            .args(["-KILL", bd_pid.trim()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    let leftover: Vec<_> = fs::read_dir(&tmp)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(
        leftover.is_empty(),
        "leftover temp folders after SIGINT: {leftover:?}"
    );
}

#[test]
fn bd_or_brew_as_a_folder_or_unexecutable_file_is_not_counted_as_installed() {
    for (tag, make_dir) in [("as-dir", true), ("no-exec", false)] {
        let w = repo(tag);
        let bd = w.root.join("stub/bd");
        let brew = w.root.join("stub/brew");
        fs::remove_file(&bd).unwrap();
        if make_dir {
            fs::create_dir(&bd).unwrap();
            fs::create_dir(&brew).unwrap();
        } else {
            fs::write(&bd, "#!/bin/sh\nmkdir .beads\n").unwrap();
            fs::set_permissions(&bd, fs::Permissions::from_mode(0o644)).unwrap();
            fs::write(&brew, "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(&brew, fs::Permissions::from_mode(0o644)).unwrap();
        }
        let ran = w.init();
        assert_eq!(ran.code, 0, "{tag}: {}", ran.both());
        assert!(!w.has(".beads"), "{tag}");
        assert!(
            ran.out.contains(
                "Beads isn't installed. Install it from https://github.com/gastownhall/beads, then run precedent init --tracker beads.\n"
            ),
            "{tag}: {}",
            ran.both()
        );
    }
}

#[test]
fn two_concurrent_inits_with_bd_run_bd_only_once_and_replace_nothing() {
    use std::sync::{Arc, Barrier};

    let w = Arc::new(repo("race"));
    stand_in(&w, "/bin/sleep 0.1\nmkdir .beads");
    let barrier = Arc::new(Barrier::new(2));
    let spawn = |w: Arc<World>, b: Arc<Barrier>| {
        std::thread::spawn(move || {
            let cmd = w.command("precedent", &w.repo());
            let mut cmd = cmd;
            cmd.arg("init");
            b.wait();
            World::finish(cmd)
        })
    };
    let a = spawn(Arc::clone(&w), Arc::clone(&barrier));
    let b = spawn(Arc::clone(&w), barrier);
    let (ra, rb) = (a.join().unwrap(), b.join().unwrap());
    let mut codes = [ra.code, rb.code];
    codes.sort();
    assert_eq!(
        codes,
        [0, 2],
        "one succeeds, one stops:\n{}\n---\n{}",
        ra.both(),
        rb.both()
    );
    let bd_runs = calls(&w).lines().filter(|l| l.starts_with("args ")).count();
    assert_eq!(bd_runs, 1, "bd ran {bd_runs} times:\n{}", calls(&w));
}

#[test]
fn init_in_a_pipe_with_open_stdin_does_not_wait() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let w = repo("open-stdin");
    let mut cmd = w.command("precedent", &w.repo());
    cmd.arg("init")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    // Hold stdin open without writing or closing it until `init` finishes.
    let _held_stdin = child.stdin.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("init waited on open stdin");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success());
    assert!(w.has("precedent.toml") && w.has(".beads"));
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
