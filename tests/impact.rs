//! `impact`: the places citing a decision, one named or each one the branch changed.
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Temp, run};

fn decision(n: u32) -> String {
    format!("§{n}")
}

fn rfc(n: &str) -> String {
    format!("RFC {n}")
}

const CONFIG: &str = "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\ntests = [\"tests\"]\n";

fn entry(number: u32, title: &str, body: &str) -> String {
    format!("## {number}. {title}: **yes**\n\nDecided 2025-01-15.\n{body}\n\n")
}

/// A library's repo where decision 1 is cited from every kind of place.
fn fill(t: &Temp, under: &str) {
    let one = decision(1);
    let write = |rel: &str, content: String| t.write(&format!("{under}{rel}"), content);
    write("precedent.toml", CONFIG.to_string());
    write("PRODUCT.md", format!("# Rules\n\n- Two weeks ({one}).\n"));
    write(
        "DECISIONS.md",
        format!(
            "# Decisions\n\n{}{}",
            // An entry naming its own number isn't a place to go and check.
            entry(1, "Loan length", &format!("This is {one}.")),
            entry(2, "Late fees", &format!("Follows from {one}.")),
        ),
    );
    write(
        "rfcs/README.md",
        format!(
            "| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Loans | Accepted | {one} |\n| 0002 | Holds | Draft | |\n"
        ),
    );
    write(
        "rfcs/0001-loans.md",
        format!(
            "# {}: Loans\n\n- **Status**: Accepted\n\nSee {one}.\n",
            rfc("0001")
        ),
    );
    write(
        "rfcs/0002-holds.md",
        format!("# Holds\n\n- **Status**: Draft\n\nSee {one}.\n"),
    );
    // Two citations on one line are one place.
    write("src/a.py", format!("x = 1\n# {one} and {one}\n"));
    write("tests/test_a.py", format!("# {one}\n"));
}

fn repo() -> Temp {
    let t = Temp::new("impact");
    fill(&t, "");
    t
}

fn every_place() -> String {
    "  code
    src/a.py:2
  tests
    tests/test_a.py:1
  records
    DECISIONS.md:11
    PRODUCT.md:3
    rfcs/0001-loans.md:5
    rfcs/README.md:3
"
    .to_string()
}

// Every place citing one decision, without git, however the number is typed (§11).
#[test]
fn impact_of_one_decision_lists_every_place_citing_it() {
    let t = repo();
    let want = format!("{}: Loan length\n{}", decision(1), every_place());
    for arg in [decision(1), "1".to_string()] {
        let out = run(t.path(), &["impact", &arg]);
        assert_eq!(
            (out.code, out.out.as_str()),
            (0, want.as_str()),
            "{}",
            out.err
        );
    }
}

#[test]
fn impact_of_one_decision_says_when_nothing_cites_it() {
    let t = repo();
    let out = run(t.path(), &["impact", "2"]);
    assert_eq!(
        out.out,
        format!("{}: Late fees\n  Nothing cites it yet.\n", decision(2)),
        "{}",
        out.err
    );
}

// What `check` would report doesn't stop it, and the line about it comes last (§22).
#[test]
fn impact_of_one_decision_says_it_may_be_incomplete_when_check_finds_errors() {
    let t = repo();
    t.write("src/b.py", format!("# {}\n", decision(9)));
    let out = run(t.path(), &["impact", "2"]);
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(
        out.out.ends_with(
            "  Nothing cites it yet.\ncheck finds 1 error, so this list may be incomplete. Run precedent check.\n"
        ),
        "{}",
        out.out
    );
}

#[test]
fn a_number_with_no_entry_stops_impact_with_exit_code_2() {
    let cases = [
        ("9", "DECISIONS.md has no entry 9."),
        ("01", "DECISIONS.md has no entry 01."),
        ("seven", "\"seven\" isn't a decision number."),
        ("", "\"\" isn't a decision number."),
    ];
    let t = repo();
    for (arg, mention) in cases {
        let out = run(t.path(), &["impact", arg]);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{arg}: {}", out.err);
        assert!(out.err.contains(mention), "{arg}: {}", out.err);
    }
    t.write("DECISIONS.md", "# Decisions\n");
    let out = run(t.path(), &["impact", "1"]);
    assert_eq!(out.code, 2, "{}", out.err);
    assert_eq!(
        out.err,
        "precedent: DECISIONS.md has no numbered entries yet. Add one as ## 1. Title: **choice**.\n"
    );
}

// Two RFCs with one number both bring in its index row, which is still one place to check (§11).
#[test]
fn an_index_row_shared_by_two_rfcs_is_listed_once() {
    let t = repo();
    t.write("rfcs/0001-again.md", "# Again\n\n- **Status**: Accepted\n");
    let out = run(t.path(), &["impact", "1"]);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(
        out.out.matches("rfcs/README.md:3\n").count(),
        1,
        "{}",
        out.out
    );
}

#[test]
fn impact_lists_a_decision_cited_later_in_a_list() {
    let t = repo();
    t.write("src/b.py", format!("# \u{a7}{}, 2\n", decision(1)));
    let out = run(t.path(), &["impact", "2"]);
    assert_eq!(
        out.out,
        format!("{}: Late fees\n  code\n    src/b.py:1\n", decision(2)),
        "{}",
        out.err
    );
}
