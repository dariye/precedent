//! The pre-commit hook `init` writes or adds to (§23), proved with real commits in temporary repos.

mod common;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const BLOCK: &str = r#"# >>> precedent
# Added by precedent init. Checks the decisions and what cites them before each commit.
if ! git ls-files --error-unmatch -- ./precedent.toml >/dev/null 2>&1; then
  echo "precedent: no precedent.toml is staged or committed, so nothing was checked." >&2
elif ! command -v precedent >/dev/null 2>&1; then
  echo "precedent: not installed, so nothing was checked." >&2
elif ! precedent_out=$(
  exec 2>&1
  if git diff-files --quiet --ignore-submodules; then precedent check; exit; fi
  precedent_dir=$(mktemp -d "${TMPDIR:-/tmp}/precedent.XXXXXX") &&
    trap 'rm -rf "$precedent_dir"' EXIT && trap 'exit 1' HUP INT TERM &&
    git checkout-index -a --prefix="$precedent_dir/" ||
    { echo "precedent: couldn't copy what is staged."; exit 1; }
  (cd "$precedent_dir" && precedent check)
); then
  printf '%s\n' "$precedent_out" >&2
  echo "precedent: the commit was stopped. Fix what is listed above and commit again." >&2
  git diff-files --quiet --ignore-submodules || echo "precedent checks what is staged, so git add your fix before you commit again." >&2
  exit 1
fi
# <<< precedent
"#;

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

const CONFIG: &str = "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n";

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

