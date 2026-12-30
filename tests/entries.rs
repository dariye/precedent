//! `entries` and `entries --json` (§6, §7, §22, §27, RFC 0007).
//! Section signs in fixtures are written as `\u{a7}` so only the citations above count here.

mod common;

use common::{Temp, examples_dir, run};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn text(t: &Temp) -> String {
    let out = run(t.path(), &["entries"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    assert_eq!(out.err, "");
    out.out
}

fn parsed(t: &Temp) -> Value {
    let out = run(t.path(), &["entries", "--json"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    assert_eq!(out.err, "");
    serde_json::from_str(&out.out).unwrap_or_else(|e| panic!("{e} in\n{}", out.out))
}

// Em dash heading, fenced heading ignored, missing choice, missing date, several dates (first
// wins), and a number used twice listed twice (§6, §7, §22).
#[test]
fn entries_lists_every_entry_in_file_order_as_text_and_json() {
    let t = Temp::new("entries-all");
    t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    t.write(
        "DECISIONS.md",
        concat!(
            "# Decisions\n\n",
            "## 1. Lending period: **three weeks**\n\n",
            "Decided 2026-01-10, and changed 2026-04-18.\n\n",
            "```markdown\n",
            "## 9. Inside a fence: **ignored**\n",
            "```\n\n",
            "## 2. Late fees \u{2014} **none**\n\n",
            "No date here.\n\n",
            "## 3. Reminders\n\n",
            "Decided 2026-02-01.\n\n",
            "## 2. Duplicate number: **kept until check runs**\n\n",
            "Decided 2026-03-05.\n",
        ),
    );

    assert_eq!(
        text(&t),
        concat!(
            "\u{a7}1: Lending period: three weeks\n",
            "\u{a7}2: Late fees: none\n",
            "\u{a7}3: Reminders\n",
            "\u{a7}2: Duplicate number: kept until check runs\n",
            "\n",
            "4 decisions in DECISIONS.md.\n",
        )
    );

    assert_eq!(
        parsed(&t),
        json!({
            "file": "DECISIONS.md",
            "decisions": [
                {
                    "number": "1",
                    "title": "Lending period",
                    "choice": "three weeks",
                    "date": "2026-01-10",
                    "line": 3,
                    "end_line": 9,
                    "text": "## 1. Lending period: **three weeks**\n\nDecided 2026-01-10, and changed 2026-04-18.\n\n```markdown\n## 9. Inside a fence: **ignored**\n```"
                },
                {
                    "number": "2",
                    "title": "Late fees",
                    "choice": "none",
                    "date": null,
                    "line": 11,
                    "end_line": 13,
                    "text": "## 2. Late fees \u{2014} **none**\n\nNo date here."
                },
                {
                    "number": "3",
                    "title": "Reminders",
                    "choice": null,
                    "date": "2026-02-01",
                    "line": 15,
                    "end_line": 17,
                    "text": "## 3. Reminders\n\nDecided 2026-02-01."
                },
                {
                    "number": "2",
                    "title": "Duplicate number",
                    "choice": "kept until check runs",
                    "date": "2026-03-05",
                    "line": 19,
                    "end_line": 21,
                    "text": "## 2. Duplicate number: **kept until check runs**\n\nDecided 2026-03-05."
                }
            ]
        })
    );
}

#[test]
fn one_entry_in_a_subfolder_uses_the_singular_and_matches_status_json_path() {
    let t = Temp::new("entries-one");
    t.write(
        "precedent.toml",
        "decisions = \"./docs/decisions/log.md\"\n",
    );
    t.write(
        "docs/decisions/log.md",
        "## 1. Loan length: **21 days**\n\nDecided 2026-03-01.\n",
    );

    assert_eq!(
        text(&t),
        "\u{a7}1: Loan length: 21 days\n\n1 decision in docs/decisions/log.md.\n"
    );
    let entries_json = parsed(&t);
    let status_out = run(t.path(), &["status", "--json"]);
    assert_eq!(status_out.code, 0, "{}", status_out.err);
    let status_json: Value = serde_json::from_str(&status_out.out).unwrap();
    assert_eq!(entries_json["file"], json!("docs/decisions/log.md"));
    assert_eq!(entries_json["file"], status_json["paths"]["decisions"]);
}

#[test]
fn an_empty_decisions_file_shows_how_to_add_one_and_gives_an_empty_json_list() {
    let t = Temp::new("entries-empty");
    t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    t.write("DECISIONS.md", "# Decisions\n\nNothing settled yet.\n");

    assert_eq!(
        text(&t),
        "DECISIONS.md has no numbered entries yet. Add one as ## 1. Title: **choice**.\n"
    );
    assert_eq!(
        parsed(&t),
        json!({
            "file": "DECISIONS.md",
            "decisions": []
        })
    );
}

#[test]
fn text_and_end_line_stop_at_the_last_non_blank_line_with_crlf_and_without_a_final_newline() {
    let lf = concat!(
        "# Decisions\n\n",
        "## 1. Loans: **21 days**\n\n",
        "Decided 2026-03-01.\n",
        "   \n",
        "\n",
        "## 2. Renewals: **one**\n\n",
        "Decided 2026-03-02.",
    );
    for (tag, content) in [
        ("no-last-newline", lf.to_string()),
        ("trailing-blanks", format!("{lf}\n\n  \n")),
        ("crlf", format!("{}\r\n\r\n", lf.replace('\n', "\r\n"))),
    ] {
        let t = Temp::new(&format!("entries-trim-{tag}"));
        t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
        t.write("DECISIONS.md", content);
        let got = parsed(&t);
        assert_eq!(got["decisions"][0]["line"], json!(3), "{tag}: {got}");
        assert_eq!(got["decisions"][0]["end_line"], json!(5), "{tag}: {got}");
        assert_eq!(
            got["decisions"][0]["text"],
            json!("## 1. Loans: **21 days**\n\nDecided 2026-03-01."),
            "{tag}: {got}"
        );
        assert_eq!(got["decisions"][1]["line"], json!(8), "{tag}: {got}");
        assert_eq!(got["decisions"][1]["end_line"], json!(10), "{tag}: {got}");
        assert_eq!(
            got["decisions"][1]["text"],
            json!("## 2. Renewals: **one**\n\nDecided 2026-03-02."),
            "{tag}: {got}"
        );
    }
}

#[test]
fn unusable_config_or_decisions_file_exits_with_2_and_empty_stdout() {
    for args in [&["entries"][..], &["entries", "--json"]] {
        let no_toml = Temp::new("entries-no-toml");
        let out = run(no_toml.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert!(
            out.err.contains("there is no precedent.toml"),
            "{}",
            out.err
        );

        let unknown_key = Temp::new("entries-unknown-key");
        unknown_key.write(
            "precedent.toml",
            "decisions = \"DECISIONS.md\"\nextra = \"x\"\n",
        );
        unknown_key.write("DECISIONS.md", "# Decisions\n");
        let out = run(unknown_key.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert!(out.err.contains("unknown field"), "{}", out.err);

        let missing = Temp::new("entries-missing");
        missing.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
        let out = run(missing.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert_eq!(
            out.err,
            "precedent: precedent.toml lists DECISIONS.md as the decisions file, but there is no such file. Create it, or point decisions at your file of numbered entries.\n"
        );

        let folder = Temp::new("entries-folder");
        folder.write("precedent.toml", "decisions = \"doc/adr\"\n");
        folder.write("doc/adr/0001.md", "# Loans\n");
        let out = run(folder.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert_eq!(
            out.err,
            "precedent: The decisions path doc/adr is a folder, not a file. precedent reads one file. Write the decisions that still hold in one, such as DECISIONS.md, and point decisions at it, then run this again.\n"
        );

        let zero = Temp::new("entries-zero");
        zero.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
        zero.write("DECISIONS.md", b"## 1. Loans: **21 days**\n\0\n");
        let out = run(zero.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert_eq!(
            out.err,
            "precedent: DECISIONS.md has a zero byte, so it isn't text. Save it as plain text, then run this again.\n"
        );

        let latin1 = Temp::new("entries-utf8");
        latin1.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
        latin1.write("DECISIONS.md", b"# caf\xe9\n");
        let out = run(latin1.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert_eq!(
            out.err,
            "precedent: DECISIONS.md isn't valid UTF-8, so it can't be read. Save it as UTF-8 text, then run this again.\n"
        );

        let merge = Temp::new("entries-merge");
        merge.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
        merge.write(
            "DECISIONS.md",
            "## 1. Loans: **21 days**\n<<<<<<< HEAD\nA\n=======\nB\n>>>>>>> work\n",
        );
        let out = run(merge.path(), args);
        assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
        assert_eq!(
            out.err,
            "precedent: DECISIONS.md has an unfinished merge. Choose what to keep and delete the <<<<<<<, ======= and >>>>>>> lines, then run this again.\n"
        );
    }
}

// `entries` reads only `precedent.toml` and the decisions file (§22).
#[test]
fn entries_ignores_missing_unreadable_and_broken_other_paths() {
    let t = Temp::new("entries-two-files");
    t.write(
        "precedent.toml",
        concat!(
            "rules = \"PRODUCT.md\"\n",
            "decisions = \"DECISIONS.md\"\n",
            "rfcs = \"rfcs\"\n",
            "code = [\"src\", \"missing-src\"]\n",
            "tests = [\"missing-tests\", \"*_test.rs\"]\n",
            "ignore = [\"missing-ignore\"]\n",
        ),
    );
    t.write(
        "DECISIONS.md",
        "## 1. Loans: **21 days**\n\nDecided 2026-03-01.\n",
    );
    // Unfinished merge in rules, invalid UTF-8 in an RFC, and an unreadable code folder.
    t.write("PRODUCT.md", "<<<<<<< HEAD\nA\n=======\nB\n>>>>>>> work\n");
    t.write("rfcs/0001-broken.md", b"# Broken\n\xff\n");
    t.write("src/a.rs", "fn main() {}\n");
    let locked = t.path().join("src");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let plain = run(t.path(), &["entries"]);
    let as_json = run(t.path(), &["entries", "--json"]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(plain.code, 0, "{}", plain.err);
    assert_eq!(
        plain.out,
        "\u{a7}1: Loans: 21 days\n\n1 decision in DECISIONS.md.\n"
    );
    assert!(!plain.out.contains("incomplete"));
    assert_eq!(as_json.code, 0, "{}", as_json.err);
    let value: Value = serde_json::from_str(&as_json.out).unwrap();
    assert_eq!(value["decisions"].as_array().unwrap().len(), 1);
}

// Control characters and CI workflow commands are defused in text and untouched in JSON (§27).
#[test]
fn control_characters_and_ci_commands_are_defused_in_text_and_untouched_in_json() {
    let t = Temp::new("entries-visible");
    t.write("precedent.toml", "decisions = \"::sub/##[log].md\"\n");
    t.write(
        "::sub/##[log].md",
        concat!(
            "## 1. ##[group]bad\x07\x7ftitle: **::warning::bad\x07choice**\n\n",
            "Decided 2026-03-01.\n\n",
            "## 2. Second: **##[endgroup]done**\n\n",
            "Decided 2026-03-02.\n",
        ),
    );

    assert_eq!(
        text(&t),
        concat!(
            "\u{a7}1: #\\#[group]bad\\u{7}\\u{7f}title: :\\:warning::bad\\u{7}choice\n",
            "\u{a7}2: Second: #\\#[endgroup]done\n",
            "\n",
            "2 decisions in :\\:sub/#\\#[log].md.\n",
        )
    );

    let got = parsed(&t);
    assert_eq!(got["file"], json!("::sub/##[log].md"));
    assert_eq!(
        got["decisions"][0]["title"],
        json!("##[group]bad\x07\x7ftitle")
    );
    assert_eq!(
        got["decisions"][0]["choice"],
        json!("::warning::bad\x07choice")
    );
    assert_eq!(got["decisions"][1]["title"], json!("Second"));
    assert_eq!(got["decisions"][1]["choice"], json!("##[endgroup]done"));
}

/// Every key in the JSON, with its parents, such as `decisions[].number`.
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

#[test]
fn the_json_page_matches_what_entries_prints_and_lists_every_field() {
    let page = fs::read_to_string(examples_dir().join("../docs/json.md")).unwrap();
    let example = page
        .split("```json\n")
        .nth(2)
        .and_then(|rest| rest.split("```").next())
        .expect("docs/json.md has a second json block");
    let out = run(&examples_dir().join("clean/repo"), &["entries", "--json"]);
    assert_eq!(out.code, 0, "{}", out.err);
    assert_eq!(out.out, example);

    let mut fields = Vec::new();
    keys(&serde_json::from_str(&out.out).unwrap(), "", &mut fields);
    for field in fields {
        assert!(
            page.contains(&format!("| `{field}` |")),
            "docs/json.md has no row for {field}"
        );
    }
    assert!(
        page.contains("https://github.com/<owner>/<repo>/blob/<commit>/<file>#L<line>-L<end_line>")
    );
    assert!(page.contains("?plain=1"));
}
