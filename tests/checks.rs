//! Cases that need their own folder: bad config, missing and unreadable files, which files are read.
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Temp, copy_dir, examples_dir, run, run_with_home, scanned_rows};
use precedent::{Finding, Level, check};

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

fn decision(n: u32) -> String {
    format!("§{n}")
}

fn rfc(n: &str) -> String {
    format!("RFC {n}")
}

/// A small repo with one decision and one code folder.
fn repo(extra: &[(&str, &str)]) -> Temp {
    let t = Temp::new("repo");
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    t.write("DECISIONS.md", DECISIONS);
    t.write("src/a.py", "x = 1\n");
    for (path, content) in extra {
        t.write(path, content);
    }
    t
}

fn findings(t: &Temp) -> Vec<Finding> {
    check(t.path()).unwrap().findings
}

fn one(found: &[Finding], kind: &str, file: &str) {
    assert_eq!(
        found.len(),
        1,
        "expected one {kind} in {file}, got {found:#?}"
    );
    assert_eq!(found[0].kind, kind);
    assert_eq!(found[0].file, file);
}

// A pass is never called proof that the code follows a decision (§7).
#[test]
fn a_repo_with_nothing_wrong_passes() {
    let t = repo(&[]);
    assert!(findings(&t).is_empty());
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    assert!(out.out.contains("The links and records hold up."));
    assert!(
        !out.out.contains("follows"),
        "a pass must never claim the code follows a decision"
    );
}

// A config that can't be used stops `check` (§8).
#[test]
fn a_config_that_cannot_be_used_stops_with_exit_code_2() {
    let cases: [(&str, Option<&str>, &str); 9] = [
        ("no precedent.toml", None, "precedent.toml"),
        ("broken toml", Some("decisions = "), "precedent.toml"),
        (
            "an unknown key",
            Some("decisions = \"DECISIONS.md\"\ndecison = \"x\"\n"),
            "decison",
        ),
        ("no decisions key", Some("code = [\"src\"]\n"), "decisions"),
        (
            "a list where a path goes",
            Some("decisions = [\"DECISIONS.md\"]\n"),
            "decisions",
        ),
        (
            "an absolute path",
            Some("decisions = \"/etc/hosts\"\n"),
            "decisions lists /etc/hosts, which is an absolute path",
        ),
        (
            "a path that goes up",
            Some("decisions = \"DECISIONS.md\"\ncode = [\"src\", \"../outside\"]\n"),
            "code lists ../outside",
        ),
        (
            "a path that goes up in the middle",
            Some("decisions = \"DECISIONS.md\"\nignore = [\"src/../src\"]\n"),
            "ignore lists src/../src",
        ),
        (
            "a path where a list goes",
            Some("decisions = \"DECISIONS.md\"\ncode = \"src\"\n"),
            "code",
        ),
    ];
    for (what, config, mention) in cases {
        let t = repo(&[]);
        match config {
            Some(text) => t.write("precedent.toml", text),
            None => std::fs::remove_file(t.path().join("precedent.toml")).unwrap(),
        }
        let err = check(t.path())
            .err()
            .unwrap_or_else(|| panic!("{what}: should not run"));
        assert!(
            err.contains(mention),
            "{what}: {err:?} should mention {mention:?}"
        );
        let out = run(t.path(), &["check"]);
        assert_eq!(out.code, 2, "{what}: exit code, {}{}", out.out, out.err);
        assert!(out.err.contains(mention), "{what}: stderr {:?}", out.err);
    }
}

// A missing record path is one error (§10).
#[test]
fn a_missing_decisions_file_is_one_error_and_hides_what_depends_on_it() {
    let t = repo(&[("src/b.py", &format!("# {}\n", decision(99)))]);
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    one(&findings(&t), "missing-path", "precedent.toml");
}

// A missing record path is one error (§10).
#[test]
fn a_missing_rfcs_folder_is_one_error_and_hides_what_depends_on_it() {
    let t = repo(&[("src/b.py", &format!("# {}\n", rfc("0099")))]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    one(&findings(&t), "missing-path", "precedent.toml");
}

// A missing record path is one error (§10).
#[test]
fn a_missing_rules_file_is_one_error() {
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\n",
    );
    one(&findings(&t), "missing-path", "precedent.toml");
}

// With no `rfcs` key, citing an RFC is an error (§10).
#[test]
fn citing_an_rfc_with_no_rfcs_key_is_an_error_that_says_so() {
    let t = repo(&[("src/b.py", &format!("# {}\n", rfc("0012")))]);
    let found = findings(&t);
    one(&found, "unknown-rfc", "src/b.py");
    assert!(
        found[0].problem.contains("no RFC folder"),
        "{}",
        found[0].problem
    );
    assert_eq!(found[0].line, Some(1));
}

// The summary says which keys were left out (§8).
#[test]
fn keys_left_out_are_named_in_the_summary() {
    let t = repo(&[]);
    let out = run(t.path(), &["check"]);
    assert!(
        out.out
            .contains("Not listed in precedent.toml: rules, rfcs, tests, ignore."),
        "{}",
        out.out
    );
}

// A record that isn't text is an error (§8).
#[test]
fn a_zero_byte_in_the_rules_decisions_or_an_rfc_is_an_error() {
    let bad = b"## 1. Loan length: **two weeks**\0\n";
    let t = repo(&[
        ("PRODUCT.md", "# Rules\n"),
        ("rfcs/README.md", "| RFC |\n| --- |\n| 0001 |\n"),
        ("rfcs/0001-a.md", "- **Status**: Draft\n"),
    ]);
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    for file in ["PRODUCT.md", "DECISIONS.md", "rfcs/0001-a.md"] {
        let t2 = Temp::new("zero");
        copy_dir(t.path(), t2.path());
        t2.write(file, bad);
        // One finding and no more: nothing is said about what couldn't be read.
        let found = findings(&t2);
        one(&found, "unreadable-file", file);
        assert_eq!(found[0].level, Level::Error, "{file}");
    }
}

// A code file that isn't text is skipped and counted (§8).
#[test]
fn a_zero_byte_in_code_is_skipped_and_counted_not_an_error() {
    let t = repo(&[]);
    t.write("src/blob.dat", b"a\0 see \xc2\xa7999");
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.out);
    assert!(out.out.contains("1 file that isn't text"), "{}", out.out);
}

