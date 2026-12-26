//! `status` and `status --json`.
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Temp, examples_dir, run};
use serde_json::{Value, json};

fn decision(n: u32) -> String {
    format!("§{n}")
}

const CONFIG: &str = "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\ntests = [\"tests\"]\n";

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n\n## 2. Late fees: **none**\n\nDecided 2025-01-16.\n";

/// A library's repo with one RFC in each state.
fn repo() -> Temp {
    let t = Temp::new("status");
    t.write("precedent.toml", CONFIG);
    t.write("PRODUCT.md", "# Rules\n");
    t.write("DECISIONS.md", DECISIONS);
    t.write(
        "rfcs/README.md",
        format!(
            "| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Reminders | Accepted | {one} |\n| 0002 | Holds by post | Accepted | {one}, {two} |\n| 0003 | Ladders | Draft | |\n| 0004 | Fines | Parked | |\n",
            one = decision(1),
            two = decision(2)
        ),
    );
    t.write(
        "rfcs/0001-reminders.md",
        "# Reminders\n\n- **Status**: Accepted\n",
    );
    t.write(
        "rfcs/0002-holds.md",
        "# Holds by post\n\n- **Status**: Accepted\n- **Built**: 2025-02-01, part A\n",
    );
    t.write("rfcs/0003-ladders.md", "# Ladders\n\n- **Status**: Draft\n");
    t.write("rfcs/0004-fines.md", "# Fines\n\n- **Status**: Parked\n");
    t.write("src/a.py", "x = 1\n");
    t.write("tests/test_a.py", "x = 1\n");
    t
}

