//! The shared picture of a repo, and the citation counts `check` shows from it.
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Temp, run, scanned_rows};
use precedent::citations::Cited;
use precedent::records::Status;
use precedent::repo::{Kind, Repo, Rfc, RfcFolder};

fn decision(n: u32) -> String {
    format!("§{n}")
}

fn rfc(n: &str) -> String {
    format!("RFC {n}")
}

const CONFIG: &str = "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\ntests = [\"tests\"]\n";

/// A repo with every kind of place a decision can be cited from.
fn repo() -> Temp {
    let t = Temp::new("model");
    let one = decision(1);
    t.write("precedent.toml", CONFIG);
    t.write("PRODUCT.md", format!("# Rules\n\n- Two weeks ({one}).\n"));
    t.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n\n## 2. Late fees: **none**\n\nDecided 2025-01-16. It follows from ".to_string()
            + &one
            + ".\n",
    );
    t.write(
        "rfcs/README.md",
        format!("| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Loans | Accepted | {one} |\n| 0002 | Holds | Draft | |\n"),
    );
    t.write(
        "rfcs/0001-loans.md",
        format!(
            "# {}: Loans\n\n- **Status**: Accepted\n\nSee {one}.\n",
            rfc("0001")
        ),
    );
    t.write(
        "rfcs/0002-holds.md",
        format!("# Holds\n\n- **Status**: Draft\n\nSee {one}.\n"),
    );
    t.write("src/a.py", "x = 1\n");
    t.write(
        "tests/test_a.py",
        format!("# {one}, {} and {}\n", decision(2), rfc("0001")),
    );
    t
}

fn scanned(t: &Temp) -> Vec<String> {
    let out = run(t.path(), &["check"]);
    let rows = scanned_rows(&out.out);
    assert!(!rows.is_empty(), "nothing scanned\n{}{}", out.out, out.err);
    rows
}

fn rfcs(model: &Repo) -> &[Rfc] {
    match &model.rfcs {
        RfcFolder::Read { rfcs, .. } => rfcs,
        other => panic!("the RFC folder should be read, got {other:?}"),
    }
}

// Each path shows how many citations were found under it, 0 included (§22).
// Accepted RFCs and their index rows count. Draft ones add none.
#[test]
fn check_shows_the_citations_found_under_each_path() {
    let t = repo();
    assert_eq!(
        scanned(&t),
        [
            "PRODUCT.md 1 citation",
            "DECISIONS.md 1 citation 2 decisions",
            "rfcs 3 citations 2 RFCs",
            "src 0 citations 1 file",
            "tests 3 citations 1 file",
        ]
    );
}

// A count of 0 would say a file was read, so a file that wasn't has none (§22).
#[test]
fn a_rules_file_that_cannot_be_read_has_no_citation_count() {
    let t = repo();
    t.write("PRODUCT.md", b"# caf\xe9\n");
    let rows = scanned(&t);
    assert_eq!(rows[0], "PRODUCT.md", "{rows:?}");
    assert!(rows[1].ends_with(" 2 decisions"), "{rows:?}");
}

#[test]
fn every_citation_has_its_file_line_kind_and_target() {
    let t = repo();
    let model = Repo::load(t.path()).unwrap();
    let got: Vec<_> = model
        .citations
        .iter()
        .map(|c| (c.file.as_str(), c.line, c.kind, &c.cited))
        .collect();
    let d = |n: &str| Cited::Decision(n.to_string());
    let own = Cited::Rfc("0001".to_string());
    let want = [
        ("PRODUCT.md", 3, Kind::Rules, &d("1")),
        ("DECISIONS.md", 9, Kind::Decisions, &d("1")),
        ("rfcs/0001-loans.md", 1, Kind::Rfc, &own),
        ("rfcs/0001-loans.md", 5, Kind::Rfc, &d("1")),
        ("rfcs/README.md", 3, Kind::Rfc, &d("1")),
        ("tests/test_a.py", 1, Kind::Test, &d("1")),
        ("tests/test_a.py", 1, Kind::Test, &d("2")),
        ("tests/test_a.py", 1, Kind::Test, &own),
    ];
    assert_eq!(got, want);
}

// A file under both `code` and `tests` is a test (§12), and is counted under both paths.
#[test]
fn a_file_under_both_code_and_tests_is_a_test() {
    let t = repo();
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\ntests = [\"src/checks\"]\n",
    );
    t.write("src/a.py", format!("# {}\n", decision(1)));
    t.write("src/checks/b.py", format!("# {}\n", decision(2)));
    let model = Repo::load(t.path()).unwrap();
    let kinds: Vec<_> = model
        .citations
        .iter()
        .filter(|c| c.kind != Kind::Decisions)
        .map(|c| (c.file.as_str(), c.kind))
        .collect();
    assert_eq!(
        kinds,
        [("src/a.py", Kind::Code), ("src/checks/b.py", Kind::Test)]
    );
    let folders: Vec<_> = model
        .folders
        .iter()
        .map(|f| (f.path.as_str(), f.files, f.citations))
        .collect();
    assert_eq!(folders, [("src", 2, 2), ("src/checks", 1, 1)]);
}