// A code or test file that isn't UTF-8 is skipped and counted, as a zero byte is (§8).
#[test]
fn text_that_is_not_utf8_is_skipped_in_code_and_tests() {
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\ntests = [\"tests\"]\n",
    );
    t.write("src/old.py", b"# caf\xe9 \xa7999\n");
    t.write("tests/key.der", b"\x30\x82\xff\xfe");
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.out);
    assert!(out.out.contains("2 files that aren't text"), "{}", out.out);
    assert!(
        scanned_rows(&out.out).contains(&"src 0 citations 1 file".to_string()),
        "{}",
        out.out
    );
}

// In a record it stays an error, because a record is always meant to be read (§8).
#[test]
fn text_that_is_not_utf8_is_an_error_in_a_record() {
    let t = repo(&[]);
    t.write("PRODUCT.md", b"# caf\xe9\n");
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\n",
    );
    let found = findings(&t);
    one(&found, "unreadable-file", "PRODUCT.md");
    assert_eq!(
        found[0].problem,
        "The file can't be read: it isn't valid UTF-8, so a citation in it can't be read."
    );
    assert_eq!(
        found[0].fix,
        "Save it as UTF-8 text, or take it out of precedent.toml."
    );
}

// A file that can't be opened says what to do about that, not about its encoding (§18).
#[test]
fn a_code_file_that_cannot_be_opened_says_to_fix_or_ignore_it() {
    use std::os::unix::fs::PermissionsExt;
    let t = repo(&[("src/locked.py", "x = 1\n")]);
    let locked = t.path().join("src/locked.py");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        return; // running as root
    }
    let found = findings(&t);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    one(&found, "unreadable-file", "src/locked.py");
    assert_eq!(
        found[0].fix,
        "Fix its permissions or remove it, or add it to ignore in precedent.toml."
    );
}

// Each file is read once (§8).
#[test]
fn a_file_under_both_code_and_tests_is_read_once() {
    let t = repo(&[("src/b.py", &format!("# {}\n", decision(99)))]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\ntests = [\"src\"]\n",
    );
    one(&findings(&t), "unknown-decision", "src/b.py");
}

// The same files always give the same result (§7).
#[test]
fn the_same_files_always_give_the_same_output() {
    let repo = examples_dir().join("two-unknown-decisions").join("repo");
    let first = run(&repo, &["check"]);
    for _ in 0..5 {
        let again = run(&repo, &["check"]);
        assert_eq!(first.out, again.out);
    }
    assert_eq!(first.code, 1);
}

// `check` counts what it left out (§8).
#[test]
fn clean_variations_passes_outside_any_git_repo_and_counts_what_it_left_out() {
    let t = Temp::new("variations");
    copy_dir(
        &examples_dir().join("clean-variations").join("repo"),
        t.path(),
    );
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    assert!(
        out.out.contains(
            "Left out 1 file named by .gitignore, 1 file that isn't text, 1 link to a folder and 0 files in the docs/proposals folder."
        ),
        "{}",
        out.out
    );
}

/// A repo whose only citation of a missing decision sits in `src/a.py`.
fn repo_with_bad_file() -> Temp {
    repo(&[("src/a.py", &format!("# {}\n", decision(99)))])
}

fn assert_still_read(t: &Temp, home: &std::path::Path) {
    let out = run_with_home(t.path(), &["check"], home);
    assert_eq!(
        out.code, 1,
        "the file should still be read:\n{}{}",
        out.out, out.err
    );
    assert!(out.out.contains("src/a.py:1: error:"), "{}", out.out);
}

// Only the repo's own `.gitignore` files leave a file out (§8).
#[test]
fn a_file_named_only_in_git_info_exclude_is_still_read() {
    let t = repo_with_bad_file();
    t.write(".git/info/exclude", "a.py\n");
    assert_still_read(&t, &std::env::temp_dir().join("precedent-no-home"));
}

// Only the repo's own `.gitignore` files leave a file out (§8).
#[test]
fn a_file_named_only_in_a_dot_ignore_file_is_still_read() {
    let t = repo_with_bad_file();
    t.write(".ignore", "a.py\n");
    assert_still_read(&t, &std::env::temp_dir().join("precedent-no-home"));
}

// Only the repo's own `.gitignore` files leave a file out (§8).
#[test]
fn a_file_named_only_in_the_global_ignore_file_is_still_read() {
    let t = repo_with_bad_file();
    let home = Temp::new("home");
    home.write(".config/git/ignore", "a.py\n");
    assert_still_read(&t, home.path());
}

// Only the repo's own `.gitignore` files leave a file out (§8).
#[test]
fn a_file_named_only_by_a_parent_folders_gitignore_is_still_read() {
    let parent = Temp::new("parent");
    parent.write(".gitignore", "a.py\n");
    let inner = parent.path().join("inner");
    let t = repo_with_bad_file();
    copy_dir(t.path(), &inner);
    let out = run(&inner, &["check"]);
    assert_eq!(out.code, 1, "{}{}", out.out, out.err);
}

// What the repo's own `.gitignore` names is left out and counted (§8).
#[test]
fn a_file_named_by_the_repos_own_gitignore_is_left_out_and_counted() {
    let t = repo_with_bad_file();
    t.write(".gitignore", "a.py\n");
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    assert!(
        out.out.contains("Left out 1 file named by .gitignore"),
        "{}",
        out.out
    );
}

// Links to folders aren't followed (§8).
#[test]
fn a_link_to_a_folder_is_not_followed() {
    let t = repo(&[("elsewhere/b.py", &format!("# {}\n", decision(99)))]);
    std::os::unix::fs::symlink("../elsewhere", t.path().join("src/shared")).unwrap();
    assert!(findings(&t).is_empty());
}

// Every file in a listed folder is read (§8).
#[test]
fn a_hidden_folder_and_a_file_with_no_extension_are_read() {
    let t = repo(&[("src/.jobs/run", &format!("# {}\n", decision(99)))]);
    one(&findings(&t), "unknown-decision", "src/.jobs/run");
}

#[test]
fn findings_come_out_sorted_by_file_then_line() {
    // The finding in precedent.toml is made first, and the citation sits above the warning it follows.
    let t = Temp::new("sorted");
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ntests = [\"gone\"]\n",
    );
    t.write(
        "DECISIONS.md",
        format!(
            "# Decisions\n\n_See {}._\n\n## 1. Loan length: **two weeks**\n",
            decision(99)
        ),
    );
    let order: Vec<_> = findings(&t)
        .iter()
        .map(|f| (f.file.clone(), f.line))
        .collect();
    let want = [
        ("DECISIONS.md", Some(3)),
        ("DECISIONS.md", Some(5)),
        ("precedent.toml", Some(2)),
    ];
    assert_eq!(order, want.map(|(f, l)| (f.to_string(), l)));
}

// `.git` is never read (§8).
#[test]
fn the_git_folder_and_a_git_file_are_never_read() {
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\".\"]\n",
    );
    t.write(".git/hooks/sample", format!("# {}\n", decision(99)));
    assert!(findings(&t).is_empty());
    // The whole repo is listed, and the summary names it as a dot.
    let rows = scanned_rows(&run(t.path(), &["check"]).out);
    assert_eq!(rows[0], "DECISIONS.md 0 citations 1 decision", "{rows:?}");
    assert!(rows[1].starts_with(". "), "{rows:?}");
    let t = repo(&[(".git", &format!("gitdir: {}\n", decision(99)))]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\".\"]\n",
    );
    assert!(findings(&t).is_empty());
}

