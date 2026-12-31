//! The hooks `init` leaves alone (§23): what it says, and that not one byte changes.

mod common;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

fn repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w
}

fn write_hook(path: &Path, content: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Runs `init` twice in `cwd`. Both say the same about the hook, and only the config is new.
fn left_alone_in(w: &World, cwd: &Path, says: &str) -> Ran {
    let first = w.precedent_in(cwd, &["init"]);
    assert_eq!(first.code, 0, "{}", first.both());
    assert!(
        first.out.contains(says),
        "missing {says:?} in:\n{}",
        first.both()
    );
    let before = w.snapshot();
    let again = w.precedent_in(cwd, &["init"]);
    assert_eq!(again.code, 0, "{}", again.both());
    assert_eq!(before, w.snapshot(), "{}", again.both());
    assert!(again.out.contains(says), "{}", again.both());
    assert!(
        again.out.ends_with("Nothing changed.\n"),
        "{}",
        again.both()
    );
    first
}

/// Nothing that was in the repo or the home folder before is different after.
fn left_alone(w: &World, says: &str) -> Ran {
    let before = w.snapshot();
    let ran = left_alone_in(w, &w.repo(), says);
    let after = w.snapshot();
    for (path, was) in &before {
        // Folders gain the new files; their modes and every file must be as they were.
        assert_eq!(after.get(path), Some(was), "{} changed", path.display());
    }
    ran
}

/// The lines it printed to paste, without their indent.
fn pasted(ran: &Ran) -> String {
    let first = |l: &&str| l.trim_start().starts_with("# >>> precedent");
    let indent = ran
        .out
        .lines()
        .find(first)
        .map(|l| " ".repeat(l.len() - l.trim_start().len()))
        .unwrap_or_default();
    ran.out
        .lines()
        .skip_while(|l| !first(l))
        .map_while(|l| l.strip_prefix(indent.as_str()))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn a_hook_that_is_not_a_shell_script_is_left_alone() {
    let hooks = [
        "#!/usr/bin/env python3\nprint(1)\n",
        "#!/usr/bin/env fish\necho hi\n",
        "#!/usr/bin/fish\necho hi\n",
        "#!/bin/tcsh\necho hi\n",
        "#!/bin/csh\necho hi\n",
        "#!/usr/local/bin/pwsh\nWrite-Host hi\n",
        "#!/usr/bin/env -S node\n",
        "#!/usr/bin/env\n",
        "echo no first line\n",
        "",
        "\u{7f}ELF\n",
    ];
    for (i, content) in hooks.into_iter().enumerate() {
        let w = repo(&format!("notshell{i}"));
        write_hook(&w.repo().join(".git/hooks/pre-commit"), content);
        left_alone(
            &w,
            ".git/hooks/pre-commit isn't a shell script, so it was left alone. Make it run precedent check and stop the commit if that fails.\n",
        );
    }
}

// The other program would read the block as part of its own script, and every commit would stop.
#[test]
fn a_hook_that_passes_itself_to_another_program_is_left_alone() {
    let rest = [
        "\":\" //; exec node \"$0\" \"$@\"\n",
        "exec python3 \"$0\" \"$@\"\n",
        "'''exec' \"/path/python3\" \"$0\" \"$@\"\n' '''\nprint(1)\n",
        "\"exec\" \"/path/python3\" \"$0\" \"$@\"\nprint(1)\n",
        "\"\"\"exec\" \"/path/python3\" \"$0\" \"$@\" #\"\"\"\nprint(1)\n",
        "exec node \"${0}\" \"$@\"\n",
        "exec python3 $0 \"$@\"\n",
        "exec python3 \\\n  \"$0\" \"$@\"\n",
        "if true; then exec ruby -x \"$0\"; fi\n",
        "tail -n +5 \"$0\" | sh\nexit\n\necho hi\n",
        "sed '1,3d' \"$0\" | python3\nexit\n",
        "/usr/bin/awk 'NR>3' \"$0\" | perl\nexit\n",
        "eval \"$(head -n 9 \"$0\")\"\n",
        // Without `exec`: Python and Node both skip these first lines and read the rest.
        "\x27\x27\x27:\x27\n\"/path/python3\" \"$0\" \"$@\"\nexit $?\n\x27\x27\x27\nprint(1)\n",
        "\":\" //# ; node \"$0\" \"$@\"; exit $?\n",
        // Apostrophes in comments and in double quotes open nothing.
        "# don\x27t\npython3 \"$0\"\n# it\x27s\n",
        "echo \"don\x27t\"; node \"$0\"; echo \"it\x27s\"\n",
        // The path is kept, or given back, and may be passed on later.
        "me=\"$0\"\npython3 \"$me\"\n",
        "python3 \"$(readlink -f \"$0\")\"\n",
        "me=$(echo \"$0\")\npython3 \"$me\"\n",
        "python3 \"${0:-x}\"\n",
        "python3 \"${0#./}\"\n",
        // Things that aren't read, so the hook is left alone.
        "awk \x27{ print $0 }\x27 a.txt\ncat <<EOF\nhello\nEOF\n",
        "echo \"$0\n",
        "eval \"echo \\$0\"\n",
    ];
    for (i, rest) in rest.into_iter().enumerate() {
        let w = repo(&format!("itself{i}"));
        write_hook(
            &w.repo().join(".git/hooks/pre-commit"),
            format!("#!/bin/sh\n{rest}"),
        );
        let ran = left_alone(
            &w,
            ".git/hooks/pre-commit uses $0 in a way that could pass it to another program, so it was left alone. If another program reads the file, make that program run precedent check and stop the commit if it fails.\n    If only the shell reads it, paste these lines after the first line of .git/hooks/pre-commit:\n      # >>> precedent\n",
        );
        assert!(pasted(&ran).ends_with("# <<< precedent\n"), "{rest}");
    }
}

#[test]
fn part_of_the_block_is_not_completed_or_doubled() {
    let cases = [
        (
            "#!/bin/sh\n# >>> precedent\n",
            "has only part of the precedent block",
        ),
        (
            "#!/bin/sh\n# <<< precedent\n",
            "has only part of the precedent block",
        ),
        (
            "#!/bin/sh\n# <<< precedent\n# >>> precedent\n",
            "has the precedent marks more than once or in the wrong order",
        ),
        (
            "#!/bin/sh\n# >>> precedent\n# <<< precedent\n# >>> precedent\n# <<< precedent\n",
            "has the precedent marks more than once or in the wrong order",
        ),
    ];
    for (i, (content, says)) in cases.into_iter().enumerate() {
        let w = repo(&format!("part{i}"));
        write_hook(&w.repo().join(".git/hooks/pre-commit"), content);
        let ran = left_alone(&w, says);
        assert!(
            ran.out.contains("Delete the line that says \">>> precedent\" or \"<<< precedent\" and what belongs to it, then run precedent init again.\n"),
            "{}",
            ran.both()
        );
    }
}

/// The block as `init` writes it, marks and all.
fn the_block() -> String {
    let w = repo("theblock");
    w.init();
    w.read(".git/hooks/pre-commit")
        .strip_prefix("#!/bin/sh\n")
        .unwrap()
        .to_string()
}

#[test]
fn a_block_that_may_never_run_is_not_said_to_run() {
    let block = the_block();
    let late = "has the precedent block, but not right after the first line, so it may never run. Move it there.\n";
    let changed = "has the precedent marks, but not the lines precedent writes between them, so it may not run. Delete them, marks included, then run precedent init again.\n";
    let edited = block.replace("exit 1", "exit 0");
    let cases = [
        (format!("#!/bin/sh\nexit 0\n{block}"), late),
        (format!("#!/bin/sh\nnpm test\n\n{block}"), late),
        (
            "#!/bin/sh\n# >>> precedent\n# <<< precedent\n".to_string(),
            changed,
        ),
        (format!("#!/bin/sh\n{edited}"), changed),
    ];
    for (i, (content, says)) in cases.into_iter().enumerate() {
        let w = repo(&format!("misplaced{i}"));
        write_hook(&w.repo().join(".git/hooks/pre-commit"), content);
        let ran = left_alone(&w, &format!(".git/hooks/pre-commit {says}"));
        assert!(!ran.out.contains("already runs"), "{}", ran.both());
    }
}

#[test]
fn comments_blank_lines_and_other_folders_blocks_may_come_first() {
    let block = the_block();
    let other = "# >>> precedent in sub\nexit 1\n# <<< precedent in sub\n";
    let indented: String = block.lines().map(|l| format!("    {l}\n")).collect();
    for (i, content) in [
        format!("#!/bin/sh\n\n# Ours.\n{other}{block}npm test\n"),
        format!("#!/bin/sh\n{indented}"),
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo(&format!("placed{i}"));
        write_hook(&w.repo().join(".git/hooks/pre-commit"), content);
        left_alone(&w, ".git/hooks/pre-commit already runs precedent check.\n");
    }
}

#[test]
fn a_hook_that_is_a_link_is_left_alone_with_the_file_it_points_at() {
    let w = repo("link");
    let shared = w.root.join("home/shared-hook");
    write_hook(&shared, "#!/bin/sh\n:\n");
    fs::create_dir_all(w.repo().join(".git/hooks")).unwrap();
    symlink(&shared, w.repo().join(".git/hooks/pre-commit")).unwrap();
    let ran = left_alone(
        &w,
        ".git/hooks/pre-commit is a link to another file, so it was left alone.\n    Paste these lines after its first line:\n",
    );

    // Once the lines are pasted as told, it isn't asked for them again.
    write_hook(&shared, format!("#!/bin/sh\n{}:\n", pasted(&ran)));
    left_alone(&w, ".git/hooks/pre-commit already runs precedent check.\n");

    let w = repo("dangling");
    fs::create_dir_all(w.repo().join(".git/hooks")).unwrap();
    symlink("nowhere", w.repo().join(".git/hooks/pre-commit")).unwrap();
    left_alone(&w, "is a link to another file, so it was left alone.");
}

#[test]
fn windows_line_endings_are_left_alone() {
    for (i, content) in ["#!/bin/sh\r\necho\r\n", "#!/bin/sh\necho\r\n"]
        .into_iter()
        .enumerate()
    {
        let w = repo(&format!("crlf{i}"));
        write_hook(&w.repo().join(".git/hooks/pre-commit"), content);
        let ran = left_alone(
            &w,
            ".git/hooks/pre-commit has Windows line endings, so it was left alone.\n",
        );
        assert!(
            pasted(&ran).ends_with("# <<< precedent\n"),
            "{}",
            ran.both()
        );
    }
}

#[test]
fn husky_hooks_are_left_alone_and_its_own_file_is_named() {
    let w = repo("husky");
    write_hook(
        &w.repo().join(".husky/_/pre-commit"),
        "#!/usr/bin/env sh\n. \"$(dirname \"$0\")/h\"",
    );
    w.write(".husky/_/h", "#!/usr/bin/env sh\n");
    w.write(".husky/pre-commit", "npm test\n");
    w.git(&["config", "core.hooksPath", ".husky/_"]);
    let ran = left_alone(
        &w,
        "Husky rewrites its hooks on every install, so the hook was left alone.\n    Paste these lines at the top of .husky/pre-commit, or create that file with them:\n",
    );
    w.write(".husky/pre-commit", format!("{}npm test\n", pasted(&ran)));
    left_alone(&w, ".husky/pre-commit already runs precedent check.\n");
}

const HUSKY_LATER: &str = "This repo has a .husky folder. Once husky is set up, git stops using this hook. Run precedent init again then.\n";

// A fresh clone, before `npm install`: git still uses its own hooks, and soon won't.
#[test]
fn a_husky_repo_that_is_not_set_up_yet_is_told_that_the_hook_will_stop_running() {
    let w = repo("huskylater");
    w.write(".husky/pre-commit", "npm test\n");
    let ran = w.init();
    assert!(
        ran.out
            .contains("✓ .git/hooks/pre-commit  runs precedent check before each commit\n"),
        "{}",
        ran.both()
    );
    assert!(ran.out.contains(HUSKY_LATER), "{}", ran.both());
    let again = w.init();
    assert!(again.out.contains("already runs"), "{}", again.both());
    assert!(again.out.contains(HUSKY_LATER), "{}", again.both());

    // Hooks kept in `.husky` itself stay the ones git uses.
    let w = repo("huskyold");
    w.write(".husky/pre-commit", "#!/bin/sh\nnpm test\n");
    w.git(&["config", "core.hooksPath", ".husky"]);
    let ran = w.init();
    assert!(!ran.out.contains("Once husky"), "{}", ran.both());
}

// `.husky/_` is not in git, so it can be cleaned away while git still points at it.
#[test]
fn husky_is_known_by_its_folder_even_when_its_files_are_gone() {
    let w = repo("huskygone");
    w.git(&["config", "core.hooksPath", ".husky/_"]);
    let ran = left_alone(
        &w,
        "Husky rewrites its hooks on every install, so the hook was left alone.\n    Paste these lines at the top of .husky/pre-commit, or create that file with them:\n",
    );
    assert!(!w.has(".husky"), "{}", ran.both());
}

#[test]
fn a_hooks_folder_outside_the_repo_is_left_alone() {
    let outside = "outside this repo, so they were left alone.\n";

    let w = repo("homepath");
    write_hook(&w.root.join("home/shared/pre-commit"), "#!/bin/sh\n:\n");
    w.git(&["config", "core.hooksPath", "~/shared"]);
    let ran = left_alone(&w, outside);
    let shown = format!(
        "paste these lines after the first line of {}:",
        w.root.join("home/shared/pre-commit").display()
    );
    assert!(ran.out.contains(&shown), "{}", ran.both());

    let w = repo("beside");
    w.git(&["config", "core.hooksPath", "../other"]);
    let ran = left_alone(&w, outside);
    assert!(
        ran.out
            .contains("with #!/bin/sh as its first line, make it executable, and add these lines:"),
        "{}",
        ran.both()
    );
    assert!(!w.root.join("other").exists());

    // The hooks folder is a link, so the file in it isn't one.
    let w = repo("linkedfolder");
    write_hook(&w.root.join("home/shared/pre-commit"), "#!/bin/sh\n:\n");
    fs::remove_dir_all(w.repo().join(".git/hooks")).ok();
    symlink(w.root.join("home/shared"), w.repo().join(".git/hooks")).unwrap();
    left_alone(&w, outside);

    let w = repo("devnull");
    w.git(&["config", "core.hooksPath", "/dev/null"]);
    left_alone(
        &w,
        "/dev/null isn't a folder, so git runs no hooks from it. No hook was added.\n",
    );
}

#[test]
fn a_hooks_folder_linked_to_a_folder_in_the_repo_is_inside_it() {
    let w = repo("linkedin");
    fs::create_dir(w.repo().join("myhooks")).unwrap();
    fs::remove_dir_all(w.repo().join(".git/hooks")).ok();
    symlink(w.repo().join("myhooks"), w.repo().join(".git/hooks")).unwrap();
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(w.has("myhooks/pre-commit"), "{}", ran.both());
}

#[test]
fn a_hook_that_is_not_a_file_is_left_alone_and_never_opened() {
    let w = repo("folderhook");
    fs::create_dir_all(w.repo().join(".git/hooks/pre-commit")).unwrap();
    left_alone(
        &w,
        ".git/hooks/pre-commit isn't a file, so it was left alone.\n",
    );
}

#[test]
fn inside_gits_own_folder_nothing_is_written() {
    let says = "precedent: there are no working files here, so nothing was written. Run precedent init in a checkout.\n";
    let w = repo("dotgit");
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["clone", "-q", "--bare", ".", "../bare.git"]);
    // A common layout for worktrees: the folder above them points at a bare repo.
    w.git(&["clone", "-q", "--bare", ".", "../proj/.bare"]);
    fs::write(w.root.join("proj/.git"), "gitdir: ./.bare\n").unwrap();
    for folder in [
        w.root.join("proj"),
        w.repo().join(".git"),
        w.repo().join(".git/hooks"),
        w.root.join("bare.git"),
    ] {
        let before: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        let ran = w.precedent_in(&folder, &["init", "--beads"]);
        assert_eq!(ran.code, 2, "{}", ran.both());
        assert_eq!((ran.out.as_str(), ran.err.as_str()), ("", says));
        let after: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(before, after);
    }
}

#[test]
fn a_hook_that_cannot_be_read_is_left_alone_and_says_why() {
    let w = repo("unreadablehook");
    let hook = w.repo().join(".git/hooks/pre-commit");
    write_hook(&hook, "#!/bin/sh\n");
    let lock = |mode| fs::set_permissions(&hook, fs::Permissions::from_mode(mode)).unwrap();
    lock(0o000);
    let ran = w.init();
    lock(0o755);
    assert!(
        ran.out.contains(
            ".git/hooks/pre-commit can't be read (permission denied), so it was left alone.\n"
        ),
        "{}",
        ran.both()
    );
}

// Opening a named pipe waits for a writer that never comes.
#[test]
fn a_named_pipe_as_a_hook_is_never_opened() {
    let w = repo("pipehook");
    fs::create_dir_all(w.repo().join(".git/hooks")).unwrap();
    let made = w.run_in(&w.repo(), "mkfifo", &[".git/hooks/pre-commit"]);
    assert_eq!(made.code, 0, "{}", made.both());
    let mut command = w.command("precedent", &w.repo());
    command
        .arg("init")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut init = command.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while init.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            init.kill().unwrap();
            init.wait().unwrap();
            panic!("init is stuck reading the pipe");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let ran = w.init();
    assert!(
        ran.out
            .contains(".git/hooks/pre-commit isn't a file, so it was left alone.\n"),
        "{}",
        ran.both()
    );
}

#[test]
fn a_hooks_folder_that_is_a_link_to_nowhere_outside_is_left_alone() {
    let w = repo("deadhooks");
    fs::remove_dir_all(w.repo().join(".git/hooks")).ok();
    symlink(w.root.join("home/gone/hooks"), w.repo().join(".git/hooks")).unwrap();
    left_alone(&w, "outside this repo, so they were left alone.\n");
    assert!(!w.root.join("home/gone").exists());
}

#[test]
fn a_broken_repo_is_not_called_no_repo() {
    let w = World::new("brokenrepo");
    w.write(".git", "gitdir: /nowhere/at/all\n");
    let ran = left_alone(
        &w,
        "The hook was left alone because git couldn't read this repo.\n",
    );
    // Ours first, then git's, named as git's. Its words differ from one version to the next, so
    // they are asked for rather than written down here.
    let git = w.run_in(&w.repo(), "git", &["rev-parse", "--is-inside-work-tree"]);
    assert!(!git.err.trim().is_empty(), "{}", git.both());
    let expected = format!(
        "The hook was left alone because git couldn't read this repo.\n    Git said: {}\n",
        git.err.trim()
    );
    assert!(ran.out.contains(&expected), "{}", ran.both());
    assert!(!ran.out.contains("This isn't a git repo"), "{}", ran.both());

    let w = repo("nogit");
    fs::remove_file(w.root.join("tools/git")).unwrap();
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(ran.out.contains("git couldn't be run"), "{}", ran.both());
    assert!(
        ran.out
            .contains("The hook was left alone because git couldn't read this repo."),
        "{}",
        ran.both()
    );
}

/// Stops the commit for a broken citation in `folder`, and lets a clean one through.
fn printed_lines_work(w: &World, folder: &str) {
    let commit = || {
        w.git(&["add", "-A"]);
        w.run_in(
            &w.repo(),
            "git",
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )
    };
    let clean = commit();
    assert_eq!(clean.code, 0, "{}", clean.both());
    assert!(!clean.both().contains("precedent"), "{}", clean.both());
    w.write(&format!("{folder}/src/bad.py"), format!("# See §{}\n", 99));
    let stopped = commit();
    assert_ne!(stopped.code, 0, "{}", stopped.both());
    assert!(
        stopped.err.contains("src/bad.py:1: error:"),
        "{}",
        stopped.both()
    );
    fs::remove_file(w.repo().join(folder).join("precedent.toml")).unwrap();
    let none = commit();
    assert_eq!(none.code, 0, "{}", none.both());
    assert!(none.err.contains("nothing was checked"), "{}", none.both());
}

#[test]
fn in_a_subfolder_the_hook_is_left_and_the_printed_lines_check_that_folder() {
    for (i, folder) in ["sub", "tool's \"own\" $HOME folder"]
        .into_iter()
        .enumerate()
    {
        let w = World::new(&format!("sub{i}"));
        w.git_init();
        w.write(&format!("{folder}/DECISIONS.md"), DECISIONS);
        w.write(&format!("{folder}/src/a.py"), "x = 1\n");
        let hook = w.repo().join(".git/hooks/pre-commit");
        write_hook(&hook, "#!/bin/sh\necho old >> ran\n");
        let cwd = w.repo().join(folder);
        let ran = left_alone_in(
            &w,
            &cwd,
            "This folder is inside a bigger git repo, so the pre-commit hook was left alone.\n",
        );
        let shown = format!(
            "add these lines after the first line of {}:",
            hook.display()
        );
        assert!(ran.out.contains(&shown), "{}", ran.both());
        assert_eq!(
            fs::read_to_string(&hook).unwrap(),
            "#!/bin/sh\necho old >> ran\n"
        );

        write_hook(
            &hook,
            format!("#!/bin/sh\n{}echo old >> ran\n", pasted(&ran)),
        );
        let again = w.precedent_in(&cwd, &["init"]);
        assert!(
            again.out.contains("already runs precedent check."),
            "{}",
            again.both()
        );
        printed_lines_work(&w, folder);
    }
}

// The lines for a subfolder are not the block for the top, so the top still gets its own.
#[test]
fn the_top_of_the_repo_is_not_fooled_by_a_subfolders_lines() {
    let w = repo("topsub");
    let hook = w.repo().join(".git/hooks/pre-commit");
    write_hook(
        &hook,
        "#!/bin/sh\n# >>> precedent in sub\n:\n# <<< precedent in sub\n",
    );
    let ran = w.init();
    assert!(
        ran.out.contains("runs precedent check before each commit"),
        "{}",
        ran.both()
    );
}

#[test]
fn a_subfolder_with_no_hook_says_how_to_make_one() {
    let w = World::new("subnone");
    w.git_init();
    w.write("sub/DECISIONS.md", DECISIONS);
    let cwd = w.repo().join("sub");
    let ran = left_alone_in(
        &w,
        &cwd,
        "with #!/bin/sh as its first line, make it executable, and add these lines:",
    );
    assert!(!w.has(".git/hooks/pre-commit"), "{}", ran.both());
}

#[test]
fn a_subfolders_block_stops_failing_commits_and_keeps_later_lines_at_the_repo_top() {
    for (i, folder) in ["sub", "tool's \"own\" $HOME folder"]
        .into_iter()
        .enumerate()
    {
        let w = World::new(&format!("sub-cwd-{i}"));
        w.git_init();
        w.write(&format!("{folder}/DECISIONS.md"), DECISIONS);
        w.write(&format!("{folder}/src/a.py"), "x = 1\n");
        let hook = w.repo().join(".git/hooks/pre-commit");
        write_hook(&hook, "#!/bin/sh -eu\npwd >> hook-cwd\n");
        let cwd = w.repo().join(folder);
        let ran = w.precedent_in(&cwd, &["init"]);
        assert_eq!(ran.code, 0, "{}", ran.both());
        let block = pasted(&ran);
        assert!(
            block.contains("&& precedent check) >/dev/null 2>&1; then\n"),
            "{block}"
        );
        write_hook(&hook, format!("#!/bin/sh -eu\n{block}pwd >> hook-cwd\n"));

        let commit = || {
            w.git(&["add", "-A"]);
            w.run_in(
                &w.repo(),
                "git",
                &["commit", "-q", "--allow-empty", "-m", "change"],
            )
        };

        // A passing check leaves the shell in the repo's top folder for later lines in the hook.
        let clean = commit();
        assert_eq!(clean.code, 0, "{}", clean.both());
        assert!(!w.has(&format!("{folder}/hook-cwd")));
        assert_eq!(
            w.read("hook-cwd").trim_end(),
            w.repo().display().to_string()
        );

        // A failing check in the subfolder stops the commit, prints the stopped line, and runs
        // nothing after the block.
        w.write(&format!("{folder}/src/bad.py"), format!("# See §{}\n", 99));
        let stopped = commit();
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
        assert_eq!(
            w.git(&["rev-list", "--count", "HEAD"]).out.trim(),
            "1",
            "failing subfolder check must not create a commit"
        );
        assert_eq!(
            w.read("hook-cwd").lines().count(),
            1,
            "later hook lines must not run when the subfolder check fails"
        );
    }
}
