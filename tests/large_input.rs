//! Input far larger than anyone writes: reading it takes time in step with its size, and no
//! column is too wide to print.

mod common;

use common::{Temp, run};
use precedent::citations::{self, Cited, Found};
use precedent::records;
use precedent::repo::Repo;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One timing at a time, so the tests in this file don't slow each other down.
static TIMING: Mutex<()> = Mutex::new(());

/// Twice the input takes about twice the time. Four times would mean it grows with the square.
fn in_step(input: impl Fn(usize) -> String, size: usize, read: impl Fn(&str)) {
    let _one = TIMING.lock().unwrap_or_else(|held| held.into_inner());
    let time = |text: String| -> Duration {
        (0..3)
            .map(|_| {
                let start = Instant::now();
                read(&text);
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let one = time(input(size));
    let two = time(input(size * 2));
    let ratio = two.as_secs_f64() / one.as_secs_f64();
    assert!(
        ratio < 3.0,
        "{one:?} then {two:?} for twice the input: {ratio:.1} times"
    );
}

fn find(text: &str) {
    std::hint::black_box(citations::find(text));
}

#[test]
fn a_line_of_links_that_never_close_is_read_in_step_with_its_length() {
    in_step(|n| "RFC 1](".repeat(n), 2000, find);
}

#[test]
fn a_line_of_lists_before_a_wide_space_is_read_in_step_with_its_length() {
    let list = "\u{a7}1, 2 x ".to_string();
    in_step(|n| list.repeat(n) + &" ".repeat(n * 100), 500, find);
}

#[test]
fn a_file_of_fences_is_read_in_step_with_its_length() {
    in_step(
        |n| "```\n```\n".repeat(n),
        4000,
        |text| {
            std::hint::black_box(records::unfinished_merge(text));
        },
    );
}

#[test]
fn lines_of_ranges_are_read_in_step_with_their_number() {
    let line = "\u{a7}1-999\n".to_string();
    in_step(|n| line.repeat(n), 50, find);
}

fn shape(found: &[Found]) -> Vec<&Cited> {
    found.iter().map(|f| &f.cited).collect()
}

#[test]
fn a_link_after_an_rfc_number_is_passed_over_whatever_its_target() {
    let long = "a/".repeat(300);
    for target in [
        "rfcs/0012-a.md \"The reminders RFC\"".to_string(),
        "<rfcs/0012 a.md>".to_string(),
        format!("{long}0012-a.md"),
    ] {
        let line = format!("[RFC {}]({target}) \u{a7}4", "0012");
        assert_eq!(
            shape(&citations::find(&line)),
            [&Cited::Rfc("0012".to_string())],
            "{line}"
        );
    }
    // A target that never closes is read as ordinary text.
    let line = format!("[RFC {}](rfcs \u{a7}4", "0012");
    assert_eq!(citations::find(&line).len(), 2, "{line}");
}

// A range can name a thousand decisions, so what they share is held once.
#[test]
fn the_numbers_of_a_range_share_what_they_have_in_common() {
    let t = Temp::new("large-range");
    t.write("precedent.toml", "decisions = \"D.md\"\ncode = [\"src\"]\n");
    t.write("D.md", "# Decisions\n");
    t.write("src/a.py", "# \u{a7}1-999\n");
    let repo = Repo::load(t.path()).unwrap();
    assert_eq!(repo.citations.len(), 999);
    let [a, b] = [&repo.citations[1], &repo.citations[2]];
    assert_eq!(a.file.as_ptr(), b.file.as_ptr());
    assert_eq!(
        a.range.as_deref().unwrap().as_ptr(),
        b.range.as_deref().unwrap().as_ptr()
    );
}

fn does_not_panic(t: &Temp, command: &str) {
    let ran = run(t.path(), &[command]);
    assert!(
        (0..=2).contains(&ran.code),
        "{command} ended with {}: {}",
        ran.code,
        ran.err
    );
}

#[test]
fn a_column_wider_than_any_screen_is_printed() {
    let wide = "w".repeat(70_000);
    let t = Temp::new("large-title");
    t.write("precedent.toml", "decisions = \"D.md\"\nrfcs = \"rfcs\"\n");
    t.write("D.md", "# Decisions\n");
    t.write(
        "rfcs/0001-a.md",
        format!("# RFC 0001: {wide}\n\n- Status: Draft\n"),
    );
    does_not_panic(&t, "status");

    // Stars that stand for nothing, so the pattern is as long as this and still matches a file.
    let t = Temp::new("large-pattern");
    let stars = "*".repeat(70_000);
    t.write(
        "precedent.toml",
        format!("decisions = \"D.md\"\ncode = [\"src\"]\ntests = [\"{stars}.py\"]\n"),
    );
    t.write("D.md", "# Decisions\n");
    t.write("src/a.py", "x = 1\n");
    does_not_panic(&t, "check");

    let t = Temp::new("large-number");
    let number = "7".repeat(70_000);
    t.write("precedent.toml", "decisions = \"D.md\"\n");
    t.write(
        "D.md",
        format!("# Decisions\n\n## {number}. A: **b**\n\nDecided 2025-01-15.\n"),
    );
    does_not_panic(&t, "coverage");
}