// `.beads` is never read as code or tests, like `.git`, in every command that scans (§8, §14).
#[test]
fn the_beads_folder_and_a_beads_file_are_never_read() {
    // 1. `code = ["."]` with a text file in `.beads` (at the root and in a subfolder) citing a missing decision.
    let t = repo(&[
        ("src/ok.py", "x = 1\n"),
        (".beads/issues.jsonl", &format!("{}\n", decision(99))),
        ("src/.beads/issues.jsonl", &format!("{}\n", decision(99))),
    ]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\".\"]\ntests = [\"src\"]\n",
    );
    assert!(findings(&t).is_empty(), "{:?}", findings(&t));
    assert_eq!(run(t.path(), &["check", "--strict"]).code, 0);
    assert!(run(t.path(), &["status"]).out.contains("0 errors"));

    // 2. `.beads` as a file is skipped too, like a `.git` file.
    let t = repo(&[(".beads", &format!("redirect: {}\n", decision(99)))]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\".\"]\n",
    );
    assert!(findings(&t).is_empty(), "{:?}", findings(&t));

    // 3. When `.beads` itself is a listed folder, it is treated the same way `.git` is treated.
    let t = repo(&[]);
    t.write(
        ".git/hooks/sample",
        format!("# {} {}\n", decision(1), decision(99)),
    );
    t.write(
        ".beads/issues.jsonl",
        format!("# {} {}\n", decision(1), decision(99)),
    );
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\".git\", \".beads\"]\ntests = [\".git\", \".beads\"]\n",
    );
    assert!(findings(&t).is_empty(), "{:?}", findings(&t));
    let rows = scanned_rows(&run(t.path(), &["check"]).out);
    assert_eq!(
        rows,
        vec![
            "DECISIONS.md 0 citations 1 decision",
            ".git 0 citations 0 files",
            ".beads 0 citations 0 files",
            ".git 0 citations 0 files",
            ".beads 0 citations 0 files",
        ]
    );
    // Neither `coverage` nor `impact 1` sees the citations inside `.beads` as code or tests.
    let cov = run(t.path(), &["coverage"]).out;
    assert!(cov.contains("0 of 1 decision is cited by a test."), "{cov}");
    let imp = run(t.path(), &["impact", "1"]).out;
    assert!(imp.contains("  Nothing cites it yet.\n"), "{imp}");

    // And when a listed `.beads` path does not exist, it reports `missing-path` just as `.git` does.
    let missing = repo(&[]);
    missing.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\".git\", \".beads\"]\n",
    );
    let found = findings(&missing);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|f| f.kind == "missing-path"), "{found:?}");
}

/// A repo with one RFC, whose header status and body are given.
fn repo_with_rfc(status: &str, body: &str) -> Temp {
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\n",
    );
    t.write("rfcs/README.md", "# RFCs\n\n| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | A | - | |\n");
    t.write(
        "rfcs/0001-a.md",
        format!("# A\n\n- **Status**: {status}\n\n{body}\n"),
    );
    t
}

// An unknown status is a warning, and the RFC's citations wait (§10).
#[test]
fn citations_in_an_rfc_with_an_unknown_status_are_not_checked() {
    let t = repo_with_rfc("Parked", &format!("This leans on {}.", decision(99)));
    one(&findings(&t), "rfc-unknown-status", "rfcs/0001-a.md");
}

// The first status word wins (§13).
#[test]
fn a_status_with_both_draft_and_accepted_counts_as_the_first() {
    let t = repo_with_rfc(
        "Draft, to be accepted by the shop",
        &format!("This leans on {}.", decision(99)),
    );
    assert!(findings(&t).is_empty());
}

// The choice is the bold text after the colon (§6).
#[test]
fn bold_before_the_colon_is_a_title_not_a_choice() {
    // No colon at all, and bold only before the colon.
    for heading in ["## 1. **Loan length**", "## 1. **Loan**: two weeks"] {
        let t = repo(&[]);
        t.write(
            "DECISIONS.md",
            format!("# Decisions\n\n{heading}\n\nDecided 2025-01-15.\n"),
        );
        let found = findings(&t);
        one(&found, "decision-without-choice", "DECISIONS.md");
        assert_eq!(found[0].line, Some(3), "{heading}");
    }
}

// A section right after an RFC number belongs to the RFC (§9).
#[test]
fn a_section_after_a_link_counts_unless_the_link_is_an_rfc() {
    let rfc_link = format!("[{}](x.md) {}", rfc("0001"), decision(99));
    let other_link = format!("[the log](x.md) {}", decision(99));
    let t = repo_with_rfc("Draft", "Text.");
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    t.write("src/a.py", format!("# {rfc_link}\n"));
    assert!(
        findings(&t).is_empty(),
        "a link between an RFC and its section"
    );
    t.write("src/a.py", format!("# {other_link}\n"));
    one(&findings(&t), "unknown-decision", "src/a.py");
}

#[test]
fn a_reader_that_stops_early_does_not_change_the_exit_code() {
    use std::io::Read;
    let many: String = (0..5000)
        .map(|i| format!("# {} {i}\n", decision(99)))
        .collect();
    let t = repo(&[("src/many.py", &many)]);
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_precedent"))
        .arg("check")
        .current_dir(t.path())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let mut first = [0u8; 10];
    out.read_exact(&mut first).unwrap();
    drop(out);
    let done = child.wait_with_output().unwrap();
    assert_eq!(
        done.status.code(),
        Some(1),
        "stderr: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(
        done.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn config_with_code() -> &'static str {
    "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n"
}

// A folder that can't be read is an error (§10).
#[test]
fn a_folder_that_cannot_be_read_is_reported_at_the_folder() {
    use std::os::unix::fs::PermissionsExt;
    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let t = repo(&[("src/secret/x.py", "x = 1\n")]);
    let dir = t.path().join("src/secret");
    let _restore = Restore(dir.clone());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&dir).is_ok() {
        return; // running as root, where nothing is unreadable
    }
    let found = findings(&t);
    one(&found, "unreadable-file", "src/secret");
    assert!(
        !found[0].problem.contains(t.path().to_str().unwrap()),
        "{}",
        found[0].problem
    );
}

