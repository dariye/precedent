//! `scripts/leak-check`: what it catches, and that it never reports a tree it couldn't check as
//! clean. Every value here is made up and put together as the test runs, so no file of this repo
//! holds anything the script would report.

mod common;

use common::Temp;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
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

/// Neither a committed `.gitattributes` nor the clone's own can hide a file.
#[test]
fn no_attribute_hides_a_file() {
    for (tag, file, attributes) in [
        ("binary", ".gitattributes", "* binary\n"),
        ("nodiff", ".gitattributes", "* -diff\n"),
        ("info-binary", ".git/info/attributes", "* binary\n"),
        ("info-nodiff", ".git/info/attributes", "* -diff\n"),
    ] {
        let t = repo(&format!("leak-attr-{tag}"));
        t.write(file, attributes);
        t.write("a.txt", format!("{}\n", made_up("ghp_")));
        git(&t, &["add", "-A"]);
        caught(&leak_check(&t, &[]), "a.txt");
        caught(&leak_check(&t, &["--staged"]), "a.txt");
    }
}

#[test]
fn a_clean_filter_is_not_run() {
    let t = repo("leak-filter");
    t.write("a.txt", format!("{}\n", made_up("ghp_")));
    t.write(".gitattributes", "* filter=x\n");
    git(&t, &["add", "-A"]);
    git(&t, &["config", "filter.x.clean", ": > ran; cat"]);
    caught(&leak_check(&t, &[]), "a.txt");
    caught(&leak_check(&t, &["--staged"]), "a.txt");
    caught(&leak_check(&t, &["a.txt"]), "a.txt");
    assert!(!t.path().join("ran").exists());
}

#[test]
fn any_name_is_read_and_shown() {
    let t = repo("leak-odd-names");
    let names = ["-n", "two\nlines.txt", "a:1:b.txt", "sub dir/-"];
    for name in names {
        t.write(name, format!("{}\n", made_up("ghp_")));
    }
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"], &names[..]] {
        let ran = leak_check(&t, args);
        for name in names {
            caught(&ran, name);
        }
    }
}

#[test]
fn an_allowed_line_is_not_reported() {
    let t = repo("leak-allow");
    let line = format!("public {}", made_up("ghp_"));
    t.write(".leak-allow", format!("{line}\n"));
    t.write("a.txt", format!("{line}\n"));
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let ran = leak_check(&t, args);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.all);
    }
}

#[test]
fn a_file_it_cannot_read_fails() {
    let t = repo("leak-unreadable");
    for name in ["a.txt", "a.png"] {
        t.write(name, "x\n");
        git(&t, &["add", "-A"]);
        let path = t.path().join(name);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        not_checked(&leak_check(&t, &[]));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    }
}

