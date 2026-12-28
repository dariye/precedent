//! What counts as a citation in a line, and in a list of numbers.
//! This repo scans its own tests, so in the lines here a `~` stands for the section sign and `Rfc` for `RFC`.

mod common;

use common::{Temp, run, scanned_rows};
use precedent::check;
use precedent::citations::{Cited, find};

fn signed(text: &str) -> String {
    text.replace('~', "\u{a7}").replace("Rfc", "RFC")
}

/// Every citation in the line, as numbers in order. An RFC has an `R` before it.
fn read(text: &str) -> String {
    let found: Vec<String> = find(&signed(text))
        .into_iter()
        .map(|f| match f.cited {
            Cited::Decision(n) => n,
            Cited::Rfc(n) => format!("R{n}"),
        })
        .collect();
    found.join(" ")
}

#[track_caller]
fn reads(cases: &[(&str, &str)]) {
    let got: Vec<(&str, String)> = cases.iter().map(|&(line, _)| (line, read(line))).collect();
    let want: Vec<(&str, String)> = cases
        .iter()
        .map(|&(line, numbers)| (line, numbers.to_string()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn bare_numbers_after_two_signs_are_all_read() {
    reads(&[
        ("~~1, 9", "1 9"),
        ("~~11, 14, 16, 17", "11 14 16 17"),
        ("~~5, 10, 18, 26 and the rest", "5 10 18 26"),
        ("~~3, 4 and 17 means", "3 4 17"),
        ("~~4 and 26.", "4 26"),
        ("~~ 2, 8", "2 8"),
        ("~~1 or 2 & 3, and 4, or 5", "1 2 3 4 5"),
    ]);
}

#[test]
fn a_number_with_its_own_sign_always_goes_on_the_list() {
    reads(&[
        ("~1, ~2 and ~3 say", "1 2 3"),
        ("~1, 2 and ~9 say", "1 2 9"),
        ("~1, ~~2, 3", "1 2 3"),
    ]);
}

#[test]
fn bare_numbers_after_one_sign_need_the_line_or_punctuation_to_end_the_list() {
    reads(&[
        ("(~1, 2, 9)", "1 2 9"),
        ("~1, 2 and 9.", "1 2 9"),
        ("~1, 2, 9", "1 2 9"),
        ("~1, 9   ", "1 9"),
        ("~3, 5 minutes is enough", "3"),
        ("~1, 2 and 9 say", "1"),
        ("~1, 9, and so on", "1"),
        ("~1, 9: more", "1"),
        ("~1, 2,\n9.", "1"),
    ]);
}

#[test]
fn closing_punctuation_ends_a_list_with_at_most_one_space_before_it() {
    let closers = [
        ".", ";", "!", "?", ")", "]", "|", "*", "_", "\"", "'", "`", "-->", "*/", "\u{201c}",
        "\u{201d}", "\u{2018}", "\u{2019}", "\u{ab}", "\u{bb}",
    ];
    for closer in closers {
        assert_eq!(read(&format!("~1, 9{closer}")), "1 9", "{closer:?}");
        assert_eq!(read(&format!("~1, 9 {closer}")), "1 9", "{closer:?}");
    }
    reads(&[("~1, 9  )", "1"), ("_see ~1, 9_ then", "1 9")]);
}

#[test]
fn a_bare_number_that_is_part_of_something_else_is_never_in_a_list() {
    reads(&[
        ("~9, 2026-08-16: Make this one", "9"),
        ("~~1, 2026", "1"),
        ("~~1, 16-08-2026", "1"),
        ("~~1, 16\u{2013}08\u{2013}2026", "1"),
        ("~~1 and 4.5 metres", "1"),
        ("~1, 4.5.", "1"),
        ("~~1, 10:30", "1"),
        ("~~1, 1/2", "1"),
        ("~~1, 50%", "1"),
        ("~~1, 5th", "1"),
        ("~~1, 5\u{e9}", "1"),
        ("~~1, 5_000", "1"),
        ("~~1, 5.", "1 5"),
        ("~~1, 999", "1 999"),
    ]);
}

#[test]
fn a_comma_without_a_space_still_separates_numbers() {
    reads(&[
        ("~~1,2,9", "1 2 9"),
        ("~~12,13,14 and 15", "12 13 14 15"),
        ("~~1-3,9", "1 2 3 9"),
        ("(~1,2,9)", "1 2 9"),
        ("~3, 2,5 litres", "3"),
        // The cost: a decimal comma reads as two numbers.
        ("~~1, 2,5 litres", "1 2 5"),
        ("~~1, 10,000 loans", "1 10 000"),
    ]);
}

#[test]
fn a_table_edge_ends_a_list_however_wide_the_padding() {
    reads(&[("| ~1, 9      | x |", "1 9"), ("| ~1, 9\t | x |", "1 9")]);
}

#[test]
fn a_mark_that_opens_the_next_word_does_not_end_a_list() {
    reads(&[
        ("~3, 5 *minutes* is enough", "3"),
        ("~3, 5 **minutes** is enough", "3"),
        ("~3, 5 _minutes_ is enough", "3"),
        ("~3, 5 \"minutes\" is enough", "3"),
        ("~3, 5 'minutes' is enough", "3"),
        ("~3, 5 `days` is enough", "3"),
        ("~3, 5 \u{201c}minutes\u{201d} is enough", "3"),
        ("~3, 5 !important", "3"),
        ("~1, 9 . Then", "1 9"),
        ("~1, 9. Then", "1 9"),
        ("~1, 9 .Then", "1 9"),
        ("~1, 9 ...and so on", "1 9"),
        ("~3, 5 \u{2026}minutes", "3"),
        ("\"~1, 9\" then", "1 9"),
        ("*~1, 9* then", "1 9"),
        ("~1, 9 */", "1 9"),
        ("~1, 9 |x", "1 9"),
        ("~1, 9 -->x", "1 9"),
        ("~1, 9\"and so on", "1 9"),
    ]);
}

#[test]
fn more_endings_close_a_list() {
    reads(&[
        ("<b>~1, 9</b>", "1 9"),
        ("{~1, 9}", "1 9"),
        ("~1, 9\u{2026}", "1 9"),
        ("~1, 9 \u{2014} the loans", "1 9"),
        ("~3, 5 < 10", "3"),
        ("~3, 5 <em>minutes</em>", "3"),
    ]);
}

// A `~` here would stand for the sign, so these write the sign itself.
#[test]
fn a_tilde_closes_strikethrough_and_not_a_number_after_it() {
    let count = |line: &str| find(line).len();
    assert_eq!(count("~~\u{a7}1, 9~~"), 2);
    assert_eq!(count("~~old \u{a7}1, 9~~"), 2);
    assert_eq!(count("\u{a7}3, 5 ~10 in all"), 1);
    assert_eq!(count("\u{a7}3, 5 ~~minutes~~"), 1);
    // Between two numbers a mark is a rough amount or a range, so it ends nothing.
    assert_eq!(count("\u{a7}3, 5~10 minutes"), 1);
    assert_eq!(count("\u{a7}3, 5\u{2026}10 minutes"), 1);
    assert_eq!(count("\u{a7}3, 5\u{2014}10 minutes"), 1);
}

#[test]
fn a_no_break_space_is_a_space_after_two_signs_and_by_a_separator() {
    reads(&[
        ("~~\u{a0}1, 2", "1 2"),
        ("~~1 and\u{a0}9", "1 9"),
        ("~~1\u{a0}and 9", "1 9"),
        ("~1,\u{a0}9.", "1 9"),
        ("~~2\u{a0}-\u{a0}4", "2 3 4"),
        ("~1, 9\u{a0}.", "1 9"),
        ("~1 -\u{a0}3", "1"),
        ("~1-\u{a0}3", "1"),
        ("the act (~\u{a0}7)", ""),
    ]);
}

#[test]
fn a_range_counts_every_number_in_it() {
    reads(&[
        ("~4-6", "4 5 6"),
        ("~4\u{2013}~6", "4 5 6"),
        ("~4-6 minutes", "4 5 6"),
        ("~~1-9", "1 2 3 4 5 6 7 8 9"),
        ("~~2 - 4", "2 3 4"),
        ("~~2 \u{2013} ~4", "2 3 4"),
        ("~~1, 4-6, 9", "1 4 5 6 9"),
        ("~~1, 4\u{2013}6, 9", "1 4 5 6 9"),
        ("~1, 4-6.", "1 4 5 6"),
        ("~1, 4-6 items", "1"),
        ("~1, ~4-6 items", "1 4 5 6"),
        ("~100-102", "100 101 102"),
    ]);
}

#[test]
fn a_range_that_cannot_be_filled_in_counts_the_two_written_numbers() {
    reads(&[
        ("~6-4", "6 4"),
        ("~4-4", "4 4"),
        ("~01-~03", "01 03"),
        ("~1-03", "1 03"),
        ("~998-~1001", "998 1001"),
        ("~1-~9999999", "1 9999999"),
    ]);
}

#[test]
fn a_spaced_dash_or_an_em_dash_is_not_a_range() {
    reads(&[
        ("~3 - ~5", "3 5"),
        ("~3 \u{2013} ~5 says the opposite", "3 5"),
        ("~3 \u{2014} ~5", "3 5"),
        ("~3\u{2014}~5", "3 5"),
        ("~~3\u{2014}5", "3"),
        ("~3 - 5.", "3"),
        ("~~2  - 4", "2"),
    ]);
}

#[test]
fn dotted_sections_do_not_end_a_list() {
    reads(&[
        ("~4.2", "4"),
        ("~4.2 and ~6.3", "4 6"),
        ("~4.1.3 + ~6", "4 6"),
        ("~4.2-~6", "4 5 6"),
        ("~4.2-6", "4"),
        ("~~4.2, 9", "4 9"),
    ]);
}

#[test]
fn a_plus_only_joins_numbers_with_their_own_sign() {
    reads(&[
        ("~4 + ~6", "4 6"),
        ("~4 + 6.", "4"),
        ("~~4 + 6", "4"),
        ("Rfc 0012 ~4 + ~6", "R0012"),
    ]);
}

#[test]
fn a_separator_has_at_most_one_space_on_each_side() {
    reads(&[
        ("see ~3 and             5.", "3"),
        ("~~1 , 2", "1 2"),
        ("~~1 ,  2", "1"),
        ("~~1  and 2", "1"),
        ("~~1 2", "1"),
        ("~~1, orange", "1"),
        ("~~1 or5", "1"),
    ]);
}

#[test]
fn one_sign_and_a_space_is_not_a_citation() {
    reads(&[
        ("the act (~ 7)", ""),
        ("~1, ~ 7", "1"),
        ("~~  7", ""),
        ("Rfc 6761 ~ 4", ""),
    ]);
}

#[test]
fn a_list_right_after_an_rfc_number_belongs_to_the_rfc() {
    reads(&[
        ("Rfc 0012 ~2 and ~4, DECISIONS ~38", "R0012 38"),
        ("Rfc 0012, ~4", "R0012 4"),
        ("Rfc 0012 ~4 and ~99", "R0012"),
        ("Rfc 0012 ~2\u{2013}~4", "R0012"),
        ("Rfc 6761 ~4.2 and ~6.3", ""),
        ("Rfc 6749 ~4.1.3 + ~6", ""),
        ("[Rfc 0012](rfcs/a.md) ~~2, 4 and 6", "R0012"),
        ("Rfc 0012 ~2 and 4 then ~9", "R0012 9"),
        ("Rfc 0012 ~2 \u{2014} ~4", "R0012 4"),
    ]);
}

#[test]
fn a_number_written_twice_counts_twice() {
    reads(&[("~3, ~3", "3 3")]);
}

/// Only a number from inside a range carries it, as it was written.
#[test]
fn a_number_from_inside_a_range_keeps_the_range_as_written() {
    let ranges = |line: &str| -> Vec<Option<String>> {
        let found = find(&signed(line)).into_iter();
        found.map(|f| f.range.map(|r| r.to_string())).collect()
    };
    let some = |text: &str| Some(signed(text));
    assert_eq!(
        ranges("~4.2\u{2013}~6"),
        [None, some("~4.2\u{2013}~6"), None]
    );
    assert_eq!(ranges("~~1, 4-6"), [None, None, some("4-6"), None]);
    assert_eq!(ranges("~~ 1 - 3"), [None, some("~~ 1 - 3"), None]);
}

const CONFIG: &str = "decisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n";

fn entry(number: u32) -> String {
    format!("## {number}. A rule: **yes**\n\nDecided 2025-01-15.\n\n")
}

/// A repo with decisions 4 and 6.
fn repo() -> Temp {
    let t = Temp::new("citations");
    t.write("precedent.toml", CONFIG);
    t.write("DECISIONS.md", entry(4) + &entry(6));
    t.write("rfcs/README.md", "# RFCs\n");
    t.write("src/a.py", "x = 1\n");
    t
}

#[test]
fn the_finding_for_a_number_inside_a_range_names_the_range() {
    let t = repo();
    t.write("src/a.py", signed("# ~4\u{2013}~6\n"));
    let report = check(t.path()).unwrap();
    let got: Vec<(&str, &str)> = report
        .findings
        .iter()
        .map(|f| (f.problem.as_str(), f.fix.as_str()))
        .collect();
    let problem = signed("~5 is cited by the range ~4\u{2013}~6 but DECISIONS.md has no entry 5.");
    assert_eq!(
        got,
        [(
            problem.as_str(),
            "Split the range so it leaves out 5, or add entry 5 to DECISIONS.md."
        )]
    );
}

// An index row ends a list at the cell's edge, for `status` and `check` alike.
#[test]
fn a_list_in_an_index_row_reaches_status_and_check() {
    let t = repo();
    t.write(
        "rfcs/README.md",
        signed("| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Loans | Accepted | ~4, 99 |\n"),
    );
    t.write("rfcs/0001-loans.md", "# Loans\n\n- **Status**: Accepted\n");
    let status = run(t.path(), &["status", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&status.out).unwrap();
    assert_eq!(json["rfcs"][0]["decisions"], serde_json::json!(["4", "99"]));
    let report = check(t.path()).unwrap();
    let problems: Vec<&str> = report.findings.iter().map(|f| f.problem.as_str()).collect();
    assert_eq!(
        problems,
        [signed("~99 is cited but DECISIONS.md has no entry 99.")]
    );
}

/// Cells padded the way a formatter leaves them.
#[test]
fn a_padded_index_cell_reaches_status_and_check() {
    let t = repo();
    t.write(
        "rfcs/README.md",
        signed("| RFC  | Title | Status   | Decision    |\n| ---- | ----- | -------- | ----------- |\n| 0001 | Loans | Accepted | ~4, 99      |\n"),
    );
    t.write("rfcs/0001-loans.md", "# Loans\n\n- **Status**: Accepted\n");
    assert_eq!(named(&t), serde_json::json!(["4", "99"]));
    assert_eq!(problems(&t), [missing(99)]);
}

// Blanked code is still something on the line, so the list before it has not ended.
#[test]
fn a_code_span_at_the_end_of_a_record_line_does_not_end_a_list() {
    let t = repo();
    t.write(
        "DECISIONS.md",
        entry(4) + &entry(6) + &signed("See ~4, 5 `days`\nand ~6, 7 `days`.\n"),
    );
    t.write(
        "rfcs/README.md",
        signed("| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Loans `v2` | Accepted | ~4, 5 `days` |\n"),
    );
    t.write("rfcs/0001-loans.md", "# Loans\n\n- **Status**: Accepted\n");
    assert_eq!(problems(&t), Vec::<String>::new());
    assert_eq!(named(&t), serde_json::json!(["4"]));
}

#[test]
fn a_code_span_between_an_rfc_number_and_its_section_changes_nothing() {
    let t = repo();
    t.write(
        "DECISIONS.md",
        entry(4) + &entry(6) + &signed("RFC 6761 `x` ~9 says so.\n"),
    );
    assert_eq!(problems(&t), Vec::<String>::new());
}

/// The decisions `status` shows for the first RFC.
fn named(t: &Temp) -> serde_json::Value {
    let status = run(t.path(), &["status", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&status.out).unwrap();
    json["rfcs"][0]["decisions"].clone()
}

fn problems(t: &Temp) -> Vec<String> {
    let report = check(t.path()).unwrap();
    report.findings.into_iter().map(|f| f.problem).collect()
}

fn missing(number: u32) -> String {
    signed(&format!(
        "~{number} is cited but DECISIONS.md has no entry {number}."
    ))
}

/// Ways a Decision cell gets written. Only decisions 4 and 6 exist.
const CELLS: [&str; 30] = [
    "~4, 99",
    "~4, 99      ",
    "[~4](../DECISIONS.md), 99",
    "~4, [99](../DECISIONS.md)",
    "[~4, 99](../DECISIONS.md)",
    "[more](../DECISIONS.md \"~99\")",
    "**~4**, 99",
    "~4, **99**",
    "**~4, 99**",
    "~4, *99*",
    "~~old~~ ~4, 99",
    "~4, 99<br>",
    "~4, 99 <br/> later",
    "<b>~4, 99</b>",
    "~4, 99 <!-- later -->",
    "<!-- ~99 --> ~4",
    "~4, 99 `x`",
    "`~99` ~4",
    "~4, 99 \\| 98",
    "~4&nbsp;, 99",
    "~4, 99&nbsp;",
    "~~4,99",
    "~~4, 99 &amp; 98",
    "~4-6",
    "~4 and ~99",
    "~4, 99.",
    "~4, 99 (new)",
    "~4, 99 days",
    "RFC 6761 ~99",
    "",
];

// Whatever `status` says an index row names, `check` has looked at, and the other way round.
#[test]
fn status_and_check_read_the_same_decisions_from_an_index_cell() {
    let t = repo();
    t.write("rfcs/0001-loans.md", "# Loans\n\n- **Status**: Accepted\n");
    let unknown = |numbers: Vec<String>| {
        let mut numbers: Vec<String> = numbers
            .into_iter()
            .filter(|n| n != "4" && n != "6")
            .collect();
        numbers.sort();
        numbers.dedup();
        numbers
    };
    let mut differ = Vec::new();
    for cell in CELLS {
        // The cell is last with and without its closing pipe, and then has a column after it.
        for row in [
            format!("| 0001 | Loans | Accepted | {cell} |"),
            format!("| 0001 | Loans | Accepted | {cell}"),
            format!("| 0001 | Loans | {cell} | Accepted |"),
        ] {
            let middle = row.ends_with("Accepted |");
            let head = if middle {
                "| RFC | Title | Decision | Status |"
            } else {
                "| RFC | Title | Status | Decision |"
            };
            t.write(
                "rfcs/README.md",
                signed(&format!("{head}\n| --- | --- | --- | --- |\n{row}\n")),
            );
            let status = unknown(serde_json::from_value(named(&t)).unwrap());
            let check = unknown(
                problems(&t)
                    .iter()
                    .filter_map(|p| p.strip_prefix('\u{a7}'))
                    .filter_map(|p| p.split_once(' ').map(|(n, _)| n.to_string()))
                    .collect(),
            );
            if status != check {
                differ.push(format!("{row:?}: status {status:?}, check {check:?}"));
            }
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// Every decision number in the line, with a `.` behind those that count only when they exist.
fn marked(line: &str) -> String {
    let found: Vec<String> = find(&signed(line))
        .into_iter()
        .filter_map(|f| match f.cited {
            Cited::Decision(n) if f.dotted => Some(format!("{n}.")),
            Cited::Decision(n) => Some(n),
            Cited::Rfc(_) => None,
        })
        .collect();
    found.join(" ")
}

// A number with a dot and a digit is marked, and each number in a list is judged by itself (§9).
#[test]
fn a_number_followed_by_a_dot_and_a_digit_is_marked() {
    let cases = [
        ("~3.5", "3."),
        ("~~3.5", "3."),
        ("~4.1.3 and ~9", "4. 9"),
        ("~3. 5 days", "3"),
        ("~3.x", "3"),
        ("~~1, 9.", "1 9"),
        ("~3.1-~5.2", "3. 4. 5."),
        ("~3-~5.2", "3 4. 5."),
        ("~4-~6.2", "4 5. 6."),
        ("~4.2-~6", "4. 5. 6"),
        ("~63.2-~63.5", "63. 63."),
    ];
    let got: Vec<(&str, String)> = cases.iter().map(|&(l, _)| (l, marked(l))).collect();
    let want: Vec<(&str, String)> = cases.iter().map(|&(l, n)| (l, n.to_string())).collect();
    assert_eq!(got, want);
}

const ONE: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

fn dotted_repo(code: &str) -> Temp {
    let t = Temp::new("dotted");
    t.write(
        "precedent.toml",
        "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\nrfcs = \"rfcs\"\ncode = [\"src\"]\n",
    );
    t.write(
        "PRODUCT.md",
        signed("# Rules\n\n- A standard says so (~99.4).\n"),
    );
    t.write("DECISIONS.md", ONE);
    t.write("rfcs/README.md", "# RFCs\n");
    t.write("src/a.py", signed(code));
    t
}

// A dotted number whose decision doesn't exist is neither reported nor counted (§9).
#[test]
fn a_dotted_number_with_no_decision_is_neither_reported_nor_counted() {
    let t = dotted_repo("# ~63.2 ~1.5 ~99.1-~99.3\n");
    let out = run(t.path(), &["check", "--strict"]);
    assert_eq!(out.code, 0, "{}", out.out);
    let rows = scanned_rows(&out.out);
    assert!(
        rows.contains(&"PRODUCT.md 0 citations".to_string()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&"src 1 citation 1 file".to_string()),
        "{rows:?}"
    );
}

#[test]
fn a_plain_missing_number_beside_a_dotted_one_is_still_reported() {
    let t = dotted_repo("# ~63.2 and ~9\n");
    let found = check(t.path()).unwrap().findings;
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].problem.contains(&signed("~9 is cited")),
        "{found:#?}"
    );
}

/// The repo with one accepted RFC that names `header`, with `row` in its index row.
fn naming(header: &str, row: &str) -> Temp {
    let t = dotted_repo("x = 1\n");
    t.write(
        "rfcs/README.md",
        signed(&format!(
            "| RFC | Title | Status | Decision |\n| --- | --- | --- | --- |\n| 0001 | Holds | Accepted | {row} |\n"
        )),
    );
    t.write(
        "rfcs/0001-holds.md",
        signed(&format!(
            "# Holds\n\n- **Status**: Accepted\n- **Decision**: {header}\n"
        )),
    );
    t
}

// An accepted RFC that names only a missing dotted decision names none (§9).
#[test]
fn an_rfc_that_names_only_a_missing_dotted_decision_names_none() {
    for (header, row) in [("~99.2", ""), ("", "~99.2")] {
        let t = naming(header, row);
        let found = check(t.path()).unwrap().findings;
        let kinds: Vec<&str> = found.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, ["accepted-rfc-without-decision"], "{header} {row}");
        let status = run(t.path(), &["status"]);
        assert!(!status.out.contains(&signed("~99")), "{}", status.out);
    }
    let t = naming("~1.2", "~99.2");
    assert!(check(t.path()).unwrap().findings.is_empty());
    let status = run(t.path(), &["status"]);
    assert!(
        status.out.contains(&signed("Accepted  ~1  Holds")),
        "{}",
        status.out
    );
}

// With no decisions file to ask, nobody can say the number doesn't exist (§9).
#[test]
fn with_no_readable_decisions_file_a_dotted_number_still_counts() {
    let t = naming("~99.2", "");
    t.write("src/a.py", signed("# ~63.2\n"));
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    let report = check(t.path()).unwrap();
    let kinds: Vec<&str> = report.findings.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, ["missing-path"]);
    // The library's text holds its colours, which only the command line takes out.
    let out = anstream::adapter::strip_str(&report.render(false)).to_string();
    assert!(
        scanned_rows(&out).contains(&"src 1 citation 1 file".to_string()),
        "{out}"
    );
}