// A special file is one that can't be read (§8).
#[test]
fn a_named_pipe_is_an_error_and_is_never_opened() {
    let t = repo(&[]);
    let made = std::process::Command::new("mkfifo")
        .arg(t.path().join("src/pipe"))
        .status()
        .unwrap();
    assert!(made.success());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_precedent"))
        .arg("check")
        .current_dir(t.path())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > std::time::Duration::from_secs(10) {
            child.kill().unwrap();
            panic!("check hung on a named pipe");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("src/pipe: error:"));
}

// One leading byte order mark is ignored (§8).
#[test]
fn one_leading_byte_order_mark_is_ignored_in_every_kind_of_file() {
    let bom = "\u{feff}";
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    t.write(
        "PRODUCT.md",
        format!(
            "{bom}# Rules\n\n- Loans last two weeks, see {}.\n",
            decision(1)
        ),
    );
    t.write(
        "DECISIONS.md",
        format!("{bom}## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n"),
    );
    t.write("rfcs/README.md", format!("{bom}| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | A | Accepted | |\n"));
    t.write(
        "rfcs/0001-a.md",
        format!(
            "{bom}- **Status**: Accepted\n- **Decision**: {}\n",
            decision(1)
        ),
    );
    t.write("src/a.py", format!("{bom}# {}\n", decision(1)));
    assert!(findings(&t).is_empty(), "{:#?}", findings(&t));
    let rows = scanned_rows(&run(t.path(), &["check"]).out);
    assert!(
        rows.contains(&"DECISIONS.md 0 citations 1 decision".to_string()),
        "{rows:?}"
    );
}

#[test]
fn a_leading_zero_in_a_decision_number_is_part_of_the_number() {
    let t = repo(&[]);
    t.write(
        "DECISIONS.md",
        "# Decisions\n\n## 07. Loan length: **two weeks**\n\nDecided 2025-01-15.\n",
    );
    t.write("src/a.py", format!("# {}\n", decision(7)));
    one(&findings(&t), "unknown-decision", "src/a.py");
    t.write("src/a.py", format!("# §{}\n", "07"));
    assert!(findings(&t).is_empty());
}

// The fix says how to mend the finding (§18).
#[test]
fn a_rfc_number_that_is_not_four_digits_says_so_in_the_fix() {
    let t = repo_with_rfc("Draft", "Text.");
    t.write("precedent.toml", config_with_code());
    t.write("src/a.py", format!("# {}\n", rfc("012")));
    let found = findings(&t);
    one(&found, "unknown-rfc", "src/a.py");
    assert!(found[0].fix.contains("four digits"), "{}", found[0].fix);
}

// An accepted RFC names its decision in the Decision column (§13).
#[test]
fn the_index_decision_is_read_from_the_decision_column_only() {
    let t = repo_with_rfc("Accepted", "Text.");
    t.write("rfcs/README.md", format!("| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Loans, see {} | Accepted | |\n", decision(1)));
    one(
        &findings(&t),
        "accepted-rfc-without-decision",
        "rfcs/0001-a.md",
    );
}

// A decision is a level 2 numbered heading (§6).
#[test]
fn a_level_three_heading_is_not_a_decision() {
    let t = repo(&[("src/b.py", &format!("# {}\n", decision(6)))]);
    t.write("DECISIONS.md", "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n\n### 6. Step: **x**\n\nDecided 2025-01-16.\n");
    one(&findings(&t), "unknown-decision", "src/b.py");
}

// A decision is a numbered entry with a date (§6).
#[test]
fn an_unnumbered_heading_ends_the_entry_before_it() {
    let t = repo(&[]);
    t.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan length: **two weeks**\n\n## Notes\n\nDecided 2025-01-15.\n",
    );
    let found = findings(&t);
    one(&found, "decision-without-date", "DECISIONS.md");
    assert_eq!(found[0].line, Some(3));
}

/// A repo whose whole tree is listed as code, and whose record files each hold a broken citation.
fn repo_listing_everything_as_code() -> Temp {
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\".\"]\n",
    );
    t.write(
        "PRODUCT.md",
        format!("# Rules\n\nWrite a citation as `{}`.\n", decision(99)),
    );
    t.write(
        "rfcs/README.md",
        "| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | A | Draft | |\n",
    );
    t.write(
        "rfcs/0001-a.md",
        format!("- **Status**: Draft\n\nLeans on {}.\n", decision(98)),
    );
    t
}

// Each file is read once, a record as a record (§8).
#[test]
fn a_record_file_inside_a_listed_code_folder_is_read_once_as_a_record() {
    let t = repo_listing_everything_as_code();
    assert!(findings(&t).is_empty(), "{:#?}", findings(&t));
    // A broken citation in the decisions file is reported once, not once as a record and once as code.
    t.write(
        "DECISIONS.md",
        format!("{DECISIONS}\nIt follows {}.\n", decision(99)),
    );
    one(&findings(&t), "unknown-decision", "DECISIONS.md");
    // An ordinary file in the same folder is still read.
    t.write("DECISIONS.md", DECISIONS);
    t.write("notes.txt", format!("see {}\n", decision(99)));
    one(&findings(&t), "unknown-decision", "notes.txt");
}

// Files left out as RFC files are counted (§8).
#[test]
fn files_kept_out_because_they_are_rfc_files_are_counted_in_the_summary() {
    // The whole repo is the rfcs folder, so the file in src is left out and counted.
    let t = repo(&[("src/a.py", &format!("# {}\n", decision(99)))]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \".\"\ncode = [\"src\"]\n",
    );
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.out);
    assert!(
        out.out.contains("and 1 file in the . folder."),
        "{}",
        out.out
    );
    // A code folder listed inside the rfcs folder.
    let t = repo(&[
        ("rfcs/tools/a.py", &format!("# {}\n", decision(99))),
        ("rfcs/tools/b.py", "x = 1\n"),
    ]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"rfcs/tools\"]\n",
    );
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.out);
    assert!(
        out.out.contains("and 2 files in the rfcs folder."),
        "{}",
        out.out
    );
}