#[test]
fn a_repo_with_no_hook_gets_one() {
    let w = repo("nohook");
    let ran = init(&w);
    assert!(
        ran.out.contains(
            "\nAdded precedent check to .git/hooks/pre-commit. It runs before each commit.\n"
        ),
        "{}",
        ran.both()
    );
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
    assert!(
        ran.out
            .contains("Added precedent check to .beads/hooks/pre-commit."),
        "{}",
        ran.both()
    );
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
    assert!(
        ran.out
            .contains("Added precedent check to .githooks/pre-commit."),
        "{}",
        ran.both()
    );
    assert!(
        ran.out
            .contains("Commit .githooks/pre-commit so others get it too.\n"),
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
        w.write("precedent.toml", CONFIG);
        for script in ["scripts/pc.sh", ".git/hooks/pc.sh", "ok.sh"] {
            write_hook(&w.repo().join(script), "#!/bin/sh\necho ran\n", 0o755);
        }
        w.git(&["add", "src", "DECISIONS.md", "precedent.toml"]);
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
    let told = "Added precedent check to .git/hooks/pre-commit, but git skips that hook because it isn't executable. To turn it on, run chmod +x .git/hooks/pre-commit.\n";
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

    // A folder of that name is not a branch without one.
    fs::remove_file(w.repo().join("precedent.toml")).unwrap();
    w.write("precedent.toml/notes.txt", "x\n");
    let ran = commit(&w);
    assert_ne!(ran.code, 0, "{}", ran.both());
    assert!(!ran.err.contains("nothing was checked"), "{}", ran.both());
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
        ran.err.contains(
            "precedent: no precedent.toml is staged or committed, so nothing was checked."
        ),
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
    w.git(&["add", "-A"]);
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
            settle(&w);
            let clean = run();
            assert_eq!(clean.code, 0, "{shell} {flags:?}: {}", clean.both());
            assert_eq!(clean.both(), "", "{shell} {flags:?}");
            w.write("src/bad.py", broken());
            w.git(&["add", "src/bad.py"]);
            settle(&w);
            let stopped = run();
            assert_eq!(stopped.code, 1, "{shell} {flags:?}: {}", stopped.both());
            assert!(
                stopped.err.contains("src/bad.py:1: error:"),
                "{shell}: {}",
                stopped.both()
            );
            assert!(!hinted(&stopped), "{shell}: {}", stopped.both());
            // Fixed on disk and not added, so the staged copy is what fails.
            w.write("src/bad.py", "x = 1\n");
            let copied = run();
            assert_eq!(copied.code, 1, "{shell} {flags:?}: {}", copied.both());
            assert!(hinted(&copied), "{shell}: {}", copied.both());
            w.write("src/bad.py", broken());
            w.git(&["add", "src/bad.py"]);
            w.write("src/bad.py", "x = 1\n");
            w.git(&["add", "src/bad.py"]);
            w.write("src/bad.py", broken());
            let passed = run();
            assert_eq!(passed.code, 0, "{shell} {flags:?}: {}", passed.both());
            assert_eq!(passed.both(), "", "{shell} {flags:?}");
            assert!(temp_left(&w).is_empty(), "{shell} {flags:?}");
            w.git(&["rm", "-q", "-f", "src/bad.py"]);
            w.git(&["rm", "-q", "--cached", "precedent.toml"]);
            let none = run();
            assert_eq!(none.code, 0, "{shell} {flags:?}: {}", none.both());
            assert!(
                none.err.contains("nothing was checked"),
                "{shell}: {}",
                none.both()
            );
            w.git(&["add", "precedent.toml"]);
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
    let shown = format!("Added precedent check to {}.", hook(&w).display());
    assert!(ran.out.contains(&shown), "{}", ran.both());
    hook_checks_commits(&w, &tree);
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

/// What the hook left in the temporary folder.
fn temp_left(w: &World) -> Vec<PathBuf> {
    fs::read_dir(w.root.join("tmp"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect()
}

const HINT: &str = "precedent checks what is staged, so git add your fix before you commit again.";

fn hinted(ran: &Ran) -> bool {
    ran.err.contains(HINT)
}

/// Changes a tracked file on disk and leaves it at that, so the hook has to take a copy.
fn unstaged(cwd: &Path) {
    let path = cwd.join("DECISIONS.md");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, format!("{text}\n")).unwrap();
}

/// Takes note of files that were only rewritten, as `git commit` does before it runs the hook.
fn settle(w: &World) {
    w.run_in(&w.repo(), "git", &["update-index", "-q", "--refresh"]);
}

/// Puts a `mktemp` in front that notes each copy the hook makes.
fn count_copies(w: &World) {
    let root = w.root.display();
    write_hook(
        &w.root.join("stub/mktemp"),
        format!("#!/bin/sh\necho copy >>'{root}/copies'\nexec '{root}/tools/mktemp' \"$@\"\n"),
        0o755,
    );
}

fn copies(w: &World) -> usize {
    fs::read_to_string(w.root.join("copies")).map_or(0, |t| t.lines().count())
}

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

fn stopped_at(ran: &Ran, file: &str) {
    assert_ne!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.err.contains(&format!("{file}:1: error:")),
        "{}",
        ran.both()
    );
}

fn went_through(ran: &Ran) {
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert_eq!(ran.both(), "");
}

// A copy takes time in a big repo, and without unstaged changes the disk says the same.
#[test]
fn with_nothing_unstaged_no_copy_is_made() {
    let w = started("nocopyneeded");
    write_hook(&w.root.join("stub/mktemp"), "#!/bin/sh\nexit 1\n", 0o755);
    w.write("src/a.py", "x = 2\n");
    w.git(&["add", "src/a.py"]);
    went_through(&commit_staged(&w, &[]));

    // Rewritten with the same content, which is not a change.
    let file = fs::File::options()
        .write(true)
        .open(w.repo().join("DECISIONS.md"))
        .unwrap();
    file.set_modified(std::time::UNIX_EPOCH).unwrap();
    went_through(&commit_staged(&w, &[]));

    w.write("src/a.py", broken());
    w.git(&["add", "src/a.py"]);
    let ran = commit_staged(&w, &[]);
    stopped_at(&ran, "src/a.py");
    assert!(!hinted(&ran), "{}", ran.both());
}

// What the commit will hold is what matters. Without CI, nothing else would catch it.
#[test]
fn what_is_staged_is_checked_and_not_what_is_on_disk() {
    let w = started("staged");
    count_copies(&w);
    w.write("src/a.py", broken());
    w.git(&["add", "src/a.py"]);
    w.write("src/a.py", "x = 1\n");
    let ran = commit_staged(&w, &[]);
    stopped_at(&ran, "src/a.py");
    assert!(hinted(&ran), "{}", ran.both());
    assert_eq!(copies(&w), 1);

    w.git(&["add", "src/a.py"]);
    w.write("src/a.py", broken());
    went_through(&commit_staged(&w, &[]));
    assert_eq!(copies(&w), 2);
}

#[test]
fn commit_all_and_commit_of_one_file_check_what_that_commit_holds() {
    let w = started("commita");
    count_copies(&w);
    w.write("src/a.py", broken());
    let ran = commit_staged(&w, &["-a"]);
    stopped_at(&ran, "src/a.py");
    assert!(!hinted(&ran), "{}", ran.both());
    assert_eq!(copies(&w), 0);
    w.write("src/a.py", "x = 1\n");
    w.git(&["add", "src/a.py"]);

    // A broken file that is staged but not part of this commit does not stop it.
    w.write("src/b.py", "y = 1\n");
    w.git(&["add", "src/b.py"]);
    went_through(&commit_staged(&w, &[]));
    // Naming the only file that changed needs no copy.
    w.write("src/b.py", "y = 2\n");
    went_through(&commit_staged(&w, &["--", "src/b.py"]));
    assert_eq!(copies(&w), 0);

    w.write("src/a.py", broken());
    w.git(&["add", "src/a.py"]);
    w.write("src/b.py", "y = 3\n");
    went_through(&commit_staged(&w, &["--", "src/b.py"]));
    assert_eq!(copies(&w), 1);

    w.write("src/b.py", broken());
    stopped_at(&commit_staged(&w, &["--", "src/b.py"]), "src/b.py");
    assert_eq!(copies(&w), 2);
    assert!(temp_left(&w).is_empty());
}

#[test]
fn a_project_whose_config_is_not_added_yet_is_let_through_and_told() {
    let w = repo("notadded");
    init(&w);
    w.write("src/bad.py", broken());
    w.git(&["add", "src/bad.py"]);
    let ran = commit_staged(&w, &[]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.err
            .contains("no precedent.toml is staged or committed, so nothing was checked."),
        "{}",
        ran.both()
    );
}

#[test]
fn names_with_spaces_links_and_worktrees_are_checked() {
    let w = started("names");
    count_copies(&w);
    unstaged(&w.repo());
    w.write("src/two words.py", broken());
    w.git(&["add", "src"]);
    stopped_at(&commit_staged(&w, &[]), "src/two words.py");
    w.git(&["rm", "-q", "-f", "src/two words.py"]);

    std::os::unix::fs::symlink("a.py", w.repo().join("src/link.py")).unwrap();
    w.git(&["add", "src/link.py"]);
    went_through(&commit_staged(&w, &[]));
    // A link to a file that the commit will not hold is broken in any fresh checkout.
    w.write("local.txt", "x\n");
    std::os::unix::fs::symlink("../local.txt", w.repo().join("src/out.py")).unwrap();
    w.git(&["add", "src/out.py"]);
    // On disk the target is there, and nothing unstaged means the disk is checked.
    w.git(&["checkout", "-q", "--", "DECISIONS.md"]);
    went_through(&commit_staged(&w, &[]));
    unstaged(&w.repo());
    w.write("src/other.py", "z = 1\n");
    w.git(&["add", "src/other.py"]);
    let before = copies(&w);
    let ran = commit_staged(&w, &[]);
    assert_ne!(ran.code, 0, "{}", ran.both());
    assert!(ran.err.contains("src/out.py"), "{}", ran.both());
    w.git(&["rm", "-q", "-f", "src/out.py"]);

    w.git(&["worktree", "add", "-q", "../a tree", "-b", "work"]);
    let tree = w.root.join("a tree");
    fs::write(tree.join("src/a.py"), broken()).unwrap();
    w.git_in(&tree, &["add", "src/a.py"]);
    fs::write(tree.join("src/a.py"), "x = 1\n").unwrap();
    let ran = w.run_in(&tree, "git", &["commit", "-q", "-m", "change"]);
    stopped_at(&ran, "src/a.py");
    assert!(hinted(&ran), "{}", ran.both());
    assert!(copies(&w) > before + 1);
    assert!(temp_left(&w).is_empty());
}

#[test]
fn a_repo_and_a_temporary_folder_with_spaces_in_their_names_work() {
    let w = World::new("spaced");
    let cwd = w.root.join("my repo");
    let temp = w.root.join("my temp");
    fs::create_dir_all(cwd.join("src")).unwrap();
    fs::create_dir(&temp).unwrap();
    w.git_in(&cwd, &["init", "-q", "-b", "trunk"]);
    fs::write(cwd.join("DECISIONS.md"), DECISIONS).unwrap();
    fs::write(cwd.join("src/a.py"), "x = 1\n").unwrap();
    assert_eq!(w.precedent_in(&cwd, &["init"]).code, 0);
    count_copies(&w);
    let commit = || {
        w.git_in(&cwd, &["add", "-A"]);
        unstaged(&cwd);
        let mut command = w.command("git", &cwd);
        command
            .env("TMPDIR", &temp)
            .args(["commit", "-q", "-m", "change"]);
        World::finish(command)
    };
    went_through(&commit());
    fs::write(cwd.join("src/bad.py"), broken()).unwrap();
    stopped_at(&commit(), "src/bad.py");
    assert_eq!(copies(&w), 2);
    assert_eq!(fs::read_dir(&temp).unwrap().count(), 0);
}

#[test]
fn the_hook_changes_nothing_and_leaves_no_folder_behind() {
    let w = started("nothing");
    let other = "x = 3\n".to_string();
    for (content, disk) in [
        ("x = 2\n".to_string(), other.clone()),
        (broken(), other),
        ("x = 4\n".to_string(), "x = 4\n".to_string()),
        (broken(), broken()),
    ] {
        w.write("src/a.py", &content);
        w.git(&["add", "src/a.py"]);
        w.write("src/a.py", &disk);
        let status = w.git(&["status", "--porcelain"]).out;
        let index = fs::read(w.repo().join(".git/index")).unwrap();
        let before = w.snapshot();
        w.run_in(&w.repo(), "sh", &[".git/hooks/pre-commit"]);
        assert_eq!(before, w.snapshot(), "{content}");
        assert_eq!(index, fs::read(w.repo().join(".git/index")).unwrap());
        assert_eq!(status, w.git(&["status", "--porcelain"]).out);
        assert!(temp_left(&w).is_empty(), "{content}");
    }
}

// No git command comes between the touch and the hook, since `git status` would take note of it.
// `git diff` would too, and write the index.
#[test]
fn the_hook_does_not_write_the_index_for_a_file_that_was_only_touched() {
    let w = started("touched");
    let file = fs::File::options()
        .write(true)
        .open(w.repo().join("DECISIONS.md"))
        .unwrap();
    file.set_modified(std::time::UNIX_EPOCH).unwrap();
    let index = fs::read(w.repo().join(".git/index")).unwrap();
    let ran = w.run_in(&w.repo(), "sh", &[".git/hooks/pre-commit"]);
    went_through(&ran);
    assert_eq!(index, fs::read(w.repo().join(".git/index")).unwrap());
}

#[test]
fn a_copy_that_cannot_be_made_stops_the_commit_and_says_so() {
    let w = started("nocopy");
    unstaged(&w.repo());
    let failed = |ran: Ran| {
        assert_ne!(ran.code, 0, "{}", ran.both());
        assert!(
            ran.err.contains("precedent: couldn't copy what is staged."),
            "{}",
            ran.both()
        );
        assert!(temp_left(&w).is_empty());
    };
    let mut command = w.command("git", &w.repo());
    command.env("TMPDIR", w.root.join("gone")).args([
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "change",
    ]);
    failed(World::finish(command));

    // A filter that fails when git writes the file out.
    w.git(&["config", "filter.broken.clean", "cat"]);
    w.git(&["config", "filter.broken.smudge", "exit 1"]);
    w.git(&["config", "filter.broken.required", "true"]);
    w.write(".gitattributes", "*.py filter=broken\n");
    w.git(&["add", "-A"]);
    unstaged(&w.repo());
    failed(commit_staged(&w, &[]));
}

/// Tests run as a background job start out ignoring `SIGINT`, and so would the hook.
fn heed_interrupts(command: &mut Command) {
    unsafe extern "C" {
        fn signal(number: i32, action: usize) -> usize;
    }
    // Safe: `signal` may be called between fork and exec. 2 is SIGINT, and 0 the default action.
    unsafe {
        command.pre_exec(|| {
            signal(2, 0);
            Ok(())
        });
    }
}

#[test]
fn a_hook_that_is_interrupted_removes_its_folder() {
    let w = started("killed");
    count_copies(&w);
    unstaged(&w.repo());
    write_hook(
        &w.root.join("stub/precedent"),
        "#!/bin/sh\nkill -INT 0\n",
        0o755,
    );
    let mut ran_in = 0;
    for shell in ["sh", "bash", "dash", "ksh", "zsh"] {
        if !w.root.join("tools").join(shell).exists() {
            println!("skipped {shell}, which isn't on this machine");
            continue;
        }
        // A signal to the whole process group, as Ctrl-C is, so the hook gets a group of its own.
        let mut command = w.command(shell, &w.repo());
        command.arg(".git/hooks/pre-commit").process_group(0);
        heed_interrupts(&mut command);
        let ran = World::finish(command);
        assert_ne!(ran.code, 0, "{shell}: {}", ran.both());
        ran_in += 1;
        assert_eq!(copies(&w), ran_in, "{shell} made no copy");
        // The shell can die of the signal before the copy is gone, so give it a moment.
        for _ in 0..50 {
            if temp_left(&w).is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(temp_left(&w).is_empty(), "{shell}");
    }
}

// The copy holds an empty folder where a submodule is, as a clone without submodules does. So a
// path inside one is read only while the disk is what gets checked.
#[test]
fn a_submodule_is_read_from_disk_and_does_not_stop_every_commit() {
    let w = repo("submodule");
    let sub = w.repo().join("lib");
    fs::create_dir_all(sub.join("code")).unwrap();
    w.git_in(&sub, &["init", "-q", "-b", "trunk"]);
    fs::write(sub.join("code/m.py"), "y = 1\n").unwrap();
    w.git_in(&sub, &["add", "-A"]);
    w.git_in(&sub, &["commit", "-q", "-m", "start"]);
    let config =
        |code: &str| format!("decisions = \"DECISIONS.md\"\ncode = [\"src\", \"{code}\"]\n");
    w.write("precedent.toml", config("lib/code"));
    init(&w);
    let ran = commit(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        w.git(&["ls-files", "--stage", "lib"])
            .out
            .starts_with("160000 "),
        "lib is not a submodule entry"
    );
    count_copies(&w);

    // Changes inside the submodule are not changes that could be staged here.
    fs::write(sub.join("code/m.py"), "y = 2\n").unwrap();
    went_through(&commit_staged(&w, &[]));
    fs::write(sub.join("code/m.py"), broken()).unwrap();
    stopped_at(&commit_staged(&w, &[]), "lib/code/m.py");
    assert_eq!(copies(&w), 0);

    w.write("precedent.toml", config("lib"));
    w.git(&["add", "precedent.toml"]);
    unstaged(&w.repo());
    went_through(&commit_staged(&w, &[]));
    assert_eq!(copies(&w), 1);
}

// This repo's own hook, run as git runs it, with a stand-in for the leak check.
#[test]
fn this_repos_hook_runs_the_leak_check_and_then_precedent() {
    let ours = include_str!("../.githooks/pre-commit");
    assert!(ours.contains(BLOCK), "not the block init writes");

    let w = repo("ourhook");
    w.write("precedent.toml", CONFIG);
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