fn text(t: &Temp) -> String {
    let out = run(t.path(), &["status"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    out.out
}

fn parsed(t: &Temp) -> Value {
    let out = run(t.path(), &["status", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    serde_json::from_str(&out.out).unwrap_or_else(|e| panic!("{e} in\n{}", out.out))
}

// The layout, the decisions, every RFC with its `Built:` line, and what `check` finds (§13, §22).
#[test]
fn status_shows_the_layout_the_rfcs_and_what_check_finds() {
    let want = format!(
        "Layout
  Rules      PRODUCT.md
  Decisions  DECISIONS.md, 2 decisions
  RFCs       rfcs, 4 RFCs
  Code       src
  Tests      tests
  Ignored    not listed

RFCs
  {r} 0001  Accepted  {one}      Reminders      not marked built
  {r} 0002  Accepted  {one}, {two}  Holds by post  built 2025-02-01, part A
  {r} 0003  Draft     -       Ladders
  {r} 0004  Unknown   -       Fines

Accepted, not marked built: {r} 0001.
Check: 0 errors, 1 warning. Run precedent check to see it.
",
        r = "RFC",
        one = decision(1),
        two = decision(2)
    );
    assert_eq!(text(&repo()), want);
}

// A key left out shows as not listed, and an empty list as nothing (§22).
#[test]
fn status_says_which_keys_are_not_listed() {
    let t = repo();
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = []\n",
    );
    assert_eq!(
        text(&t),
        "Layout
  Rules      not listed
  Decisions  DECISIONS.md, 2 decisions
  RFCs       not listed
  Code       nothing
  Tests      not listed
  Ignored    not listed

Check: 0 errors, 0 warnings.
"
    );
}

#[test]
fn status_says_when_every_accepted_rfc_is_marked_built() {
    let t = repo();
    t.write(
        "rfcs/0001-reminders.md",
        "# Reminders\n\n- **Status**: Accepted\n- Built: 2025-03-01\n",
    );
    assert!(
        text(&t).contains("\n\nEvery accepted RFC is marked built.\n"),
        "{}",
        text(&t)
    );
}

// Errors in `check` don't stop the report. It says it may be incomplete, last (§22).
#[test]
fn status_says_it_may_be_incomplete_when_check_finds_errors() {
    let t = repo();
    t.write("src/a.py", format!("# {}\n", decision(9)));
    assert!(
        text(&t).ends_with(
            "Check: 1 error, 1 warning, so this may be incomplete. Run precedent check.\n"
        ),
        "{}",
        text(&t)
    );
    let json = parsed(&t);
    assert_eq!(json["check"], json!({"errors": 1, "warnings": 1}));
}

// A decisions file with no entry would otherwise look like all is well (§22).
#[test]
fn status_says_when_there_is_no_numbered_entry() {
    let t = repo();
    t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    t.write("DECISIONS.md", "# Decisions\n");
    let out = text(&t);
    assert!(
        out.contains("Decisions  DECISIONS.md, 0 decisions\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "\n\nDECISIONS.md has no numbered entries yet. Add one as ## 1. Title: **choice**.\n"
        ),
        "{out}"
    );
    assert_eq!(parsed(&t)["decisions"], json!(0));
}

// An empty list would read as nothing to do, so these stop (§22).
#[test]
fn a_decisions_file_that_cannot_be_read_stops_status_with_exit_code_2() {
    let cases: [(&str, Option<&[u8]>, &str); 3] = [
        (
            "missing",
            None,
            "precedent.toml lists DECISIONS.md as the decisions file, but there is no such file. Create it, or point decisions at your file of numbered entries.",
        ),
        (
            "not UTF-8",
            Some(b"# caf\xe9\n"),
            "DECISIONS.md isn't valid UTF-8, so it can't be read. Save it as UTF-8 text, then run this again.",
        ),
        (
            "a zero byte",
            Some(b"a\0b"),
            "DECISIONS.md has a zero byte, so it isn't text. Save it as plain text, then run this again.",
        ),
    ];
    for (what, content, mention) in cases {
        for args in [&["status"][..], &["status", "--json"]] {
            let t = repo();
            match content {
                Some(bytes) => t.write("DECISIONS.md", bytes),
                None => std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap(),
            }
            let out = run(t.path(), args);
            assert_eq!(out.code, 2, "{what}: {}{}", out.out, out.err);
            assert_eq!(out.out, "", "{what}");
            assert_eq!(out.err, format!("precedent: {mention}\n"), "{what}");
        }
    }
}

// `status` stops wherever `check` does (§8).
#[test]
fn status_stops_where_check_does() {
    let t = Temp::new("status-empty");
    let out = run(t.path(), &["status"]);
    assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
    assert!(
        out.err.contains("there is no precedent.toml"),
        "{}",
        out.err
    );
}

// The skill reads this. Numbers are strings, and a key left out is null (§22).
#[test]
fn status_json_lists_the_same_facts() {
    let t = repo();
    assert_eq!(
        parsed(&t),
        json!({
            "paths": {
                "rules": "PRODUCT.md",
                "decisions": "DECISIONS.md",
                "rfcs": "rfcs",
                "code": ["src"],
                "tests": ["tests"],
                "ignore": null
            },
            "decisions": 2,
            "rfcs": [
                {"number": "0001", "title": "Reminders", "status": "accepted", "decisions": ["1"], "built": null},
                {"number": "0002", "title": "Holds by post", "status": "accepted", "decisions": ["1", "2"], "built": "2025-02-01, part A"},
                {"number": "0003", "title": "Ladders", "status": "draft", "decisions": [], "built": null},
                {"number": "0004", "title": "Fines", "status": "unknown", "decisions": [], "built": null}
            ],
            "accepted_not_built": ["0001"],
            "check": {"errors": 0, "warnings": 1}
        })
    );
}

/// Every key in the JSON, with its parents, such as `rfcs[].number`.
fn keys(value: &Value, under: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                let name = if under.is_empty() {
                    key.clone()
                } else {
                    format!("{under}.{key}")
                };
                out.push(name.clone());
                keys(v, &name, out);
            }
        }
        Value::Array(items) => {
            for v in items {
                keys(v, &format!("{under}[]"), out);
            }
        }
        _ => {}
    }
}