#[test]
fn a_citation_with_a_leading_zero_is_not_the_decision_without_one() {
    // Only decision 7 exists, and the citation has a leading zero.
    let t = repo(&[]);
    t.write(
        "DECISIONS.md",
        "# Decisions\n\n## 7. Loan length: **two weeks**\n\nDecided 2025-01-15.\n",
    );
    t.write("src/a.py", format!("# §{}\n", "07"));
    one(&findings(&t), "unknown-decision", "src/a.py");
}

/// Runs the same checks twice: with and without an RFC citation in the code.
fn rfcs_unreadable_gives_one_error(t: &Temp, why: &str) {
    for cite in [false, true] {
        let body = if cite {
            format!("# {}\n", rfc("0001"))
        } else {
            "x = 1\n".to_string()
        };
        t.write("src/a.py", body);
        let found = findings(t);
        one(&found, "unreadable-file", "rfcs");
        assert!(found[0].problem.contains(why), "{}", found[0].problem);
        assert!(
            !found[0].problem.contains(t.path().to_str().unwrap()),
            "{}",
            found[0].problem
        );
        assert!(!found[0].fix.trim().is_empty());
        assert_eq!(found[0].level, Level::Error);
        // The summary must not claim the folder holds no RFCs when it could not be read.
        let out = run(t.path(), &["check"]);
        assert_eq!(out.code, 1, "{}{}", out.out, out.err);
        assert!(!out.out.contains("0 RFC"), "{}", out.out);
    }
}

// What can't be read is an error (§10).
#[test]
fn an_rfcs_path_that_is_a_file_is_one_unreadable_error() {
    let t = repo(&[("rfcs", "not a folder\n")]);
    t.write("precedent.toml", config_with_code());
    rfcs_unreadable_gives_one_error(&t, "not a directory");
}

// What can't be read is an error (§10).
#[test]
fn an_rfcs_folder_that_cannot_be_opened_is_one_unreadable_error() {
    use std::os::unix::fs::PermissionsExt;
    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let t = repo(&[("rfcs/README.md", "# RFCs\n")]);
    t.write("precedent.toml", config_with_code());
    let dir = t.path().join("rfcs");
    let _restore = Restore(dir.clone());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&dir).is_ok() {
        return; // running as root
    }
    rfcs_unreadable_gives_one_error(&t, "permission denied");
}

// With `--strict`, warnings fail too (§10).
#[test]
fn a_strict_failure_from_warnings_alone_says_so() {
    let warn = examples_dir().join("decision-without-date").join("repo");
    let strict = run(&warn, &["check", "--strict"]);
    assert_eq!(strict.code, 1);
    assert!(
        strict.out.contains("Failed only because of --strict"),
        "{}",
        strict.out
    );
    assert!(!run(&warn, &["check"]).out.contains("--strict"));
    let error = examples_dir().join("unknown-decision-in-code").join("repo");
    assert!(
        !run(&error, &["check", "--strict"])
            .out
            .contains("Failed only because of --strict")
    );
}

/// The fix of each error `check` gives for code that cites decision `n`, over `log`.
fn fixes_for(log: &str, n: u32) -> Vec<String> {
    let code = format!("# {}\n", decision(n));
    let t = repo(&[("DECISIONS.md", log), ("src/a.py", &code)]);
    check(t.path())
        .unwrap()
        .findings
        .into_iter()
        .map(|f| f.fix)
        .collect()
}

/// What is added to a fix when `line` is a heading that is almost entry `n`.
fn almost(line: u32, n: u32) -> String {
    format!(
        " Line {line} of DECISIONS.md may be meant as entry {n}. If so, write it as ## {n}. Title: **choice**."
    )
}

// The entry that is missing may be there under a heading that isn't read as one (§18).
#[test]
fn a_missing_entry_names_a_heading_that_is_almost_it() {
    let start = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n\n";
    let missing = "Cite an existing decision, or add entry 5 to DECISIONS.md.";
    for heading in [
        "### 5. Renewals",
        "#### 5. Renewals",
        "## Decision 5: Renewals",
        "### decision 5",
        "# 5. Renewals",
    ] {
        let log = format!("{start}{heading}\n");
        assert_eq!(
            fixes_for(&log, 5),
            [format!("{missing}{}", almost(7, 5))],
            "{heading}"
        );
    }
    // None of these is a heading for decision 5.
    for other in [
        "## 1.5 Renewals",
        "### 5.1 Renewals",
        "## Decision 5.1",
        "### 05. Renewals",
        "## 50 Renewals",
        "## Decisions 5",
        "```\n### 5. Renewals\n```",
        "A line: ### 5. Renewals",
    ] {
        assert_eq!(
            fixes_for(&format!("{start}{other}\n"), 5),
            [missing],
            "{other}"
        );
    }
}

#[test]
fn a_file_with_no_entries_names_a_heading_that_is_almost_one_cited() {
    let log = "# Decisions\n\n### 2. Renewals\n\n### 5. Late fees\n";
    let fixes = fixes_for(log, 5);
    assert_eq!(fixes.len(), 1, "{fixes:?}");
    assert!(fixes[0].ends_with(&almost(5, 5)), "{fixes:?}");
    assert!(fixes[0].starts_with("Write each decision as "), "{fixes:?}");
    // With no heading for what is cited, nothing is added.
    assert!(!fixes_for(log, 9)[0].contains("may be meant"));
}

// Headings like these are normal inside an entry, so one that nothing cites says nothing.
#[test]
fn a_numbered_heading_that_nothing_cites_is_not_reported() {
    let log = "# Decisions\n\n## 5. Loans: **21 days**\n\n### 1. Context\n\nA town library.\n\n### 2. Outcome\n\nDecided 2025-01-15.\n";
    let code = format!("# {}\n", decision(5));
    let t = repo(&[("DECISIONS.md", log), ("src/a.py", &code)]);
    let ran = run(t.path(), &["check", "--strict"]);
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
}

// Citations of the number may mean either entry, so renumbering alone isn't enough (§18).
#[test]
fn a_repeated_number_says_to_repoint_what_cites_it() {
    let log = format!("{DECISIONS}\n## 1. Renewals: **once**\n\nDecided 2025-01-15.\n");
    let t = repo(&[("DECISIONS.md", &log)]);
    let found = findings(&t);
    one(&found, "duplicate-decision", "DECISIONS.md");
    assert_eq!(
        found[0].fix,
        "Renumber one of the two entries. Run precedent impact 1 and point the citations that meant that one at its new number."
    );
}

