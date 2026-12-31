//! The pre-commit hook `init` writes or adds to (§23), proved with real commits in temporary repos.

mod common;

use common::under;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const BLOCK: &str = r#"# >>> precedent
# Added by precedent init. Checks the decisions and what cites them before each commit.
if [ ! -e precedent.toml ] && [ ! -L precedent.toml ]; then
  echo "precedent: no precedent.toml on this branch, so nothing was checked." >&2
elif ! command -v precedent >/dev/null 2>&1; then
  echo "precedent: not installed, so nothing was checked." >&2
elif ! precedent check >/dev/null 2>&1; then
  precedent check >&2 || true
  echo "precedent: the commit was stopped. Fix what is listed above and commit again." >&2
  exit 1
else
  git diff-files --quiet --ignore-submodules || echo "precedent: some changes aren't staged, and it checked your files as they are on disk." >&2
fi
# <<< precedent
"#;

const OLD_BLOCK: &str = r#"# >>> precedent
# Added by precedent init. Checks the decisions and what cites them before each commit.
if [ ! -e precedent.toml ] && [ ! -L precedent.toml ]; then
  echo "precedent: no precedent.toml on this branch, so nothing was checked." >&2
elif ! command -v precedent >/dev/null 2>&1; then
  echo "precedent: not installed, so nothing was checked." >&2
elif ! precedent_out=$(precedent check 2>&1); then
  printf '%s\n' "$precedent_out" >&2
  echo "precedent: the commit was stopped. Fix what is listed above and commit again." >&2
  exit 1
else
  git diff-files --quiet --ignore-submodules || echo "precedent: some changes aren't staged, and it checked your files as they are on disk." >&2
fi
# <<< precedent
"#;

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

/// The shape beads gives a hook: its own section from the second line.
const BEADS_HOOK: &str = "#!/usr/bin/env sh
# --- BEGIN BEADS INTEGRATION v1.3.1 ---
echo beads >> ran
# --- END BEADS INTEGRATION v1.3.1 ---
";

/// A citation of a decision that doesn't exist, built here so this repo's own check doesn't read it.
fn broken() -> String {
    format!("# See §{}\n", 99)
}

fn repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w
}

fn init(w: &World) -> Ran {
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    ran
}

/// A second run says so, and changes no byte and no mode anywhere.
fn again_changes_nothing(w: &World) -> Ran {
    let before = w.snapshot();
    let ran = init(w);
    assert_eq!(before, w.snapshot(), "{}", ran.both());
    assert!(ran.out.ends_with("Nothing changed.\n"), "{}", ran.both());
    ran
}