// `docs/json.md` lists every field, and its example is what the command prints (§22).
#[test]
fn the_json_page_matches_what_status_prints() {
    let page = std::fs::read_to_string(examples_dir().join("../docs/json.md")).unwrap();
    let example = page
        .split("```json\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("docs/json.md has a json block");
    let out = run(&examples_dir().join("clean/repo"), &["status", "--json"]);
    assert_eq!(out.out, example);
    let mut fields = Vec::new();
    keys(&serde_json::from_str(&out.out).unwrap(), "", &mut fields);
    for field in fields {
        assert!(
            page.contains(&format!("| `{field}` |")),
            "docs/json.md has no row for {field}"
        );
    }
}

#[test]
fn status_says_when_the_listed_rfc_folder_is_not_there() {
    let t = Temp::new("status-nofolder");
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\nrfcs = \"gone\"\n",
    );
    t.write("DECISIONS.md", "# Decisions\n");
    let out = text(&t);
    assert!(
        out.contains("\n  RFCs       gone, missing or can't be read\n"),
        "{out}"
    );
}

#[test]
fn status_points_at_check_for_more_than_one_warning() {
    let t = Temp::new("status-warnings");
    t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    // Neither entry has a date.
    t.write(
        "DECISIONS.md",
        "## 1. Loans: **two weeks**\n\n## 2. Fees: **none**\n",
    );
    let out = text(&t);
    assert!(
        out.ends_with("Check: 0 errors, 2 warnings. Run precedent check to see them.\n"),
        "{out}"
    );
}

// The decisions key is required, so taking the file out of precedent.toml can't be the advice.
#[test]
fn a_decisions_file_behind_a_locked_folder_says_to_fix_the_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let t = Temp::new("status-locked");
    t.write("precedent.toml", "decisions = \"docs/log.md\"\n");
    t.write("docs/log.md", "# Decisions\n");
    let docs = t.path().join("docs");
    let mode = |m| std::fs::set_permissions(&docs, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    let out = run(t.path(), &["status"]);
    mode(0o755);
    assert_eq!(
        (out.code, out.err.as_str()),
        (
            2,
            "precedent: precedent.toml lists docs/log.md as the decisions file, but it can't be read: permission denied. Fix the permissions on it and the folders above it, then run this again.\n"
        )
    );
    assert_eq!(run(t.path(), &["status"]).code, 0);
}

#[test]
fn a_decisions_path_through_a_file_does_not_blame_permissions() {
    let t = Temp::new("status-through-file");
    t.write("precedent.toml", "decisions = \"docs/log.md\"\n");
    t.write("docs", "A file, not a folder.\n");
    let out = run(t.path(), &["status"]);
    assert_eq!(
        (out.code, out.err.as_str()),
        (
            2,
            "precedent: precedent.toml lists docs/log.md as the decisions file, but it can't be read: not a directory. Point decisions at your file of numbered entries, then run this again.\n"
        )
    );
}

// Entries read from half a merge would be wrong ones, so all three stop (§22).
#[test]
fn an_unfinished_merge_in_the_decisions_file_stops_status_impact_and_coverage() {
    let t = repo();
    t.write(
        "DECISIONS.md",
        format!("{DECISIONS}<<<<<<< HEAD\nOne.\n=======\nTwo.\n>>>>>>> work\n"),
    );
    for args in [
        &["status"][..],
        &["status", "--json"],
        &["impact"],
        &["impact", "1"],
        &["coverage"],
    ] {
        let out = run(t.path(), args);
        assert_eq!(out.code, 2, "{args:?}: {}{}", out.out, out.err);
        assert_eq!(out.out, "", "{args:?}");
        assert_eq!(
            out.err,
            "precedent: DECISIONS.md has an unfinished merge. Choose what to keep and delete the <<<<<<<, ======= and >>>>>>> lines, then run this again.\n",
            "{args:?}"
        );
    }
}

#[test]
fn a_folder_given_as_decisions_stops_status_and_says_it_is_a_folder() {
    let t = repo();
    t.write("doc/adr/0001-loans.md", "# Loans\n");
    t.write("precedent.toml", "decisions = \"doc/adr\"\n");
    let out = run(t.path(), &["status"]);
    assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
    assert_eq!(
        out.err,
        "precedent: The decisions path doc/adr is a folder, not a file. precedent reads one file. Write the decisions that still hold in one, such as DECISIONS.md, and point decisions at it, then run this again.\n"
    );
}