/// The real program of this name, from the PATH the tests run with.
fn real(program: &str) -> String {
    let out = Command::new("/bin/sh")
        .args(["-c", &format!("command -v {program}")])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// Runs the script with stand-ins first on PATH, each of which writes its name to a log before it
/// does `before` and runs the real program. The stand-ins are kept outside the repo's files.
fn with_stand_ins(t: &Temp, args: &[&str], before: &str) -> (Ran, usize) {
    let bin = t.path().join(".git/stand-ins");
    let log = t.path().join(".git/started");
    fs::create_dir_all(&bin).unwrap();
    let _ = fs::remove_file(&log);
    for program in [
        "git", "grep", "perl", "xargs", "sh", "cat", "mktemp", "rm", "mkdir", "paste", "readlink",
    ] {
        let path = bin.join(program);
        let script = format!(
            "#!/bin/sh\necho {program} >> '{}'\n{before}\nexec '{}' \"$@\"\n",
            log.display(),
            real(program)
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/leak-check");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let out = clean("/bin/bash", t)
        .arg(script)
        .args(args)
        .env("PATH", path)
        .output()
        .unwrap();
    let ran = Ran {
        code: out.status.code().unwrap_or(-1),
        all: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    };
    (ran, fs::read_to_string(&log).unwrap().lines().count())
}

// `xargs` doesn't pass on how grep ended, so the script has to.
#[test]
fn a_search_that_fails_is_not_clean() {
    let t = repo("leak-grep-fails");
    let (ran, _) = with_stand_ins(
        &t,
        &[],
        // Only the search: grep's own stand-in, given the option that prints names.
        "case \"${0##*/} $* \" in \"grep \"*\" -H \"*) exit 2 ;; esac",
    );
    not_checked(&ran);
}

/// The programs started don't grow with the number of files, only with the batches `xargs` makes.
#[test]
fn many_files_are_read_without_a_program_for_each() {
    let few = repo("leak-few");
    let many = repo("leak-many");
    for n in 0..5_000 {
        many.write(&format!("files/{n}.txt"), "nothing to see\n");
    }
    many.write("files/last.txt", format!("{}\n", made_up("ghp_")));
    git(&many, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let (ran, of_few) = with_stand_ins(&few, args, "");
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.all);
        let started = std::time::Instant::now();
        let (ran, of_many) = with_stand_ins(&many, args, "");
        caught(&ran, "files/last.txt");
        assert!(of_many <= of_few + 4, "{args:?}: {of_few} then {of_many}");
        // Far more than it takes, so that a slow machine doesn't fail it.
        assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
    }
}

#[test]
fn a_file_can_be_named_by_its_whole_path() {
    let t = repo("leak-whole-path");
    for name in ["-", "a.txt"] {
        t.write(name, format!("{}\n", made_up("ghp_")));
    }
    let whole = t.path().join("a.txt");
    let whole = whole.to_str().unwrap();
    let ran = leak_check(&t, &[whole, "-"]);
    caught(&ran, whole);
    caught(&ran, "-");
}

/// The patterns of the user's own file are grep's, word boundaries included.
#[test]
fn the_local_patterns_file_is_read_as_grep_reads_it() {
    let t = repo("leak-local");
    t.write(
        "no-home/.config/leak-check/patterns",
        "# made up\n\n\\bzanzibar\\b\n",
    );
    t.write("a.txt", "zanzibarian\n");
    git(&t, &["add", "a.txt"]);
    assert_eq!(leak_check(&t, &["a.txt"]).code, 0);
    t.write("a.txt", "from Zanzibar, then\n");
    caught(&leak_check(&t, &["a.txt"]), "a.txt");
}

/// Their offsets and sizes look like the numbers the script reports.
#[test]
fn images_and_pdfs_are_skipped_by_name_whatever_they_hold() {
    let t = repo("leak-by-name");
    let names = ["a.png", "b.jpg", "c.pdf"];
    for name in names {
        t.write(name, format!("{}\n", "7".repeat(12)));
    }
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let ran = leak_check(&t, args);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.all);
        assert!(ran.all.contains("3 binary files"), "{}", ran.all);
        for name in names {
            assert!(ran.all.contains(name), "{}", ran.all);
        }
    }
}

// GNU xargs runs its command once with no input, and grep would then read what it was given.
#[test]
fn with_nothing_to_read_no_search_is_started() {
    let t = repo("leak-nothing");
    git(&t, &["rm", "-q", "--cached", "clean.txt"]);
    for args in [&[][..], &["--staged"]] {
        let (ran, _) = with_stand_ins(&t, args, "");
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.all);
        let started = fs::read_to_string(t.path().join(".git/started")).unwrap();
        assert!(!started.lines().any(|l| l == "xargs"), "{started}");
    }
}

/// In the list of staged files a name follows its record, and may look like one.
#[test]
fn a_name_that_looks_like_a_record_does_not_move_the_contents() {
    let t = repo("leak-record-name");
    let out = clean("git", &t)
        .args(["hash-object", "clean.txt"])
        .output()
        .unwrap();
    let id = String::from_utf8(out.stdout).unwrap();
    t.write(&format!(":1 1 a {} x", id.trim()), "nothing to see\n");
    t.write("b.txt", format!("{}\n", made_up("ghp_")));
    git(&t, &["add", "-A"]);
    caught(&leak_check(&t, &["--staged"]), "b.txt");
}