fn write_hook(path: &Path, content: impl AsRef<[u8]>, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

fn hook(w: &World) -> PathBuf {
    w.repo().join(".git/hooks/pre-commit")
}

fn commit_in(w: &World, cwd: &Path) -> Ran {
    w.git_in(cwd, &["add", "-A"]);
    w.run_in(
        cwd,
        "git",
        &["commit", "-q", "--allow-empty", "-m", "change"],
    )
}

fn commit(w: &World) -> Ran {
    commit_in(w, &w.repo())
}

/// A clean commit goes through quietly, and a broken citation stops the next one.
fn hook_checks_commits(w: &World, cwd: &Path) {
    let clean = commit_in(w, cwd);
    assert_eq!(clean.code, 0, "{}", clean.both());
    assert!(!clean.both().contains("precedent"), "{}", clean.both());
    fs::write(cwd.join("src/bad.py"), broken()).unwrap();
    let stopped = commit_in(w, cwd);
    assert_ne!(stopped.code, 0, "{}", stopped.both());
    assert!(
        stopped.err.contains("src/bad.py:1: error:"),
        "{}",
        stopped.both()
    );
    assert!(
        stopped.err.contains("precedent: the commit was stopped."),
        "{}",
        stopped.both()
    );
    fs::remove_file(cwd.join("src/bad.py")).unwrap();
}

/// Whether it says the hook now runs the check.
fn added(ran: &Ran, hook: &str) -> bool {
    let line = format!("✓ {hook} runs precedent check before each commit");
    under(&ran.out, "Wrote").contains(&line)
}

#[test]
fn a_repo_with_no_hook_gets_one() {
    let w = repo("nohook");
    let ran = init(&w);
    assert!(added(&ran, ".git/hooks/pre-commit"), "{}", ran.both());
    assert_eq!(
        fs::read_to_string(hook(&w)).unwrap(),
        format!("#!/bin/sh\n{BLOCK}")
    );
    assert_ne!(mode(&hook(&w)) & 0o100, 0);
    let ran = again_changes_nothing(&w);
    assert!(
        ran.out
            .contains(".git/hooks/pre-commit already runs precedent check.\n"),
        "{}",
        ran.both()
    );
    hook_checks_commits(&w, &w.repo());
}

// A block at the end would never be reached after `exit` or `exec`.
#[test]
fn an_old_hook_still_runs_and_the_check_comes_first() {
    for (tag, last) in [("exit", "exit 0"), ("exec", "exec sh -c :")] {
        let w = repo(tag);
        let old = format!("#!/bin/sh\necho old >> ran\n{last}\n");
        write_hook(&hook(&w), &old, 0o700);
        init(&w);
        let expected = format!("#!/bin/sh\n{BLOCK}echo old >> ran\n{last}\n");
        assert_eq!(fs::read_to_string(hook(&w)).unwrap(), expected);
        assert_eq!(mode(&hook(&w)), 0o700);
        again_changes_nothing(&w);
        hook_checks_commits(&w, &w.repo());
        assert_eq!(
            w.read("ran"),
            "old\n",
            "the old hook ran for the clean commit only"
        );
    }
}

#[test]
fn hooks_that_beads_manages_keep_their_section() {
    let w = repo("beads");
    let dir = w.repo().join(".beads/hooks");
    write_hook(&dir.join("pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["config", "core.hooksPath", &dir.display().to_string()]);
    let ran = init(&w);
    assert!(added(&ran, ".beads/hooks/pre-commit"), "{}", ran.both());
    let (first, rest) = BEADS_HOOK.split_once('\n').unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("pre-commit")).unwrap(),
        format!("{first}\n{BLOCK}{rest}")
    );
    again_changes_nothing(&w);
    hook_checks_commits(&w, &w.repo());
    assert_eq!(w.read("ran"), "beads\n");
}

#[test]
fn a_tracked_hooks_folder_is_worth_committing() {
    let w = repo("tracked");
    w.git(&["config", "core.hooksPath", ".githooks"]);
    let ran = init(&w);
    assert!(added(&ran, ".githooks/pre-commit"), "{}", ran.both());
    assert!(
        ran.out
            .contains(". Commit .githooks/pre-commit so others get it too.\n"),
        "{}",
        ran.both()
    );
    again_changes_nothing(&w);
    hook_checks_commits(&w, &w.repo());
}

#[test]
fn a_hooks_folder_that_is_missing_is_made() {
    let w = World::new("template");
    fs::create_dir(w.root.join("empty")).unwrap();
    let template = format!("--template={}", w.root.join("empty").display());
    w.git(&["init", "-q", "-b", "trunk", &template]);
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    assert!(!w.has(".git/hooks"));
    init(&w);
    hook_checks_commits(&w, &w.repo());
}

#[test]
fn bytes_that_are_not_text_and_a_missing_last_newline_survive() {
    let w = repo("bytes");
    write_hook(&hook(&w), b"#!/bin/bash\n# caf\xe9\n:", 0o755);
    init(&w);
    let mut expected = format!("#!/bin/bash\n{BLOCK}").into_bytes();
    expected.extend_from_slice(b"# caf\xe9\n:");
    assert_eq!(fs::read(hook(&w)).unwrap(), expected);

    let w = repo("noline");
    write_hook(&hook(&w), "#!/bin/sh", 0o755);
    init(&w);
    assert_eq!(
        fs::read_to_string(hook(&w)).unwrap(),
        format!("#!/bin/sh\n{BLOCK}")
    );
}

#[test]
fn the_hooks_folder_holds_nothing_new_but_the_hook() {
    let w = repo("leftovers");
    let count = || fs::read_dir(w.repo().join(".git/hooks")).unwrap().count();
    let before = count();
    write_hook(&hook(&w), "#!/bin/sh\n", 0o755);
    init(&w);
    assert_eq!(count(), before + 1);
}

#[test]
fn every_way_a_shell_is_named_gets_the_block() {
    for (i, first) in [
        "#!/bin/sh -eu",
        "#! /bin/dash",
        "#!/usr/bin/env zsh",
        "#!/usr/bin/env -S bash -e",
        "#!/usr/bin/env LANG=C ksh",
        "#!/usr/local/bin/bash",
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo(&format!("shell{i}"));
        write_hook(&hook(&w), format!("{first}\n:\n"), 0o755);
        init(&w);
        assert_eq!(
            fs::read_to_string(hook(&w)).unwrap(),
            format!("{first}\n{BLOCK}:\n")
        );
    }
}

// Finding its own folder, or an awk program's `$0`, is not passing itself to another program.
// Each hook is run before and after, so one that stops working fails here.
#[test]
fn a_shell_hook_that_only_looks_like_it_passes_itself_on_gets_the_block() {
    for (i, rest) in [
        "exec \"$(dirname \"$0\")/../../scripts/pc.sh\" \"$@\"\n",
        "exec `dirname \"$0\"`/pc.sh\n",
        "exec \"$(dirname -- \"${0}\")\"/pc.sh\n",
        "git diff --cached --name-only | awk \x27{ print $0 }\x27\n",
        "# exec python3 \"$0\"\necho ran\n",
        "tail -n 1 src/a.py\necho \"$0\"\n",
        "awk \x27length($0) > 80\x27 src/a.py\n",
        "awk \x27$0 ~ /TODO/\x27 src/a.py\n",
        "awk \x27{ if ($0 ~ /TODO/)\n  print }\x27 src/a.py\n",
        "exec \"$(dirname \"$(readlink -f \"$0\")\")/../../ok.sh\"\n",
        "echo \"$0\" is running | sed \"s/^/  /\"\n",
        "if [ \"$0\" != x ]; then echo \"$0\"; fi\n",
        "# run as $0\ncat <<EOF\nran\nEOF\n",
        "LANG=C echo \"$0\"\n",
        "echo \\\n  \"$0\"\n",
        "# don\x27t\necho >&2 \"$0: don\x27t stop, $# given\"\n",
        "dir=$(cd \"$(dirname \"$0\")\" && pwd)\necho \"${0##*/} in ${dir##*/}\"\n",
        ". \"${0%/*}/pc.sh\"\n",
        "echo \"$(readlink -f \"$0\")\"\n",
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo(&format!("looks{i}"));
        w.write("src/a.py", format!("# TODO {}\n", "x".repeat(90)));
        for script in ["scripts/pc.sh", ".git/hooks/pc.sh", "ok.sh"] {
            write_hook(&w.repo().join(script), "#!/bin/sh\necho ran\n", 0o755);
        }
        w.git(&["add", "src"]);
        write_hook(&hook(&w), format!("#!/bin/sh\n{rest}"), 0o755);
        // As git starts it: from the top, by its path from there.
        let run = || w.run_in(&w.repo(), "env", &[".git/hooks/pre-commit"]);
        let before = run();
        assert_eq!(before.code, 0, "{rest}{}", before.both());
        assert!(!before.both().is_empty(), "{rest}");
        init(&w);
        assert_eq!(
            fs::read_to_string(hook(&w)).unwrap(),
            format!("#!/bin/sh\n{BLOCK}{rest}")
        );
        let after = run();
        assert_eq!(
            (after.code, after.out, after.err),
            (before.code, before.out, before.err),
            "{rest}"
        );
    }
}

#[test]
fn a_hook_that_is_not_executable_keeps_its_mode_and_is_told_so() {
    let w = repo("noexec");
    write_hook(&hook(&w), "#!/bin/sh\necho old >> ran\n", 0o644);
    let ran = init(&w);
    let wrote = "✓ .git/hooks/pre-commit has precedent check now, but git skips it";
    assert!(
        under(&ran.out, "Wrote").contains(&wrote.to_string()),
        "{}",
        ran.both()
    );
    let told =
        "Run chmod +x .git/hooks/pre-commit, because git skips a hook that isn't executable.\n";
    assert!(ran.out.contains(told), "{}", ran.both());
    assert_eq!(mode(&hook(&w)), 0o644);
    let ran = again_changes_nothing(&w);
    let told = ".git/hooks/pre-commit has the check, but git skips it because it isn't executable. To turn it on, run chmod +x .git/hooks/pre-commit.\n";
    assert!(ran.out.contains(told), "{}", ran.both());
}

#[test]
fn a_config_that_cannot_be_used_stops_the_commit() {
    let w = repo("unusable");
    init(&w);
    assert_eq!(commit(&w).code, 0);
    w.write("precedent.toml", "decisions = \n");
    let ran = commit(&w);
    assert_ne!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.err.contains("precedent.toml can't be used"),
        "{}",
        ran.both()
    );
    assert!(
        ran.err.contains("precedent: the commit was stopped."),
        "{}",
        ran.both()
    );

    // A folder of that name is not a branch without one.
    fs::remove_file(w.repo().join("precedent.toml")).unwrap();
    fs::create_dir(w.repo().join("precedent.toml")).unwrap();
    let ran = commit(&w);
    assert_ne!(ran.code, 0, "{}", ran.both());
    assert!(!ran.err.contains("nothing was checked"), "{}", ran.both());
    assert!(
        ran.err.contains("precedent: the commit was stopped."),
        "{}",
        ran.both()
    );
}

