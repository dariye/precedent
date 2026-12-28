//! `scripts/leak-check`: what it catches, and that it never reports a tree it couldn't check as
//! clean. Every value here is made up and put together as the test runs, so no file of this repo
//! holds anything the script would report.

mod common;

use common::Temp;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

struct Ran {
    code: i32,
    all: String,
}

/// A command that sees none of this machine's git settings or leak patterns, nor the repo a git
/// hook may point at.
fn clean(program: &str, t: &Temp) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(t.path())
        .env("HOME", t.path().join("no-home"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CEILING_DIRECTORIES", t.path().parent().unwrap());
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
    ] {
        command.env_remove(name);
    }
    command
}

fn leak_check(t: &Temp, args: &[&str]) -> Ran {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/leak-check");
    let out = clean("/bin/bash", t)
        .arg(script)
        .args(args)
        .output()
        .unwrap();
    Ran {
        code: out.status.code().unwrap_or(-1),
        all: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

fn git(t: &Temp, args: &[&str]) {
    let out = clean("git", t).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn repo(tag: &str) -> Temp {
    let t = Temp::new(tag);
    git(&t, &["init", "-q"]);
    t.write("clean.txt", "nothing to see\n");
    git(&t, &["add", "-A"]);
    t
}

/// Something shaped like a secret of the kind that starts with `start`.
fn made_up(start: &str) -> String {
    format!("{start}{}", "Ab3dE".repeat(8))
}

fn caught(ran: &Ran, file: &str) {
    assert_eq!(ran.code, 1, "{}", ran.all);
    assert!(ran.all.contains(&format!("{file}:1:")), "{}", ran.all);
}

#[test]
fn a_tree_with_nothing_in_it_to_report_is_clean() {
    let t = repo("leak-clean");
    for args in [&[][..], &["--staged"], &["clean.txt"]] {
        let ran = leak_check(&t, args);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.all);
        assert!(ran.all.contains("leak-check: clean"), "{}", ran.all);
    }
}

#[test]
fn each_kind_of_planted_secret_is_caught() {
    let key = ["BEGIN", "ENCRYPTED", "PRIVATE", "KEY"].join(" ");
    for (tag, secret) in [
        ("classic", made_up("ghp_")),
        ("fine", made_up(&["github", "pat", ""].join("_"))),
        ("npm", made_up(&["npm", ""].join("_"))),
        ("crates", made_up("cio")),
        ("key", format!("-----{key}-----")),
    ] {
        let t = repo(&format!("leak-{tag}"));
        t.write("a.txt", format!("{secret}\n"));
        git(&t, &["add", "-A"]);
        caught(&leak_check(&t, &[]), "a.txt");
        caught(&leak_check(&t, &["--staged"]), "a.txt");
    }
}

#[test]
fn a_repos_own_patterns_add_to_the_defaults() {
    for (tag, patterns) in [("own", "zanzibar\n"), ("empty", ""), ("blank", "\n# x\n\n")] {
        let t = repo(&format!("leak-patterns-{tag}"));
        t.write(".leak-patterns", patterns);
        git(&t, &["add", "-A"]);
        let ran = leak_check(&t, &[]);
        assert_eq!(ran.code, 0, "{tag}: {}", ran.all);
        t.write("a.txt", format!("{}\n", made_up("ghp_")));
        git(&t, &["add", "-A"]);
        caught(&leak_check(&t, &[]), "a.txt");
    }
    let t = repo("leak-patterns-word");
    t.write(".leak-patterns", "zanzibar\n");
    t.write("a.txt", "from zanzibar\n");
    git(&t, &["add", "-A"]);
    caught(&leak_check(&t, &[]), "a.txt");
}

/// It couldn't check, so it says so and doesn't call anything clean.
fn not_checked(ran: &Ran) {
    assert_ne!(ran.code, 0, "{}", ran.all);
    assert!(!ran.all.contains("leak-check: clean"), "{}", ran.all);
}

#[test]
fn a_broken_pattern_fails() {
    let t = repo("leak-broken");
    t.write(".leak-patterns", "(\n");
    not_checked(&leak_check(&t, &[]));
    // With nothing staged there is no file to search, and it still fails.
    git(&t, &["rm", "-q", "--cached", "clean.txt"]);
    not_checked(&leak_check(&t, &["--staged"]));
}

#[test]
fn outside_a_git_repository_it_fails() {
    let t = Temp::new("leak-outside");
    t.write("a.txt", "x\n");
    not_checked(&leak_check(&t, &[]));
    not_checked(&leak_check(&t, &["a.txt"]));
}

#[test]
fn a_list_git_cannot_make_fails() {
    let t = repo("leak-index");
    t.write(".git/index", "not an index\n");
    not_checked(&leak_check(&t, &[]));
    not_checked(&leak_check(&t, &["--staged"]));
}

#[test]
fn a_named_file_that_is_not_there_fails() {
    let t = repo("leak-missing");
    not_checked(&leak_check(&t, &["gone.txt"]));
}

#[test]
fn a_file_staged_and_then_deleted_is_still_checked() {
    let t = repo("leak-deleted");
    t.write("a.txt", format!("{}\n", made_up("ghp_")));
    git(&t, &["add", "-A"]);
    fs::remove_file(t.path().join("a.txt")).unwrap();
    caught(&leak_check(&t, &["--staged"]), "a.txt");
}

/// A file that starts as text is read to its end, whatever bytes come later. GNU grep stops
/// showing matches after a zero byte unless it is told the file is text.
#[test]
fn a_secret_after_a_zero_byte_far_into_a_text_file_is_caught() {
    let t = repo("leak-late-zero");
    let mut text = "nothing to see\n".repeat(5_000).into_bytes();
    text.extend_from_slice(b"\0\0\n");
    text.extend_from_slice(format!("{}\n", made_up("ghp_")).as_bytes());
    t.write("a.txt", text);
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let ran = leak_check(&t, args);
        assert_eq!(ran.code, 1, "{}", ran.all);
        assert!(ran.all.contains("a.txt:5002:"), "{}", ran.all);
    }
}

/// Git calls a file binary when it has a zero byte in its first 8000, and nothing else decides:
/// not a zero byte just after those, and not what `.gitattributes` says about the file.
#[test]
fn git_says_what_is_binary_from_the_first_bytes_alone() {
    let t = repo("leak-gits-rule");
    let mut text = "x\n".repeat(4_500).into_bytes();
    text.extend_from_slice(b"\0\n");
    text.extend_from_slice(format!("{}\n", made_up("ghp_")).as_bytes());
    t.write("late.txt", text);
    t.write(".gitattributes", "marked.txt binary -diff\n");
    t.write("marked.txt", format!("{}\n", made_up("ghp_")));
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"], &["late.txt", "marked.txt"]] {
        let ran = leak_check(&t, args);
        assert_eq!(ran.code, 1, "{args:?}: {}", ran.all);
        assert!(ran.all.contains("late.txt:4502:"), "{}", ran.all);
        assert!(ran.all.contains("marked.txt:1:"), "{}", ran.all);
    }
}