#[test]
fn an_entry_keeps_its_title_choice_lines_text_and_date() {
    let t = repo();
    t.write(
        "DECISIONS.md",
        "# Decisions\n\n## 1. Loan `length`: **two weeks**\n\nDecided 2025-01-15.\n\n## 2. Late fees \u{2014} **none**\n\nText.\n## 2. Holds\n## 3. Fines: **small** and **rare**\n",
    );
    let entries = Repo::load(t.path()).unwrap().decisions.unwrap();
    let got: Vec<_> = entries
        .iter()
        .map(|d| {
            (
                d.number.as_str(),
                d.title.as_str(),
                d.line,
                d.end_line,
                d.date.as_deref(),
                d.choice.as_deref(),
            )
        })
        .collect();
    // Both entries numbered 2 are kept.
    assert_eq!(
        got,
        [
            (
                "1",
                "Loan length",
                3,
                6,
                Some("2025-01-15"),
                Some("two weeks")
            ),
            ("2", "Late fees", 7, 9, None, Some("none")),
            ("2", "Holds", 10, 10, None, None),
            ("3", "Fines", 11, 11, None, Some("small rare")),
        ]
    );
    assert_eq!(
        entries[1].text,
        "## 2. Late fees \u{2014} **none**\n\nText.\n"
    );
}

// The `No test:` line is bold text at the start of a line, and code doesn't count (§12).
#[test]
fn an_entry_keeps_the_reason_on_its_no_test_line() {
    let cases: [(&str, Option<&str>); 9] = [
        (
            "**No test:** only one is used here",
            Some("only one is used here"),
        ),
        ("**no TEST:** any case", Some("any case")),
        (
            "**No test:** `init` asks nothing",
            Some("`init` asks nothing"),
        ),
        ("**No test:** `init`", Some("`init`")),
        ("**No test:**", Some("")),
        ("Nothing about tests.", None),
        ("A `**No test:**` line is shown only by one command.", None),
        ("```\n**No test:** an example\n```", None),
        ("It has a **No test:** line in the middle.", None),
    ];
    for (body, want) in cases {
        let t = repo();
        t.write(
            "DECISIONS.md",
            format!("## 1. A: **x**\n\nDecided 2025-01-15.\n{body}\n\n## 2. B: **y**\n"),
        );
        let entries = Repo::load(t.path()).unwrap().decisions.unwrap();
        assert_eq!(entries[0].no_test.as_deref(), want, "{body}");
        assert_eq!(entries[1].no_test, None, "{body}");
    }
}

#[test]
fn a_missing_decisions_file_is_not_the_same_as_an_empty_one() {
    let t = repo();
    t.write("DECISIONS.md", "# Decisions\n");
    assert!(Repo::load(t.path()).unwrap().decisions.unwrap().is_empty());
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    assert!(Repo::load(t.path()).unwrap().decisions.is_none());
}

// An RFC's title, decisions and `Built:` line (§13).
#[test]
fn an_rfc_keeps_its_title_built_line_and_the_decisions_it_names() {
    let t = repo();
    t.write(
        "rfcs/README.md",
        format!(
            "| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Old name | Accepted | {} |\n| 0002 | Holds by post | Draft | |\n",
            decision(2)
        ),
    );
    t.write(
        "rfcs/0001-loans.md",
        format!(
            "# {}: Loans\n\n- **built**: 2025-02-01, part A\n  and more\n- **Status**: Accepted\n- **Decision**: {}, {}\n",
            rfc("0001"),
            decision(1),
            decision(2)
        ),
    );
    t.write("rfcs/0002-holds.md", "- **Status**: Draft\n- Built:\n");
    t.write("rfcs/0003-fines.md", "- **Status**: Parked\n");
    let model = Repo::load(t.path()).unwrap();
    let got: Vec<_> = rfcs(&model)
        .iter()
        .map(|r| {
            (
                r.number.as_str(),
                r.title.as_str(),
                r.status,
                r.built.as_deref(),
                r.decisions.join(" "),
                r.rows.len(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "0001",
                "Loans",
                Status::Accepted,
                Some("2025-02-01, part A"),
                "1 2".to_string(),
                1
            ),
            (
                "0002",
                "Holds by post",
                Status::Draft,
                None,
                String::new(),
                1
            ),
            (
                "0003",
                "0003-fines.md",
                Status::Unknown,
                None,
                String::new(),
                0
            ),
        ]
    );
}

// `Built:` says what shipped on its own line, so nothing below that line is part of it (§13).
#[test]
fn a_built_line_ends_where_its_line_does() {
    let cases = [
        ("- Built: 2025-02-01\n  - part A\n", Some("2025-02-01")),
        ("- Built: 2025-02-01\n\n  Later text.\n", Some("2025-02-01")),
        ("- Built:\n  - part A\n", None),
        ("- Built:\n\n  Later text.\n", None),
        ("- Built: 2025-02-01\n  ### Part\n", Some("2025-02-01")),
        (
            "- Built: 2025-02-01\n\n  | a | b |\n  | - | - |\n",
            Some("2025-02-01"),
        ),
        (
            "- Built: 2025-02-01\n  | a | b |\n  | - | - |\n",
            Some("2025-02-01"),
        ),
    ];
    for (item, want) in cases {
        let t = repo();
        t.write("rfcs/0002-holds.md", format!("- Status: Draft\n{item}"));
        let model = Repo::load(t.path()).unwrap();
        assert_eq!(rfcs(&model)[1].built.as_deref(), want, "{item:?}");
    }
}