#[test]
fn with_nothing_to_check_with_the_commit_goes_through_and_says_so() {
    let w = repo("letthrough");
    init(&w);
    w.write("src/bad.py", broken());
    fs::remove_file(w.repo().join("precedent.toml")).unwrap();
    let ran = commit(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.err
            .contains("precedent: no precedent.toml on this branch, so nothing was checked."),
        "{}",
        ran.both()
    );

    let w = repo("notinstalled");
    init(&w);
    w.write("src/bad.py", broken());
    fs::remove_file(w.root.join("bin/precedent")).unwrap();
    let ran = commit(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.err
            .contains("precedent: not installed, so nothing was checked."),
        "{}",
        ran.both()
    );
}

#[test]
fn the_block_works_in_every_shell_it_is_added_to() {
    let w = repo("shells");
    write_hook(&hook(&w), "#!/bin/sh\necho old >> ran\n", 0o755);
    init(&w);
    for shell in ["sh", "bash", "dash", "ksh", "zsh"] {
        if !w.root.join("tools").join(shell).exists() {
            println!("skipped {shell}, which isn't on this machine");
            continue;
        }
        for flags in [&[][..], &["-eu"][..]] {
            let run = || {
                let mut args = flags.to_vec();
                args.push(".git/hooks/pre-commit");
                w.run_in(&w.repo(), shell, &args)
            };
            let clean = run();
            assert_eq!(clean.code, 0, "{shell} {flags:?}: {}", clean.both());
            assert_eq!(clean.both(), "", "{shell} {flags:?}");
            w.write("src/bad.py", broken());
            let stopped = run();
            assert_eq!(stopped.code, 1, "{shell} {flags:?}: {}", stopped.both());
            assert!(
                stopped.err.contains("src/bad.py:1: error:"),
                "{shell}: {}",
                stopped.both()
            );
            assert!(
                stopped.err.contains("precedent: the commit was stopped."),
                "{shell} {flags:?}: {}",
                stopped.both()
            );
            fs::remove_file(w.repo().join("src/bad.py")).unwrap();
            fs::rename(w.repo().join("precedent.toml"), w.repo().join("aside")).unwrap();
            w.write("precedent.toml", "decisions = \n");
            let unusable = run();
            assert_eq!(unusable.code, 1, "{shell} {flags:?}: {}", unusable.both());
            assert!(
                unusable.err.contains("precedent.toml can't be used"),
                "{shell} {flags:?}: {}",
                unusable.both()
            );
            assert!(
                unusable.err.contains("precedent: the commit was stopped."),
                "{shell} {flags:?}: {}",
                unusable.both()
            );
            fs::remove_file(w.repo().join("precedent.toml")).unwrap();
            let none = run();
            assert_eq!(none.code, 0, "{shell} {flags:?}: {}", none.both());
            assert!(
                none.err.contains("nothing was checked"),
                "{shell}: {}",
                none.both()
            );
            fs::rename(w.repo().join("aside"), w.repo().join("precedent.toml")).unwrap();
        }
    }
}

