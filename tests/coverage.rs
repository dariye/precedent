//! `coverage`: the decisions no test cites, split into deliberate and gaps.
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Temp, run};

fn decision(n: u32) -> String {
    format!("§{n}")
}

const CONFIG: &str = "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\ntests = [\"tests\"]\n";

fn entry(number: u32, title: &str, body: &str) -> String {
    format!("## {number}. {title}: **yes**\n\nDecided 2025-01-15.\n{body}\n\n")
}

/// A library's repo with these entries, whose test file cites the numbers in `tested`.
fn repo(entries: &[String], tested: &[u32]) -> Temp {
    let t = Temp::new("coverage");
    t.write("precedent.toml", CONFIG);
    t.write(
        "DECISIONS.md",
        format!("# Decisions\n\n{}", entries.concat()),
    );
    t.write("src/a.py", "x = 1\n");
    let cited: String = tested
        .iter()
        .map(|n| format!("# {}\n", decision(*n)))
        .collect();
    t.write("tests/test_a.py", cited);
    t
}

fn text(t: &Temp) -> String {
    let out = run(t.path(), &["coverage"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    out.out
}

// Each way an entry can stand: a `No test:` line with a reason, one without, none at all,
// a citing test, both, and a line that is only shown as an example (§12).
#[test]
fn coverage_splits_untested_decisions_into_gaps_and_deliberate() {
    let entries = [
        entry(1, "Language", "**No test:** only one is used here"),
        entry(2, "Holds", "**No test:**"),
        entry(3, "Late fees", "Nothing about tests."),
        entry(4, "Loan length", "Two weeks."),
        entry(5, "Renewals", "**No test:** it was hard"),
        entry(6, "Cards", "A `**No test:**` line is shown by one command."),
        entry(10, "Branches", ""),
    ];
    let t = repo(&entries, &[4, 5]);
    // A citation in code is not a test.
    t.write("src/a.py", format!("# {}\n", decision(3)));
    let want = format!(
        "Gaps: no test cites these.
  {two}   Holds: its No test line gives no reason
  {three}   Late fees
  {six}   Cards
  {ten}  Branches

No test, on purpose:
  {one}   Language: only one is used here

Out of date: a test cites these, so remove their No test line.
  {five}   Renewals

2 of 7 decisions are cited by a test.
",
        one = decision(1),
        two = decision(2),
        three = decision(3),
        five = decision(5),
        six = decision(6),
        ten = decision(10),
    );
    assert_eq!(text(&t), want);
}

#[test]
fn coverage_says_in_one_sentence_when_every_decision_is_tested() {
    let entries = [entry(1, "A", ""), entry(2, "B", "")];
    assert_eq!(
        text(&repo(&entries, &[1, 2])),
        "All 2 decisions are cited by a test.\n"
    );
    assert_eq!(
        text(&repo(&entries[..1], &[1])),
        "The only decision is cited by a test.\n"
    );
}

#[test]
fn coverage_says_when_there_are_no_gaps_but_some_have_no_test_on_purpose() {
    let entries = [entry(1, "A", ""), entry(2, "B", "**No test:** a name")];
    let want = format!(
        "No gaps: every decision is cited by a test or says why it has none.

No test, on purpose:
  {two}  B: a name

1 of 2 decisions is cited by a test.
",
        two = decision(2)
    );
    assert_eq!(text(&repo(&entries, &[1])), want);
}

// With no `tests` key nothing counts as tested, and it says so (§12).
#[test]
fn coverage_says_when_precedent_toml_lists_no_tests() {
    let entries = [entry(1, "A", ""), entry(2, "B", "**No test:** a name")];
    let want = format!(
        "precedent.toml lists no tests, so no decision counts as tested.

Gaps: no test cites these.
  {one}  A

No test, on purpose:
  {two}  B: a name

0 of 2 decisions are cited by a test.
",
        one = decision(1),
        two = decision(2)
    );
    for tests in ["", "tests = []\n"] {
        let t = repo(&entries, &[1]);
        t.write(
            "precedent.toml",
            format!("decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n{tests}"),
        );
        assert_eq!(text(&t), want, "{tests:?}");
    }
}

// Two entries with one number are one decision (§22).
#[test]
fn coverage_lists_a_repeated_number_once() {
    let entries = [entry(1, "A", ""), entry(1, "Again", "**No test:** a copy")];
    let want = format!(
        "No gaps: every decision is cited by a test or says why it has none.

No test, on purpose:
  {one}  A: a copy

0 of 1 decision is cited by a test.
check finds 1 error, so this list may be incomplete. Run precedent check.
",
        one = decision(1)
    );
    assert_eq!(text(&repo(&entries, &[])), want);
}

// An empty list would read as nothing to do (§22).
#[test]
fn coverage_says_when_there_is_no_numbered_entry() {
    assert_eq!(
        text(&repo(&[], &[])),
        "DECISIONS.md has no numbered entries yet. Add one as ## 1. Title: **choice**.\n"
    );
}

// What `check` would report doesn't stop it, and the line about it comes last (§22).
#[test]
fn coverage_says_it_may_be_incomplete_when_check_finds_errors() {
    let entries = [entry(1, "A", "")];
    let out = text(&repo(&entries, &[1, 9, 8]));
    assert_eq!(
        out,
        "The only decision is cited by a test.\ncheck finds 2 errors, so this list may be incomplete. Run precedent check.\n"
    );
}

#[test]
fn a_decisions_file_that_cannot_be_read_stops_coverage_with_exit_code_2() {
    let t = repo(&[], &[]);
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    let out = run(t.path(), &["coverage"]);
    assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
    assert!(out.err.contains("there is no such file"), "{}", out.err);
}

#[test]
fn coverage_counts_a_decision_a_test_cites_later_in_a_list() {
    let t = repo(&[entry(1, "A", ""), entry(2, "B", "")], &[]);
    t.write("tests/test_a.py", format!("# \u{a7}{}, 2\n", decision(1)));
    assert_eq!(text(&t), "All 2 decisions are cited by a test.\n");
}