/// A git repo is only looked for, so an empty `.git` folder is one.
fn git_folder(t: &Temp, under: &str) {
    std::fs::create_dir_all(t.path().join(under).join(".git")).unwrap();
}

/// What a command says in a folder of `t` with no `precedent.toml`.
fn without_config(t: &Temp, under: &str, args: &[&str]) -> String {
    let ran = run(&t.path().join(under), args);
    assert_eq!((ran.code, ran.out.as_str()), (2, ""), "{}", ran.err);
    ran.err
}

/// The message that names the file in `above`, a folder of `t`.
fn there_is_one_in(t: &Temp, under: &str, above: &str) -> String {
    let real = |path: &str| std::fs::canonicalize(t.path().join(path)).unwrap();
    format!(
        "precedent: there is no precedent.toml in {}, but there is one in {above}. Run this from {above}.\n",
        real(under).display(),
        above = real(above).display(),
    )
}

// It is named and never used by itself, because nothing is guessed (§8, §21).
#[test]
fn a_subfolder_is_told_where_the_precedent_toml_above_it_is() {
    let t = repo(&[("src/deep/b.py", "x = 1\n")]);
    git_folder(&t, "");
    for args in [&["check"][..], &["status"]] {
        assert_eq!(
            without_config(&t, "src/deep", args),
            there_is_one_in(&t, "src/deep", ""),
            "{args:?}"
        );
    }
    // The nearest one is named.
    t.write("src/precedent.toml", "decisions = \"D.md\"\n");
    assert_eq!(
        without_config(&t, "src/deep", &["check"]),
        there_is_one_in(&t, "src/deep", "src")
    );
}

// A file in some unrelated folder above the repo, or above no repo at all, is never named.
#[test]
fn a_precedent_toml_outside_the_repo_is_not_named() {
    let old = "Run precedent init to create one, or go to the repo root and try again.";
    let t = repo(&[("inner/src/a.py", "x = 1\n")]);
    // No repo: the file above is in a folder that only happens to be above.
    let err = without_config(&t, "inner", &["check"]);
    assert!(err.contains(old) && !err.contains("there is one"), "{err}");
    // A repo inside the folder: the search stops at its top, from the top and from below.
    git_folder(&t, "inner");
    for under in ["inner", "inner/src"] {
        let err = without_config(&t, under, &["check"]);
        assert!(err.contains(old) && !err.contains("there is one"), "{err}");
    }
}

// The error says what to do next (§21).
#[test]
fn a_missing_precedent_toml_says_to_run_from_the_repo_root() {
    let t = Temp::new("empty");
    let err = check(t.path()).err().unwrap();
    assert!(err.contains("repo root"), "{err}");
    // Every command reads this file, so the message can't name one of them (§21).
    assert!(err.starts_with("there is no precedent.toml in "), "{err}");
    assert!(!err.contains("Run check"), "{err}");
    assert!(!err.contains("os error"), "{err}");
}

// The error says what to do next (§21).
#[test]
fn a_key_with_the_wrong_shape_says_which_shape_it_takes() {
    let cases = [
        (
            "code = \"src\"\n",
            "code takes a list of paths, such as code = [\"src\"]",
        ),
        (
            "tests = \"tests\"\n",
            "tests takes a list of paths, such as tests = [\"tests\"]",
        ),
        (
            "ignore = \"src/vendor\"\n",
            "ignore takes a list of paths, such as ignore = [\"src/vendor\"]",
        ),
        (
            "rules = [\"PRODUCT.md\"]\n",
            "rules takes one path, such as rules = \"PRODUCT.md\"",
        ),
        (
            "rfcs = [\"rfcs\"]\n",
            "rfcs takes one path, such as rfcs = \"rfcs\"",
        ),
    ];
    for (line, want) in cases {
        let t = repo(&[]);
        t.write(
            "precedent.toml",
            format!("decisions = \"DECISIONS.md\"\n{line}"),
        );
        let err = check(t.path()).err().unwrap();
        assert!(err.contains(want), "{err:?} should contain {want:?}");
    }
    let t = repo(&[]);
    t.write("precedent.toml", "decisions = [\"DECISIONS.md\"]\n");
    let err = check(t.path()).err().unwrap();
    assert!(
        err.contains("decisions takes one path, such as decisions = \"DECISIONS.md\""),
        "{err}"
    );
}

// A path that leaves the repo stops `check` (§8).
#[test]
fn a_path_that_goes_up_is_worded_so_it_does_not_run_into_the_full_stop() {
    let t = repo(&[]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"../outside\"]\n",
    );
    let err = check(t.path()).err().unwrap();
    assert!(
        err.contains("which is a path that uses .. to go up. Paths"),
        "{err}"
    );
    assert!(!err.contains("... "), "{err}");
}

// A broken link is reported at the link (§10).
#[test]
fn an_rfc_index_that_is_a_broken_link_is_one_error_at_the_link() {
    // Accepted, with no decision in its header: the index may name it, and the index can't be read.
    let t = repo(&[("rfcs/0001-loans.md", "# Loans\n\n- Status: Accepted\n")]);
    t.write("precedent.toml", config_with_code());
    std::os::unix::fs::symlink("gone.md", t.path().join("rfcs/README.md")).unwrap();
    let found = findings(&t);
    one(&found, "unreadable-file", "rfcs/README.md");
    assert!(found[0].problem.contains("gone.md"), "{}", found[0].problem);
    assert_eq!(run(t.path(), &["check"]).code, 1);
}

// What can't be read is an error (§10).
#[test]
fn a_listed_path_in_a_folder_that_cannot_be_entered_says_it_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let t = repo(&[("docs/DECISIONS.md", DECISIONS)]);
    t.write(
        "precedent.toml",
        "decisions = \"docs/DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    let dir = t.path().join("docs");
    let _restore = Restore(dir.clone());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o644)).unwrap();
    if std::fs::metadata(dir.join("DECISIONS.md")).is_ok() {
        return; // running as root
    }
    let found = findings(&t);
    one(&found, "unreadable-file", "precedent.toml");
    assert!(
        found[0].problem.contains("can't be read"),
        "{}",
        found[0].problem
    );
    assert!(!found[0].problem.contains("doesn't exist"));
    assert_eq!(run(t.path(), &["check"]).code, 1);
}

// An accepted RFC names its decision (§13). On one line, what is wrong with the RFC comes before its citations.
#[test]
fn findings_on_one_line_keep_their_order() {
    let t = repo_with_rfc(&format!("Accepted, after {}", rfc("0099")), "Text.");
    let found: Vec<_> = findings(&t).iter().map(|f| (f.line, f.kind)).collect();
    assert_eq!(
        found,
        [
            (Some(3), "accepted-rfc-without-decision"),
            (Some(3), "unknown-rfc")
        ]
    );
}