#[test]
fn a_worktree_gets_the_hook_its_commits_run() {
    let w = repo("worktree");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let tree = w.root.join("tree");
    let ran = w.precedent_in(&tree, &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let shown = hook(&w).display().to_string();
    assert!(added(&ran, &shown), "{}", ran.both());
    hook_checks_commits(&w, &tree);
}

// A worktree's hook is named by its whole path, which mustn't pad every other row (§27).
#[test]
fn a_long_hook_path_does_not_widen_the_other_rows() {
    let w = repo("worktreewidth");
    w.git(&["add", "src"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let ran = w.precedent_in(&w.root.join("tree"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(hook(&w).display().to_string().len() > 30);
    // The whole row: a padded one is longer however short the path is.
    let row = "  ✓ DECISIONS.md    empty, for your decisions";
    assert!(ran.out.lines().any(|l| l == row), "{}", ran.both());
}

#[test]
fn a_worktree_uses_hooks_kept_in_the_main_checkout() {
    let w = repo("shared");
    let dir = w.repo().join(".beads/hooks");
    write_hook(&dir.join("pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["add", "src", "DECISIONS.md"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["config", "core.hooksPath", &dir.display().to_string()]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let tree = w.root.join("tree");
    let ran = w.precedent_in(&tree, &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        fs::read_to_string(dir.join("pre-commit"))
            .unwrap()
            .contains(BLOCK),
        "{}",
        ran.both()
    );
}

// The hook is a file of another checkout, so only a commit there shares the change (§23).
#[test]
fn a_tracked_hook_in_another_checkout_is_to_be_committed_there() {
    let w = repo("elsewhere");
    let dir = w.repo().join(".beads/hooks");
    write_hook(&dir.join("pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["config", "core.hooksPath", &dir.display().to_string()]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let ran = w.precedent_in(&w.root.join("tree"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let there = fs::canonicalize(w.repo()).unwrap();
    let want = format!(
        ".beads/hooks/pre-commit was changed in {}, another checkout of this repo. Commit it there so others get it too.",
        there.display()
    );
    assert!(ran.out.contains(&want), "{}", ran.both());
}

// A checkout inside another one is the nearer holder, so git is asked in it (§23).
#[test]
fn a_tracked_hook_in_a_nested_checkout_is_to_be_committed_there() {
    let w = repo("nested");
    let dir = w.repo().join("trees/inner/.beads/hooks");
    w.write(".gitignore", "/trees\n");
    write_hook(&w.repo().join(".beads/hooks/pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["worktree", "add", "-q", "trees/inner", "-b", "work"]);
    w.git(&["config", "core.hooksPath", &dir.display().to_string()]);
    let ran = w.precedent_in(&w.repo(), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let there = fs::canonicalize(w.repo().join("trees/inner")).unwrap();
    let want = format!(
        ".beads/hooks/pre-commit was changed in {}, another checkout of this repo. Commit it there so others get it too.",
        there.display()
    );
    assert!(ran.out.contains(&want), "{}", ran.both());
}

// One git doesn't track there is nothing to commit, and nothing is said.
#[test]
fn an_untracked_hook_in_another_checkout_is_not_said_to_need_a_commit() {
    let w = repo("elsewhereuntracked");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    let dir = w.repo().join(".beads/hooks");
    write_hook(&dir.join("pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["config", "core.hooksPath", &dir.display().to_string()]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let ran = w.precedent_in(&w.root.join("tree"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(!ran.out.contains("others get it"), "{}", ran.both());
}

// Git reads `h[x]` as a pattern that matches a tracked `hx`, unless the path is asked literally.
#[test]
fn a_hooks_folder_that_reads_as_a_pattern_is_asked_about_as_it_is_named() {
    let w = repo("pattern");
    write_hook(&w.repo().join("hx/pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    let dir = w.repo().join("h[x]");
    write_hook(&dir.join("pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["config", "core.hooksPath", &dir.display().to_string()]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let ran = w.precedent_in(&w.root.join("tree"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(ran.out.contains("runs precedent check"), "{}", ran.both());
    assert!(!ran.out.contains("others get it"), "{}", ran.both());
}

// The worktree's files are in git's folder by where it sits, and are still committed like any other.
#[test]
fn a_tracked_hook_in_a_worktree_inside_a_bare_repo_is_to_be_committed() {
    let w = repo("inbare");
    write_hook(&w.repo().join(".githooks/pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["clone", "-q", "--bare", ".", "../in.git"]);
    let bare = w.root.join("in.git");
    w.git_in(&bare, &["worktree", "add", "-q", "one", "-b", "work"]);
    let tree = bare.join("one");
    // The bare repo's own hooks folder is in no commit.
    let ran = w.precedent_in(&tree, &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(ran.out.contains("runs precedent check"), "{}", ran.both());
    assert!(!ran.out.contains("others get it"), "{}", ran.both());
    w.git_in(&tree, &["config", "core.hooksPath", ".githooks"]);
    let ran = w.precedent_in(&tree, &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out
            .contains("Commit .githooks/pre-commit so others get it too."),
        "{}",
        ran.both()
    );
}

// A submodule lists its git folder as a checkout. The repo tracks a file at the same path as the
// hook there, and the hook is still in no commit.
#[test]
fn a_hook_in_a_submodules_git_folder_is_not_said_to_need_a_commit() {
    let w = repo("submodulehook");
    write_hook(&w.repo().join("hooks/pre-commit"), BEADS_HOOK, 0o755);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    let outer = w.root.join("outer");
    fs::create_dir(&outer).unwrap();
    w.git_in(&outer, &["init", "-q", "-b", "trunk"]);
    w.keep_still(&outer);
    let from = w.repo().display().to_string();
    let allow = "protocol.file.allow=always";
    w.git_in(
        &outer,
        &["-c", allow, "submodule", "add", "-q", &from, "sub"],
    );
    let ran = w.precedent_in(&outer.join("sub"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(ran.out.contains("runs precedent check"), "{}", ran.both());
    assert!(!ran.out.contains("others get it"), "{}", ran.both());
}

// A hook runs with these set. Following them would put the hook in some other repo.
#[test]
fn variables_left_by_a_hook_do_not_point_init_at_another_repo() {
    let w = repo("env");
    let other = w.root.join("other");
    fs::create_dir(&other).unwrap();
    w.git_in(&other, &["init", "-q", "-b", "trunk"]);
    let mut command = w.command("precedent", &w.repo());
    command
        .arg("init")
        .env("GIT_DIR", other.join(".git"))
        .env("GIT_WORK_TREE", &other)
        .env("GIT_INDEX_FILE", other.join(".git/index"));
    let ran = World::finish(command);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(hook(&w).exists(), "{}", ran.both());
    assert!(!other.join(".git/hooks/pre-commit").exists());
}

const UNSTAGED: &str =
    "precedent: some changes aren't staged, and it checked your files as they are on disk.\n";

/// A repo with the hook and a first commit.
fn started(tag: &str) -> World {
    let w = repo(tag);
    init(&w);
    let ran = commit(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    w
}

/// Commits what is staged and nothing else.
fn commit_staged(w: &World, more: &[&str]) -> Ran {
    let mut args = vec!["commit", "-q", "--allow-empty", "-m", "change"];
    args.extend(more);
    w.run_in(&w.repo(), "git", &args)
}

fn went_through(ran: &Ran, says: &str) {
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert_eq!(ran.both(), says);
}

// The check reads the disk, so a commit can hold something else than what passed.
#[test]
fn a_pass_with_a_change_that_is_not_staged_says_what_was_checked() {
    let w = started("unstaged");
    w.write("src/a.py", broken());
    w.git(&["add", "src/a.py"]);
    w.write("src/a.py", "x = 1\n");
    went_through(&commit_staged(&w, &[]), UNSTAGED);
}

#[test]
fn a_commit_that_holds_every_change_is_quiet() {
    let w = started("allstaged");
    w.write("src/a.py", "x = 2\n");
    w.git(&["add", "src/a.py"]);
    went_through(&commit_staged(&w, &[]), "");
    w.write("src/a.py", "x = 3\n");
    went_through(&commit_staged(&w, &["-a"]), "");

    // Naming one file of two that changed leaves the other out.
    w.write("src/b.py", "y = 1\n");
    w.git(&["add", "src/b.py"]);
    went_through(&commit_staged(&w, &[]), "");
    w.write("src/a.py", "x = 4\n");
    w.write("src/b.py", "y = 2\n");
    went_through(&commit_staged(&w, &["--", "src/b.py"]), UNSTAGED);
}

// What is changed inside a submodule can't be staged here.
#[test]
fn a_change_inside_a_submodule_is_not_one_that_was_left_unstaged() {
    let w = repo("submodule");
    let sub = w.repo().join("lib");
    fs::create_dir(&sub).unwrap();
    w.git_in(&sub, &["init", "-q", "-b", "trunk"]);
    w.keep_still(&sub);
    fs::write(sub.join("m.py"), "y = 1\n").unwrap();
    w.git_in(&sub, &["add", "-A"]);
    w.git_in(&sub, &["commit", "-q", "-m", "start"]);
    init(&w);
    let ran = commit(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    fs::write(sub.join("m.py"), "y = 2\n").unwrap();
    went_through(&commit_staged(&w, &[]), "");
}

// `git diff` would write the index to take note of the file.
#[test]
fn the_hook_does_not_write_the_index_for_a_file_that_was_only_touched() {
    let w = started("touched");
    let file = fs::File::options()
        .write(true)
        .open(w.repo().join("DECISIONS.md"))
        .unwrap();
    file.set_modified(std::time::UNIX_EPOCH).unwrap();
    let index = fs::read(w.repo().join(".git/index")).unwrap();
    w.run_in(&w.repo(), "sh", &[".git/hooks/pre-commit"]);
    assert_eq!(index, fs::read(w.repo().join(".git/index")).unwrap());
}

// This repo's own hook, run as git runs it, with a stand-in for the leak check.
#[test]
fn this_repos_hook_runs_the_leak_check_and_then_precedent() {
    let ours = include_str!("../.githooks/pre-commit");
    assert!(ours.contains(BLOCK), "not the block init writes");

    let w = repo("ourhook");
    w.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    write_hook(&hook(&w), ours, 0o755);
    let leak_check = |code: u8| {
        write_hook(
            &w.repo().join("scripts/leak-check"),
            format!("#!/bin/sh\necho leak-check \"$@\"\nexit {code}\n"),
            0o755,
        );
    };

    leak_check(0);
    let clean = commit(&w);
    assert_eq!(clean.code, 0, "{}", clean.both());
    assert_eq!(clean.both(), "leak-check --staged\n");

    w.write("src/a.py", broken());
    let stopped = commit(&w);
    assert_ne!(stopped.code, 0, "{}", stopped.both());
    assert!(
        stopped.both().starts_with("leak-check --staged\n"),
        "{}",
        stopped.both()
    );
    assert!(
        stopped.err.contains("src/a.py:1: error:"),
        "{}",
        stopped.both()
    );

    // A failed leak check stops the commit, with nothing more to run.
    leak_check(1);
    let leaked = commit(&w);
    assert_ne!(leaked.code, 0, "{}", leaked.both());
    assert_eq!(leaked.both(), "leak-check --staged\n");
}

fn old_subfolder_block(folder: &str) -> String {
    let quoted = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let q = quoted(folder);
    let msg = quoted(&format!(
        "precedent: no {folder}/precedent.toml on this branch, so nothing was checked."
    ));
    format!(
        r#"# >>> precedent in {folder}
# Added by precedent init. Checks the decisions in {folder} and what cites them before each commit.
if [ ! -e {q}/precedent.toml ] && [ ! -L {q}/precedent.toml ]; then
  printf '%s\n' {msg} >&2
elif ! command -v precedent >/dev/null 2>&1; then
  echo "precedent: not installed, so nothing was checked." >&2
elif ! precedent_out=$(cd ./{q} && precedent check 2>&1); then
  printf '%s\n' "$precedent_out" >&2
  echo "precedent: the commit was stopped. Fix what is listed above and commit again." >&2
  exit 1
else
  git diff-files --quiet --ignore-submodules || echo "precedent: some changes aren't staged, and it checked your files as they are on disk." >&2
fi
# <<< precedent in {folder}
"#
    )
}

#[test]
fn an_older_hook_block_is_recognised_at_the_top_and_in_a_folder_and_left_alone() {
    // 1. Top of a repo: plain `precedent` shows it as already running, and `init` leaves it alone.
    let w = repo("old-top");
    let old_hook = format!("#!/bin/sh\n{OLD_BLOCK}");
    write_hook(&hook(&w), &old_hook, 0o755);
    let before_hook = fs::read(hook(&w)).unwrap();

    let bare = w.precedent_in(&w.repo(), &[]);
    assert_eq!(bare.code, 2, "{}", bare.both());
    assert!(
        bare.err
            .contains("- .git/hooks/pre-commit  already runs precedent check\n"),
        "{}",
        bare.both()
    );
    assert_eq!(fs::read(hook(&w)).unwrap(), before_hook);

    let first = init(&w);
    assert!(
        first
            .out
            .contains(".git/hooks/pre-commit already runs precedent check.\n"),
        "{}",
        first.both()
    );
    assert!(
        !first.out.contains("not the lines precedent writes"),
        "{}",
        first.both()
    );
    assert_eq!(fs::read(hook(&w)).unwrap(), before_hook);
    let second = again_changes_nothing(&w);
    assert!(
        second
            .out
            .contains(".git/hooks/pre-commit already runs precedent check.\n"),
        "{}",
        second.both()
    );
    hook_checks_commits(&w, &w.repo());

    // 2. Folder inside a repo (plain and with quotes/spaces/variables, indented as pasted).
    for (i, folder) in ["sub", "tool's \"own\" $HOME folder"]
        .into_iter()
        .enumerate()
    {
        let w = World::new(&format!("old-sub-{i}"));
        w.git_init();
        w.write(&format!("{folder}/DECISIONS.md"), DECISIONS);
        w.write(&format!("{folder}/src/a.py"), "x = 1\n");
        let old_sub = old_subfolder_block(folder);
        let indented: String = if i == 1 {
            old_sub.lines().map(|l| format!("  {l}\n")).collect()
        } else {
            old_sub
        };
        write_hook(
            &hook(&w),
            format!("#!/bin/sh\n{indented}echo old >> ran\n"),
            0o755,
        );
        let before_hook = fs::read(hook(&w)).unwrap();
        let cwd = w.repo().join(folder);
        let first = w.precedent_in(&cwd, &["init"]);
        assert_eq!(first.code, 0, "{}", first.both());
        assert!(
            first.out.contains("already runs precedent check.\n"),
            "{}",
            first.both()
        );
        assert!(
            !first.out.contains("not the lines precedent writes"),
            "{}",
            first.both()
        );
        assert_eq!(fs::read(hook(&w)).unwrap(), before_hook);

        let snap = w.snapshot();
        let second = w.precedent_in(&cwd, &["init"]);
        assert_eq!(second.code, 0, "{}", second.both());
        assert_eq!(snap, w.snapshot(), "{}", second.both());
        assert!(
            second.out.contains("already runs precedent check.\n"),
            "{}",
            second.both()
        );
        assert!(
            second.out.ends_with("Nothing changed.\n"),
            "{}",
            second.both()
        );
    }

    // 3. An old block after `exit 0` still gets the message about its place (top and subfolder).
    let w = repo("old-late-top");
    write_hook(&hook(&w), format!("#!/bin/sh\nexit 0\n{OLD_BLOCK}"), 0o755);
    let before_hook = fs::read(hook(&w)).unwrap();
    let ran = init(&w);
    assert!(
        ran.out.contains(
            "has the precedent block, but not right after the first line, so it may never run. Move it there.\n"
        ),
        "{}",
        ran.both()
    );
    assert!(!ran.out.contains("already runs"), "{}", ran.both());
    assert_eq!(fs::read(hook(&w)).unwrap(), before_hook);

    let w = World::new("old-late-sub");
    w.git_init();
    w.write("sub/DECISIONS.md", DECISIONS);
    write_hook(
        &hook(&w),
        format!("#!/bin/sh\nexit 0\n{}", old_subfolder_block("sub")),
        0o755,
    );
    let ran = w.precedent_in(&w.repo().join("sub"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out.contains(
            "has the precedent block, but not right after the first line, so it may never run. Move it there.\n"
        ),
        "{}",
        ran.both()
    );
    assert!(!ran.out.contains("already runs"), "{}", ran.both());

    // 4. One changed character in the old block still gets the message about its lines.
    let w = repo("old-edited-top");
    let edited_top = OLD_BLOCK.replacen("exit 1", "exit 0", 1);
    write_hook(&hook(&w), format!("#!/bin/sh\n{edited_top}"), 0o755);
    let before_hook = fs::read(hook(&w)).unwrap();
    let ran = init(&w);
    assert!(
        ran.out.contains(
            "has the precedent marks, but not the lines precedent writes between them, so it may not run. Delete them, marks included, then run precedent init again.\n"
        ),
        "{}",
        ran.both()
    );
    assert!(!ran.out.contains("already runs"), "{}", ran.both());
    assert_eq!(fs::read(hook(&w)).unwrap(), before_hook);

    let w = World::new("old-edited-sub");
    w.git_init();
    w.write("sub/DECISIONS.md", DECISIONS);
    let edited_sub = old_subfolder_block("sub").replacen("2>&1", "2>&2", 1);
    write_hook(&hook(&w), format!("#!/bin/sh\n{edited_sub}"), 0o755);
    let ran = w.precedent_in(&w.repo().join("sub"), &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out.contains(
            "has the precedent marks, but not the lines precedent writes between them, so it may not run. Delete them, marks included, then run precedent init again.\n"
        ),
        "{}",
        ran.both()
    );
    assert!(!ran.out.contains("already runs"), "{}", ran.both());
}