/// Runs the script as a shell with these set would.
fn leak_check_in(t: &Temp, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/leak-check");
    let out = clean("/bin/bash", t)
        .arg(script)
        .args(args)
        .envs(env.iter().copied())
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

// A letter saved as one byte, as Latin-1 has it, is not valid UTF-8.
#[test]
fn a_line_that_is_not_valid_utf8_is_read() {
    let t = repo("leak-latin1");
    let mut line = b"caf\xe9 ".to_vec();
    line.extend_from_slice(format!("{}\n", made_up("ghp_")).as_bytes());
    t.write("a.txt", line);
    git(&t, &["add", "-A"]);
    let utf8 = [("LC_ALL", "en_US.UTF-8")];
    for args in [&[][..], &["--staged"]] {
        caught(&leak_check_in(&t, args, &utf8), "a.txt");
    }
    // A pattern holding such a byte is searched for the same way.
    t.write(".leak-patterns", b"zanzib\xe9r\n");
    t.write("b.txt", b"from zanzib\xe9r\n");
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        caught(&leak_check_in(&t, args, &utf8), "b.txt");
    }
}

#[test]
fn grep_options_of_the_users_shell_change_nothing() {
    let t = repo("leak-grep-options");
    t.write("a.txt", format!("{}\n", made_up("ghp_")));
    git(&t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        caught(&leak_check_in(&t, args, &[("GREP_OPTIONS", "-v")]), "a.txt");
    }
}

/// A replacement is the clone's own, and a commit still holds what is staged.
#[test]
fn a_replaced_object_is_read_as_it_is_staged() {
    let t = repo("leak-replaced");
    t.write("a.txt", format!("{}\n", made_up("ghp_")));
    git(&t, &["add", "-A"]);
    let id = |name: &str| {
        let out = clean("git", &t)
            .args(["hash-object", name])
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    git(&t, &["replace", &id("a.txt"), &id("clean.txt")]);
    caught(&leak_check(&t, &["--staged"]), "a.txt");
}

// git cat-file says an object is missing and still ends as if all had gone well.
#[test]
fn a_staged_file_git_cannot_read_is_not_clean() {
    let t = repo("leak-no-object");
    t.write("a.txt", format!("{}\n", made_up("ghp_")));
    t.write("b.txt", "also nothing to see\n");
    git(&t, &["add", "-A"]);
    let out = clean("git", &t)
        .args(["hash-object", "a.txt"])
        .output()
        .unwrap();
    let id = String::from_utf8(out.stdout).unwrap();
    let (folder, rest) = id.trim().split_at(2);
    fs::remove_file(t.path().join(".git/objects").join(folder).join(rest)).unwrap();
    not_checked(&leak_check(&t, &["--staged"]));
}

/// Every line of `a.txt` is reported, in the tree and as staged.
fn every_line_caught(t: &Temp, lines: &[String]) {
    t.write(
        "a.txt",
        lines.iter().map(|l| format!("{l}\n")).collect::<String>(),
    );
    git(t, &["add", "-A"]);
    for args in [&[][..], &["--staged"]] {
        let ran = leak_check_in(t, args, &[("LC_ALL", "en_US.UTF-8")]);
        assert_eq!(ran.code, 1, "{args:?}: {}", ran.all);
        for (n, line) in lines.iter().enumerate() {
            let at = format!("a.txt:{}:", n + 1);
            assert!(ran.all.contains(&at), "{args:?}: {line:?} {}", ran.all);
        }
    }
}

// Spaces that are easy to type, or to paste, without seeing that they aren't the usual one.
#[test]
fn a_value_after_a_space_outside_ascii_is_read() {
    let spaces = "\u{a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\
                  \u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}";
    let value = "Ab3dE".repeat(3);
    let lines: Vec<String> = spaces
        .chars()
        .flat_map(|space| {
            [
                format!("token:{space}{value}"),
                format!("password{space}={space}{value}"),
            ]
        })
        .collect();
    every_line_caught(&repo("leak-spaces"), &lines);
}