const NO_ENTRY: &str = "# Decisions\n\n### 1. Loan length: **two weeks**\n";

const FIX_NO_ENTRY: &str = "Write each decision as ## 1. Title: **choice**, with the date under it, or point decisions in precedent.toml at the file that has them. For a law or a standard, put a space after the sign, as in § 5.";

// One cause, one error: a file with no entry isn't reported again for each citation (§10).
#[test]
fn a_decisions_file_with_no_entry_is_one_error_that_names_the_first_citation() {
    let t = repo(&[
        ("DECISIONS.md", NO_ENTRY),
        (
            "PRODUCT.md",
            &format!("# Rules\n\n- One ({}).\n", decision(2)),
        ),
        (
            "src/b.py",
            &format!("# {} and {}\n", decision(1), decision(3)),
        ),
    ]);
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    let found = findings(&t);
    one(&found, "no-decisions", "DECISIONS.md");
    assert_eq!(found[0].line, None);
    assert_eq!(
        found[0].problem,
        "DECISIONS.md has no numbered entries, but 3 citations need one. The first is at PRODUCT.md:3."
    );
    // The file's own heading is one level too deep, and the fix names it.
    assert_eq!(found[0].fix, format!("{FIX_NO_ENTRY}{}", almost(3, 1)));
}

#[test]
fn one_citation_of_a_decisions_file_with_no_entry_is_said_in_the_singular() {
    let t = repo(&[
        ("DECISIONS.md", "# Decisions\n"),
        ("src/a.py", &format!("\n# {}\n", decision(1))),
    ]);
    let found = findings(&t);
    one(&found, "no-decisions", "DECISIONS.md");
    assert_eq!(
        found[0].problem,
        "DECISIONS.md has no numbered entries, but 1 citation needs one. It is at src/a.py:2."
    );
}

// A new project passes after `init`, and what doesn't count as a citation doesn't need an entry (§10).
#[test]
fn a_decisions_file_with_no_entry_passes_when_nothing_needs_one() {
    let t = repo(&[
        ("DECISIONS.md", "# Decisions\n"),
        ("src/a.py", &format!("# {}.2\n", decision(5))),
        (
            "rfcs/0001-holds.md",
            &format!("# Holds\n\n- **Status**: Draft\n\nSee {}.\n", decision(4)),
        ),
    ]);
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    t.write(
        "rfcs/README.md",
        "| RFC | Title |\n| --- | --- |\n| 0001 | Holds |\n",
    );
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.out);
}

// A file that can't be read isn't an empty one, and keeps its own error (§10).
#[test]
fn a_missing_or_damaged_decisions_file_is_not_called_empty() {
    let t = repo(&[("src/b.py", &format!("# {}\n", decision(1)))]);
    t.write("DECISIONS.md", b"a\0");
    one(&findings(&t), "unreadable-file", "DECISIONS.md");
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    one(&findings(&t), "missing-path", "precedent.toml");
}

// Only the missing decisions are folded into one. A missing RFC is its own cause (§10).
#[test]
fn a_decisions_file_with_no_entry_leaves_other_errors_alone() {
    let t = repo(&[
        ("DECISIONS.md", "# Decisions\n"),
        (
            "src/b.py",
            &format!("# {} and {}\n", rfc("0009"), decision(1)),
        ),
    ]);
    let found = findings(&t);
    let kinds: Vec<&str> = found.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, ["no-decisions", "unknown-rfc"]);
    // The RFC isn't one of the citations that need an entry.
    assert!(
        found[0].problem.contains("1 citation needs one"),
        "{found:#?}"
    );
}

/// What a merge that stopped leaves behind, around two versions of a line.
fn unfinished(ours: &str, theirs: &str) -> String {
    format!("<<<<<<< HEAD\n{ours}\n=======\n{theirs}\n>>>>>>> longer-loans\n")
}

// One error for the file, and nothing else about it or about what depends on it (§18).
#[test]
fn an_unfinished_merge_in_a_record_is_one_error_on_its_first_marker() {
    let t = repo(&[
        ("PRODUCT.md", "# Rules\n"),
        ("rfcs/README.md", "| RFC |\n| --- |\n| 0001 |\n"),
        ("rfcs/0001-a.md", "- **Status**: Draft\n"),
        ("src/b.py", &format!("# {}\n", decision(1))),
    ]);
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    // Each side cites a decision that isn't there, and the entries have no date.
    let both = unfinished(
        &format!("## 1. Loan length: **{}**", decision(8)),
        &format!("## 1. Loan length: **{}**", decision(9)),
    );
    for file in [
        "PRODUCT.md",
        "DECISIONS.md",
        "rfcs/0001-a.md",
        "rfcs/README.md",
    ] {
        let t2 = Temp::new("merge");
        copy_dir(t.path(), t2.path());
        t2.write(file, format!("# Title\n\n{both}"));
        let found = findings(&t2);
        one(&found, "unfinished-merge", file);
        assert_eq!(found[0].level, Level::Error, "{file}");
        assert_eq!(found[0].line, Some(3), "{file}");
        assert_eq!(found[0].problem, "The file has an unfinished merge.");
        assert_eq!(
            found[0].fix,
            "Choose what to keep and delete the <<<<<<<, ======= and >>>>>>> lines."
        );
    }
}

// Git's third marker needs nothing of its own, and Windows line ends hide none of them.
#[test]
fn an_unfinished_merge_is_found_in_every_form_git_leaves() {
    let with_base = "<<<<<<< HEAD\nTwo.\n||||||| 1a2b3c4\nOne.\n=======\nThree.\n>>>>>>> work\n";
    let opens_a_block = "<<<<<<< HEAD\n```js\n=======\n```sh\n>>>>>>> work\nx\n```\n";
    for text in [
        with_base.to_string(),
        with_base.replace('\n', "\r\n"),
        opens_a_block.to_string(),
    ] {
        let t = repo(&[("DECISIONS.md", &text)]);
        one(&findings(&t), "unfinished-merge", "DECISIONS.md");
    }
}