#[test]
fn names_with_spaces_and_letters_outside_ascii_are_read() {
    let t = repo("leak-names");
    let names = ["two words.txt", "r\u{e9}sum\u{e9}.txt", "a\"b.txt"];
    for name in names {
        t.write(name, format!("{}\n", made_up("ghp_")));
    }
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let ran = leak_check(&t, args);
        for name in names {
            caught(&ran, name);
        }
    }
}

#[test]
fn where_a_link_points_is_checked() {
    let t = repo("leak-link");
    let home = format!("/{}/someone/notes", "Users");
    symlink(&home, t.path().join("notes")).unwrap();
    git(&t, &["add", "-A"]);
    caught(&leak_check(&t, &[]), "notes");
    caught(&leak_check(&t, &["--staged"]), "notes");
}

#[test]
fn files_it_does_not_read_are_counted_and_named() {
    let t = repo("leak-binary");
    t.write("blob.bin", [0u8, 1, 2, 0]);
    t.write("shot.png", [0u8, 3]);
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let ran = leak_check(&t, args);
        assert_eq!(ran.code, 0, "{}", ran.all);
        assert!(ran.all.contains("2 binary files"), "{}", ran.all);
        assert!(ran.all.contains("blob.bin"), "{}", ran.all);
        assert!(ran.all.contains("shot.png"), "{}", ran.all);
    }
}
