//! File name patterns in `tests`, for tests kept beside the code (§12).
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Temp, run, scanned_rows};
use precedent::{Finding, check};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n\n## 2. Late fees: **none**\n\nDecided 2025-01-16.\n";

fn decision(n: u32) -> String {
    format!("§{n}")
}

fn citing(n: u32) -> String {
    format!("# {}\n", decision(n))
}

/// A repo whose `precedent.toml` has these `code` and `tests` lines after the decisions key.
fn repo(code_and_tests: &str, files: &[&str]) -> Temp {
    let t = Temp::new("patterns");
    t.write(
        "precedent.toml",
        format!("decisions = \"DECISIONS.md\"\n{code_and_tests}"),
    );
    t.write("DECISIONS.md", DECISIONS);
    for file in files {
        t.write(file, citing(1));
    }
    t
}

const SRC: &str = "code = [\"src\"]\ntests = [\"*_test.go\"]\n";

fn scanned(t: &Temp) -> String {
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    // Each row on its own line, after and before a line end, so a path is matched whole.
    format!("\n{}\n", scanned_rows(&out.out).join("\n"))
}

fn coverage(t: &Temp) -> String {
    let out = run(t.path(), &["coverage"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    out.out
}

fn only(t: &Temp) -> Finding {
    let mut found = check(t.path()).unwrap().findings;
    assert_eq!(found.len(), 1, "{found:#?}");
    found.remove(0)
}

// A matching file counts under its code folder and under the pattern (§8, §12).
#[test]
fn a_file_whose_name_matches_is_a_test() {
    let t = repo(
        SRC,
        &["src/loans.go", "src/a/b/loans_test.go", "src/.h/x_test.go"],
    );
    let out = scanned(&t);
    assert!(
        out.contains("\nsrc 3 citations 3 files\n*_test.go 2 citations 2 files\n"),
        "{out}"
    );
    assert!(coverage(&t).contains("1 of 2 decisions is cited by a test."));
    fs::remove_file(t.path().join("src/a/b/loans_test.go")).unwrap();
    fs::remove_file(t.path().join("src/.h/x_test.go")).unwrap();
    t.write("src/new_test.go", "x\n");
    assert!(coverage(&t).contains("0 of 2 decisions are cited by a test."));
}

// The name is compared, never a folder's, and only under the code paths.
#[test]
fn a_folder_name_and_a_file_outside_the_code_paths_do_not_match() {
    let t = repo(
        "code = [\"src\"]\ntests = [\"t\", \"*_test.go\"]\n",
        &["src/old_test.go/loans.go", "src/a_test.go", "t/b_test.go"],
    );
    let out = scanned(&t);
    assert!(
        out.contains(
            "\nsrc 2 citations 2 files\nt 1 citation 1 file\n*_test.go 1 citation 1 file\n"
        ),
        "{out}"
    );
}

#[test]
fn a_file_under_code_and_a_listed_test_folder_counts_under_all_three() {
    let t = repo(
        "code = [\"src\"]\ntests = [\"*_test.go\", \"src/t\"]\n",
        &["src/t/a_test.go"],
    );
    let out = scanned(&t);
    assert!(
        out.contains(
            "\nsrc 1 citation 1 file\n*_test.go 1 citation 1 file\nsrc/t 1 citation 1 file\n"
        ),
        "{out}"
    );
}

#[test]
fn files_left_out_by_ignore_or_gitignore_are_not_matched() {
    let t = repo(
        "code = [\"src\"]\ntests = [\"*_test.go\"]\nignore = [\"src/vendor\"]\n",
        &["src/vendor/a_test.go", "src/build/b_test.go"],
    );
    t.write(".gitignore", "build/\n");
    assert_eq!(only(&t).kind, "unmatched-pattern");
}

// A test at the root counts only when `code` covers the root.
#[test]
fn code_that_covers_the_root_matches_files_there() {
    let t = repo("code = [\".\"]\ntests = [\"*_test.go\"]\n", &["a_test.go"]);
    assert!(scanned(&t).contains("\n*_test.go 1 citation 1 file\n"));
    let t = repo(SRC, &["a_test.go", "src/a.go"]);
    assert_eq!(only(&t).kind, "unmatched-pattern");
}

#[test]
fn a_code_path_that_is_a_file_has_its_name_compared() {
    let t = repo(
        "code = [\"a_test.go\"]\ntests = [\"*_test.go\"]\n",
        &["a_test.go"],
    );
    assert!(scanned(&t).contains("\n*_test.go 1 citation 1 file\n"));
}

// The count is of files read, so these match without adding to it.
#[test]
fn a_broken_link_or_a_file_that_is_not_text_still_counts_as_a_match() {
    let t = repo(SRC, &["src/a.go"]);
    t.write("src/b_test.go", b"a\0");
    assert!(scanned(&t).contains("\n*_test.go 0 citations 0 files\n"));
    fs::remove_file(t.path().join("src/b_test.go")).unwrap();
    symlink("gone", t.path().join("src/c_test.go")).unwrap();
    assert_eq!(only(&t).kind, "unreadable-file");
}

#[test]
fn a_link_is_matched_by_its_own_name_and_a_link_to_a_folder_is_not_followed() {
    let t = repo(SRC, &["src/a.go", "other/x_test.go"]);
    symlink("a.go", t.path().join("src/a_test.go")).unwrap();
    assert!(scanned(&t).contains("\n*_test.go 1 citation 1 file\n"));
    fs::remove_file(t.path().join("src/a_test.go")).unwrap();
    symlink("../other", t.path().join("src/d_test.go")).unwrap();
    assert_eq!(only(&t).kind, "unmatched-pattern");
}

// Its tests would count as code, so it is an error like a missing path (§10).
#[test]
fn a_pattern_that_matches_nothing_is_an_error_at_its_line() {
    let t = repo(
        "code = [\"src\"]\ntests = [\n  \"*_tset.go\",\n]\n",
        &["src/a_test.go"],
    );
    let found = only(&t);
    assert_eq!(
        (found.kind, found.file.as_str(), found.line),
        ("unmatched-pattern", "precedent.toml", Some(4))
    );
    assert_eq!(
        found.problem,
        "No file that check reads under the code paths has a name like *_tset.go."
    );
    assert_eq!(
        found.fix,
        "Correct it, or take it out of precedent.toml. Only * is special, and it is compared with the file's name, not its folder."
    );
    let out = run(t.path(), &["check"]);
    let rows = scanned_rows(&out.out);
    assert!(!rows.is_empty(), "{}", out.out);
    assert!(!rows.iter().any(|r| r.starts_with("*_tset.go")), "{rows:?}");
}

#[test]
fn a_pattern_of_only_stars_is_an_error_and_makes_no_file_a_test() {
    for stars in ["*", "**"] {
        let t = repo(
            &format!("code = [\"src\"]\ntests = [\"{stars}\"]\n"),
            &["src/a.go"],
        );
        let found = only(&t);
        assert_eq!(found.kind, "unmatched-pattern");
        assert_eq!(
            found.problem,
            format!(
                "The tests pattern {stars} matches every file, so all code would count as tests."
            )
        );
        assert_eq!(
            found.fix,
            "Add part of the name, as in *_test.go. If a whole folder holds tests, list the folder."
        );
        assert!(coverage(&t).contains("0 of 2 decisions are cited by a test."));
    }
}

#[test]
fn a_pattern_with_no_code_path_is_an_error() {
    for code in ["", "code = []\n"] {
        let t = repo(&format!("{code}tests = [\"*_test.go\"]\n"), &[]);
        let found = only(&t);
        assert_eq!(found.kind, "unmatched-pattern");
        assert_eq!(
            found.problem,
            "The tests pattern *_test.go looks in the code paths, and precedent.toml lists none."
        );
        assert_eq!(found.fix, "Add the folder that holds these tests to code.");
    }
}

// One cause, one error (§10).
#[test]
fn a_code_path_that_is_missing_or_unreadable_keeps_the_pattern_quiet() {
    let t = repo(
        "code = [\"src\", \"gone\"]\ntests = [\"*_test.go\"]\n",
        &["src/a.go"],
    );
    assert_eq!(only(&t).kind, "missing-path");

    let t = repo(SRC, &["src/a.go", "src/shut/b_test.go"]);
    let shut = t.path().join("src/shut");
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&shut).is_ok() {
        // Running as root. Give the folder back, so it can be removed.
        fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let found = check(t.path()).unwrap().findings;
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
    let kinds: Vec<&str> = found.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, ["unreadable-file"]);
}

// Only an item in `tests` with a `*` and no `/` is a pattern. Everything else stays a path.
#[test]
fn a_missing_path_with_a_star_says_how_to_write_a_pattern() {
    let t = repo(
        "code = [\"src\"]\ntests = [\"src/*_test.go\"]\n",
        &["src/a_test.go"],
    );
    let found = only(&t);
    assert_eq!(found.kind, "missing-path");
    assert_eq!(
        found.problem,
        "The tests path src/*_test.go is listed but doesn't exist."
    );
    assert_eq!(
        found.fix,
        "For a pattern, write the file name alone, as in *_test.go. It covers every folder under code. For a folder, write its path without a *."
    );
    let t = repo("code = [\"src*\"]\n", &[]);
    assert_eq!(
        only(&t).fix,
        "Write the path without a *. Only tests takes a pattern."
    );
}

#[test]
fn a_real_folder_with_a_star_in_its_name_stays_a_path() {
    let t = repo("code = [\"src\"]\ntests = [\"src/v*\"]\n", &["src/v*/a.go"]);
    assert!(scanned(&t).contains("\nsrc/v* 1 citation 1 file\n"));
}

#[test]
fn status_lists_a_pattern_with_the_test_paths() {
    let t = repo(
        "code = [\"src\"]\ntests = [\"*_test.go\"]\n",
        &["src/a_test.go"],
    );
    let out = run(t.path(), &["status"]);
    assert!(out.out.contains("Tests      *_test.go\n"), "{}", out.out);
}