// Markers shown as an example, a heading underlined with =, and less than all three pass.
#[test]
fn what_only_looks_like_an_unfinished_merge_passes() {
    let example = unfinished("Two weeks.", "Three weeks.");
    let cases = [
        format!("```\n{example}```\n"),
        format!("~~~text\n{example}~~~\n"),
        "Loans\n=======\n\nTwo weeks.\n".to_string(),
        "<<<<<<< HEAD\n\nLoans\n=======\n".to_string(),
        "=======\n>>>>>>> work\n<<<<<<< HEAD\n".to_string(),
        "<<<<<<< HEAD\n>>>>>>> work\n".to_string(),
        "<<<<<<<\n=======\n>>>>>>>\n".to_string(),
        "<<<<<<< HEAD\nLoans\n>>>>>>> work\n".to_string(),
        "<<<<<<< HEAD\nLoans\n========\n>>>>>>> work\n".to_string(),
        "<<<<<<<<<<<<\n=======\n>>>>>>> work\n".to_string(),
        "<<<<<<< HEAD\n=======\n>>>>>>>>>>>>\n".to_string(),
    ];
    for text in cases {
        let t = repo(&[("PRODUCT.md", &text)]);
        t.write(
            "precedent.toml",
            "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\n",
        );
        let found = findings(&t);
        assert!(found.is_empty(), "{text:?}: {found:#?}");
    }
}

// One error for a folder where a file goes, and no advice about encodings (§18).
#[test]
fn a_folder_given_as_decisions_or_rules_says_it_is_a_folder() {
    let cases = [
        (
            "decisions = \"doc/adr\"\ncode = [\"src\"]\n",
            "The decisions path doc/adr is a folder, not a file.",
            "precedent reads one file. Write the decisions that still hold in one, such as DECISIONS.md, and point decisions at it.",
            1,
        ),
        (
            "decisions = \"DECISIONS.md\"\nrules = \"doc/adr\"\ncode = [\"src\"]\n",
            "The rules path doc/adr is a folder, not a file.",
            "Point rules at one file, or take it out of precedent.toml.",
            2,
        ),
    ];
    for (config, problem, fix, line) in cases {
        let t = repo(&[("doc/adr/0001-loans.md", "# Loans\n")]);
        t.write("precedent.toml", config);
        let found = findings(&t);
        one(&found, "folder-path", "precedent.toml");
        assert_eq!(found[0].line, Some(line), "{config}");
        assert_eq!(found[0].problem, problem);
        assert_eq!(found[0].fix, fix);
    }
}

// `decisions` is required, so advice to take it out of precedent.toml would lead to exit 2 (§18).
#[test]
fn no_fix_for_the_decisions_file_says_to_take_it_out_of_the_config() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let mode = |path: &std::path::Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let fix = |t: &Temp| {
        let found = findings(t);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(!found[0].fix.contains("take it out"), "{found:#?}");
        found[0].fix.clone()
    };
    let missing = "Create it, or point decisions at your file of numbered entries.";

    let t = repo(&[]);
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    assert_eq!(fix(&t), missing);
    // A link to nothing.
    symlink("nowhere.md", t.path().join("DECISIONS.md")).unwrap();
    assert_eq!(fix(&t), missing);

    let t = repo(&[]);
    t.write("DECISIONS.md", b"a\0");
    assert_eq!(fix(&t), "Save it as plain text.");
    t.write("DECISIONS.md", b"# caf\xe9\n");
    assert_eq!(fix(&t), "Save it as UTF-8 text.");
    t.write(
        "DECISIONS.md",
        unfinished("## 1. A: **b**", "## 1. A: **c**"),
    );
    fix(&t);
    t.write("doc/adr/0001-loans.md", "# Loans\n");
    t.write("precedent.toml", "decisions = \"doc/adr\"\n");
    fix(&t);

    // Behind a folder that can't be entered, and then a file that can't be opened.
    let t = repo(&[("docs/log.md", DECISIONS)]);
    t.write("precedent.toml", "decisions = \"docs/log.md\"\n");
    mode(&t.path().join("docs"), 0o000);
    if std::fs::read(t.path().join("docs/log.md")).is_ok() {
        mode(&t.path().join("docs"), 0o755);
        return; // running as root
    }
    let behind = fix(&t);
    mode(&t.path().join("docs"), 0o755);
    assert_eq!(
        behind,
        "Fix the permissions on it and the folders above it."
    );
    mode(&t.path().join("docs/log.md"), 0o000);
    assert_eq!(fix(&t), "Fix its permissions.");

    // A file where a folder should be, and a named pipe.
    let point = "Point decisions at your file of numbered entries.";
    let t = repo(&[("PRODUCT.md", "# Rules\n")]);
    t.write("precedent.toml", "decisions = \"PRODUCT.md/x.md\"\n");
    assert_eq!(fix(&t), point);
    let t = repo(&[]);
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    pipe(&t.path().join("DECISIONS.md"));
    assert_eq!(fix(&t), point);
}

fn pipe(at: &std::path::Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(at)
        .status()
        .unwrap();
    assert!(made.success());
}

// The advice is about what is wrong, and never to take out what precedent.toml doesn't name (§18).
#[test]
fn a_record_that_cannot_be_opened_says_what_to_do_about_it() {
    use std::os::unix::fs::PermissionsExt;
    let config =
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n";
    let records = || {
        let t = repo(&[
            ("PRODUCT.md", "# Rules\n"),
            ("rfcs/README.md", "| RFC |\n| --- |\n| 0001 |\n"),
            ("rfcs/0001-a.md", "- **Status**: Draft\n"),
        ]);
        t.write("precedent.toml", config);
        t
    };
    let cases = [
        (
            "PRODUCT.md",
            "Fix its permissions, or take it out of precedent.toml.",
            "Make it a file that can be read, or take it out of precedent.toml.",
            "Save it as plain text, or take it out of precedent.toml.",
        ),
        (
            "rfcs/0001-a.md",
            "Fix its permissions.",
            "Make it a file that can be read.",
            "Save it as plain text.",
        ),
        (
            "rfcs/README.md",
            "Fix its permissions.",
            "Make it a file that can be read.",
            "Save it as plain text.",
        ),
    ];
    for (file, locked, other, zero) in cases {
        let fix = |t: &Temp| {
            let found = findings(t);
            one(&found, "unreadable-file", file);
            found[0].fix.clone()
        };
        let t = records();
        t.write(file, b"a\0");
        assert_eq!(fix(&t), zero);
        std::fs::remove_file(t.path().join(file)).unwrap();
        pipe(&t.path().join(file));
        assert_eq!(fix(&t), other);
        let t = records();
        let path = t.path().join(file);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&path).is_ok() {
            return; // running as root
        }
        assert_eq!(fix(&t), locked);
    }
}
