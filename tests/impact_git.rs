//! `impact` against the commit where the branch left main. Each test makes its own git repo in a
//! temporary folder, cut off from this machine's git settings.
//! Fixture citations are built as the tests run, so the only literal ones here name the decision a test pins.

mod common;

use common::{Run, Temp};
use std::path::Path;
use std::process::Command;

fn decision(n: u32) -> String {
    format!("§{n}")
}

/// A command that sees none of this machine's git settings, nor the repo a git hook may point at.
fn clean(program: &str, cwd: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_AUTHOR_NAME",
        "GIT_AUTHOR_EMAIL",
        "GIT_COMMITTER_NAME",
        "GIT_COMMITTER_EMAIL",
    ] {
        command.env_remove(name);
    }
    command
}

/// Runs git and returns what it printed, trimmed.
fn git(cwd: &Path, args: &[&str]) -> String {
    let out = clean("git", cwd, args).output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn precedent(cwd: &Path, args: &[&str]) -> Run {
    let out = clean(env!("CARGO_BIN_EXE_precedent"), cwd, args)
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn init(cwd: &Path, branch: &str) {
    git(cwd, &["init", "-q", "-b", branch]);
    git(cwd, &["config", "user.name", "Maker"]);
    git(cwd, &["config", "user.email", "maker@localhost"]);
    git(cwd, &["config", "maintenance.auto", "false"]);
    git(cwd, &["config", "gc.auto", "0"]);
}

fn commit(cwd: &Path, message: &str) {
    git(cwd, &["add", "-A"]);
    git(cwd, &["commit", "-q", "--allow-empty", "-m", message]);
}

fn short(cwd: &Path, rev: &str) -> String {
    git(cwd, &["rev-parse", rev])[..7].to_string()
}

// Git would otherwise tidy a repo after a test's own commit, while a test compares `.git`.
#[test]
fn a_new_repo_never_tidies_itself_behind_a_test() {
    let t = repo();
    assert_eq!(git(t.path(), &["config", "maintenance.auto"]), "false");
    assert_eq!(git(t.path(), &["config", "gc.auto"]), "0");
}

const CONFIG: &str =
    "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\ncode = [\"src\"]\ntests = [\"tests\"]\n";

fn entry(number: u32, title: &str, body: &str) -> String {
    format!("## {number}. {title}: **yes**\n\nDecided 2025-01-15.\n{body}\n\n")
}

fn log(entries: &[String]) -> String {
    format!("# Decisions\n\n{}", entries.concat())
}

/// A library's files: decision 1 cited from the rules, code and a test.
fn files(t: &Temp, under: &str) {
    let one = decision(1);
    t.write(&format!("{under}precedent.toml"), CONFIG);
    t.write(
        &format!("{under}PRODUCT.md"),
        format!("# Rules\n\n- Two weeks ({one}).\n"),
    );
    t.write(
        &format!("{under}DECISIONS.md"),
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "None."),
        ]),
    );
    t.write(&format!("{under}src/a.py"), format!("# {one}\n"));
    t.write(&format!("{under}tests/test_a.py"), format!("# {one}\n"));
}

/// Those files committed on `main`, with a branch called `work` checked out.
fn repo() -> Temp {
    let t = Temp::new("impact-git");
    init(t.path(), "main");
    files(&t, "");
    commit(t.path(), "start");
    git(t.path(), &["switch", "-q", "-c", "work"]);
    t
}

/// A commit that main doesn't have and that changes nothing, so there is something to compare.
fn ahead(cwd: &Path) {
    git(cwd, &["commit", "-q", "--allow-empty", "-m", "on work"]);
}

fn text(cwd: &Path) -> String {
    let out = precedent(cwd, &["impact"]);
    assert_eq!(out.code, 0, "{}{}", out.out, out.err);
    out.out
}

fn stops(cwd: &Path, mentions: &[&str]) -> String {
    let out = precedent(cwd, &["impact"]);
    assert_eq!((out.code, out.out.as_str()), (2, ""), "{}", out.err);
    for mention in mentions {
        assert!(out.err.contains(mention), "{mention:?} in {}", out.err);
    }
    out.err
}

fn longer_loans(t: &Temp) {
    t.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Three weeks."),
            entry(2, "Late fees", "None."),
        ]),
    );
}

// A changed decision whose code didn't change: `impact` lists the code and `check` reports
// nothing (§11). Nothing is committed on the branch.
#[test]
fn impact_lists_the_places_citing_a_changed_decision() {
    let t = repo();
    longer_loans(&t);
    let want = format!(
        "Compared with {base}, where this branch left main.
Changed: {one}

{one} changed: Loan length
  code
    src/a.py:1
  tests
    tests/test_a.py:1
  records
    PRODUCT.md:3

Changed: {one}
1 decision changed, cited in 3 places. Check that each place still holds.

What this branch changed cites no other decision.
",
        base = short(t.path(), "main"),
        one = decision(1)
    );
    assert_eq!(text(t.path()), want);
    assert_eq!(precedent(t.path(), &["check", "--strict"]).code, 0);
    // Committing it changes nothing about the list.
    commit(t.path(), "longer loans");
    assert_eq!(text(t.path()), want);
}

// `init`'s advice may have `ignore` name a folder the records are in. They are read by their
// own paths, so `impact` still sees them (§23).
#[test]
fn records_in_an_ignored_folder_are_still_read() {
    let t = Temp::new("impact-ignored-records");
    let one = decision(1);
    let entries = |body: &str| {
        log(&[
            entry(1, "Loan length", body),
            entry(2, "Late fees", "None."),
        ])
    };
    init(t.path(), "main");
    t.write(
        "precedent.toml",
        "rules = \"docs/PRODUCT.md\"\ndecisions = \"docs/DECISIONS.md\"\ncode = [\".\"]\nignore = [\"docs\"]\n",
    );
    t.write(
        "docs/PRODUCT.md",
        format!("# Rules\n\n- Two weeks ({one}).\n"),
    );
    t.write("docs/DECISIONS.md", entries("Two weeks."));
    commit(t.path(), "start");
    git(t.path(), &["switch", "-q", "-c", "work"]);
    t.write("docs/DECISIONS.md", entries("Three weeks."));
    t.write(
        "docs/PRODUCT.md",
        format!(
            "# Rules\n\n- Two weeks ({one}).\n- No fee ({}).\n",
            decision(2)
        ),
    );
    let out = text(t.path());
    assert!(
        out.contains(&format!(
            "{one} changed: Loan length\n  records\n    docs/PRODUCT.md:3\n"
        )),
        "{out}"
    );
    assert!(out.contains("docs/PRODUCT.md:4"), "{out}");
}

// Someone who cuts the list to its first or last lines still sees every decision in it (§11).
#[test]
fn a_long_list_names_every_decision_in_its_first_and_last_lines() {
    let t = repo();
    let two = decision(2);
    // A code file is one line in the list, so it takes many files to make the list long.
    for i in 0..30 {
        t.write(&format!("src/b{i}.py"), format!("# {two}\n"));
    }
    longer_loans(&t);
    let want = format!("Changed: {}\nTo reread: {two}\n", decision(1));
    let out = text(t.path());
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines.len() > 40, "{out}");
    assert_eq!(lines[1..3].join("\n") + "\n", want, "{out}");
    let end = lines[lines.len() - 3..].join("\n");
    assert_eq!(
        end,
        format!("{want}1 decision to reread. Check that each change still does what it says."),
        "{out}"
    );
}

// White space is all that differs after wrapping an entry another way (§11).
#[test]
fn an_entry_only_wrapped_differently_is_not_listed() {
    let t = repo();
    let wrapped = log(&[
        entry(1, "Loan length", "Two\n   weeks."),
        entry(2, "Late fees", "None."),
    ]);
    // With no newline at the end either.
    t.write("DECISIONS.md", wrapped.trim_end());
    assert_eq!(
        text(t.path()),
        format!(
            "Compared with {}, where this branch left main.\n\nNo decision changed.\n\nNothing this branch changed cites a decision.\n",
            short(t.path(), "main")
        )
    );
}

// The last entry isn't changed by another one being added after it.
#[test]
fn an_added_entry_is_listed_and_the_one_before_it_is_not() {
    let t = repo();
    t.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "None."),
            entry(10, "Deposits", "None."),
        ]),
    );
    assert_eq!(
        text(t.path()),
        format!(
            "Compared with {}, where this branch left main.
Added: {ten}

{ten} added: Deposits
  Nothing cites it yet.

Added: {ten}
1 decision added, cited nowhere yet.

What this branch changed cites no other decision.
",
            short(t.path(), "main"),
            ten = decision(10)
        )
    );
}

// A decision that is gone takes its title from the base, and comes last (§11).
#[test]
fn a_decision_that_is_gone_is_listed_with_its_places() {
    let t = repo();
    t.write(
        "DECISIONS.md",
        log(&[
            entry(2, "Late fees", "A krone a day."),
            entry(3, "Holds", "One."),
        ]),
    );
    let out = text(t.path());
    let want = format!(
        "
{two} changed: Late fees
  Nothing cites it yet.

{three} added: Holds
  Nothing cites it yet.

{one} is gone: Loan length
  code
    src/a.py:1
  tests
    tests/test_a.py:1
  records
    PRODUCT.md:3
  Point these at another decision.

Changed: {two}, {three}, {one}
3 decisions changed, cited in 3 places. Check that each place still holds.

What this branch changed cites no other decision.
check finds 3 errors, so this list may be incomplete. Run precedent check.
",
        one = decision(1),
        two = decision(2),
        three = decision(3)
    );
    assert!(out.ends_with(&want), "{out}");
}

// A number used twice is compared as one and listed once (§22).
#[test]
fn a_change_to_the_first_of_two_entries_with_one_number_is_seen() {
    let t = repo();
    let twice = |first: &str| {
        log(&[
            entry(1, "Loan length", first),
            entry(1, "Again", "A copy."),
            entry(2, "Late fees", "None."),
        ])
    };
    git(t.path(), &["switch", "-q", "main"]);
    t.write("DECISIONS.md", twice("Two weeks."));
    commit(t.path(), "twice");
    git(t.path(), &["switch", "-q", "-C", "work"]);
    t.write("DECISIONS.md", twice("Three weeks."));
    let out = text(t.path());
    assert_eq!(out.matches("changed: Loan length").count(), 1, "{out}");
    assert!(out.contains("1 decision changed"), "{out}");
}

#[test]
fn one_place_is_counted_as_one() {
    let t = repo();
    std::fs::remove_file(t.path().join("src/a.py")).unwrap();
    std::fs::remove_file(t.path().join("tests/test_a.py")).unwrap();
    longer_loans(&t);
    assert!(
        text(t.path())
            .ends_with("1 decision changed, cited in 1 place. Check that it still holds.\n\nWhat this branch changed cites no other decision.\n"),
        "{}",
        text(t.path())
    );
}

// The last line counts places to check, so a line citing two changed decisions is one.
#[test]
fn a_line_citing_two_changed_decisions_is_one_place() {
    let t = repo();
    t.write(
        "src/a.py",
        format!("# {} and {}\n", decision(1), decision(2)),
    );
    std::fs::remove_file(t.path().join("tests/test_a.py")).unwrap();
    std::fs::remove_file(t.path().join("PRODUCT.md")).unwrap();
    t.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    t.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Three weeks."),
            entry(2, "Late fees", "A krone a day."),
        ]),
    );
    let out = text(t.path());
    assert!(
        out.ends_with(
            "\n2 decisions changed, cited in 1 place. Check that it still holds.\n\nWhat this branch changed cites no other decision.\n"
        ),
        "{out}"
    );
}

// Where the branch left main, not main as it is now (§11).
#[test]
fn main_moving_on_does_not_change_what_is_compared() {
    let t = repo();
    let left = short(t.path(), "HEAD");
    git(t.path(), &["switch", "-q", "main"]);
    longer_loans(&t);
    commit(t.path(), "main moves on");
    git(t.path(), &["switch", "-q", "work"]);
    ahead(t.path());
    assert_eq!(
        text(t.path()),
        format!(
            "Compared with {left}, where this branch left main.\n\nNo decision changed.\n\nNothing this branch changed cites a decision.\n"
        )
    );
}

// Main is the first of these five that exists, and a tag called main is none of them (§11).
#[test]
fn main_is_looked_for_in_a_set_order() {
    let t = Temp::new("impact-order");
    init(t.path(), "work");
    files(&t, "");
    commit(t.path(), "start");
    let mut commits = Vec::new();
    for n in 0..5 {
        commit(t.path(), &format!("step {n}"));
        commits.push(short(t.path(), "HEAD"));
    }
    commit(t.path(), "tip");
    git(t.path(), &["tag", "main", "HEAD"]);
    stops(t.path(), &["can't find a main branch"]);
    let refs = [
        ("refs/heads/master", "master"),
        ("refs/heads/main", "main"),
        ("refs/remotes/origin/master", "origin/master"),
        ("refs/remotes/origin/main", "origin/main"),
    ];
    let compared = |at: &str, name: &str| {
        assert!(
            text(t.path()).starts_with(&format!(
                "Compared with {at}, where this branch left {name}.\n"
            )),
            "{name}: {}",
            text(t.path())
        );
    };
    for ((full, name), at) in refs.iter().zip(&commits) {
        git(t.path(), &["update-ref", full, at]);
        compared(at, name);
    }
    // origin/HEAD comes first, and shows as the branch it names. One that names nothing is passed over.
    let head = "refs/remotes/origin/HEAD";
    git(
        t.path(),
        &["symbolic-ref", head, "refs/remotes/origin/gone"],
    );
    compared(&commits[3], "origin/main");
    git(
        t.path(),
        &["update-ref", "refs/remotes/origin/trunk", &commits[4]],
    );
    git(
        t.path(),
        &["symbolic-ref", head, "refs/remotes/origin/trunk"],
    );
    compared(&commits[4], "origin/trunk");
}

#[test]
fn a_repo_with_no_main_says_how_to_get_one() {
    let t = Temp::new("impact-nomain");
    init(t.path(), "trunk");
    files(&t, "");
    commit(t.path(), "start");
    let err = stops(t.path(), &["git branch main <commit>"]);
    // Neither of these can work without a remote.
    assert!(
        !err.contains("set-head") && !err.contains("git fetch"),
        "{err}"
    );
    // A remote by another name is no more use.
    git(t.path(), &["remote", "add", "upstream", "../elsewhere"]);
    stops(t.path(), &["no remote called origin"]);
    git(t.path(), &["remote", "add", "origin", "../elsewhere"]);
    stops(
        t.path(),
        &[
            "git fetch origin main:refs/remotes/origin/main",
            "fetch-depth: 0",
            "git remote set-head origin <branch>",
        ],
    );
}

#[test]
fn a_branch_that_shares_no_commit_with_main_stops() {
    let t = repo();
    git(t.path(), &["switch", "-q", "--orphan", "alone"]);
    files(&t, "");
    commit(t.path(), "alone");
    stops(t.path(), &["share no commit"]);
}

#[test]
fn a_shallow_clone_says_to_fetch_the_history() {
    let source = repo();
    commit(source.path(), "on work");
    git(source.path(), &["switch", "-q", "main"]);
    commit(source.path(), "on main");
    let t = Temp::new("impact-shallow");
    let url = format!("file://{}", source.path().display());
    git(
        t.path(),
        &[
            "clone",
            "-q",
            "--depth=1",
            "--no-single-branch",
            "-b",
            "work",
            &url,
            ".",
        ],
    );
    stops(
        t.path(),
        &["shallow", "git fetch --unshallow", "fetch-depth: 0"],
    );
}

#[test]
fn what_stops_git_is_said_with_what_to_do() {
    let t = Temp::new("impact-nogit");
    files(&t, "");
    stops(
        t.path(),
        &["isn't in a git repository", "precedent impact 7"],
    );
    init(t.path(), "main");
    stops(t.path(), &["no commits yet"]);
    // With nothing to find git in.
    let out = clean(env!("CARGO_BIN_EXE_precedent"), t.path(), &["impact"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("Install git"), "{err}");
}

/// Commits `change` on main, then branches again from there.
fn base_with(t: &Temp, change: impl FnOnce()) {
    git(t.path(), &["switch", "-q", "main"]);
    change();
    commit(t.path(), "base");
    git(t.path(), &["switch", "-q", "-C", "work"]);
}

// A base that has no decisions counts every one as added, and says why (§11).
#[test]
fn a_base_with_no_decisions_lists_every_entry_as_added() {
    let cases: [(&str, &str, Option<&[u8]>); 4] = [
        ("has no precedent.toml", "precedent.toml", None),
        (
            "has a precedent.toml that can't be used",
            "precedent.toml",
            Some(b"decisions = \"DECISIONS.md\"\ndecison = 1\n"),
        ),
        (
            "has a precedent.toml that can't be used",
            "precedent.toml",
            Some(b"# caf\xe9\n"),
        ),
        ("has no decisions file", "DECISIONS.md", None),
    ];
    for (why, path, content) in cases {
        let t = repo();
        base_with(&t, || match content {
            Some(bytes) => t.write(path, bytes),
            None => std::fs::remove_file(t.path().join(path)).unwrap(),
        });
        files(&t, "");
        let out = text(t.path());
        assert!(
            out.contains(&format!(
                "That commit {why}, so every decision is listed as added.\n"
            )),
            "{why}: {out}"
        );
        assert!(
            out.contains("added: Loan length") && out.contains("added: Late fees"),
            "{why}: {out}"
        );
        assert!(
            out.contains("2 decisions added, cited in 3 places."),
            "{out}"
        );
    }
}

// The base's own `precedent.toml` says where its decisions were (§11).
#[test]
fn a_decisions_file_that_moved_is_read_where_it_was() {
    let t = repo();
    let text_before = std::fs::read_to_string(t.path().join("DECISIONS.md")).unwrap();
    std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    t.write("docs/log.md", text_before);
    t.write(
        "precedent.toml",
        CONFIG.replace("DECISIONS.md", "docs/log.md"),
    );
    assert!(text(t.path()).contains("No decision changed."));
}

// The base's copy is read from however far down it sits.
#[test]
fn a_changed_entry_in_a_decisions_file_two_folders_down_is_seen() {
    let t = repo();
    let at = "docs/decisions/log.md";
    base_with(&t, || {
        t.write(at, log(&[entry(1, "Loan length", "Two weeks.")]));
        t.write("precedent.toml", CONFIG.replace("DECISIONS.md", at));
        std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
    });
    t.write(at, log(&[entry(1, "Loan length", "Three weeks.")]));
    let out = text(t.path());
    assert!(out.contains("changed: Loan length"), "{out}");
    assert!(!out.contains("That commit"), "{out}");
}

#[test]
fn a_byte_order_mark_on_the_base_is_not_a_change() {
    let t = repo();
    let plain = log(&[entry(1, "Loan length", "Two weeks.")]);
    let marked = format!("\u{feff}{}", plain.trim_start_matches("# Decisions\n\n"));
    base_with(&t, || t.write("DECISIONS.md", marked));
    t.write("DECISIONS.md", plain.trim_start_matches("# Decisions\n\n"));
    assert!(
        text(t.path()).contains("No decision changed."),
        "{}",
        text(t.path())
    );
}

// Being unable to read the base is not the same as it having none (§22).
#[test]
fn a_base_file_that_cannot_be_read_stops_impact() {
    let entries = log(&[entry(1, "Loan length", "Two weeks.")]);
    // The decisions file is a link.
    let t = repo();
    base_with(&t, || {
        std::fs::remove_file(t.path().join("DECISIONS.md")).unwrap();
        t.write("docs/log.md", &entries);
        std::os::unix::fs::symlink("docs/log.md", t.path().join("DECISIONS.md")).unwrap();
    });
    stops(
        t.path(),
        &[
            "DECISIONS.md is a link",
            "on main, merge main into this branch, then run this again.",
        ],
    );

    // A folder above it is a link.
    let t = repo();
    base_with(&t, || {
        t.write("real/log.md", &entries);
        std::os::unix::fs::symlink("real", t.path().join("docs")).unwrap();
        t.write(
            "precedent.toml",
            CONFIG.replace("DECISIONS.md", "docs/log.md"),
        );
    });
    stops(
        t.path(),
        &["docs is a link", "Put a real folder at that path on main"],
    );

    // precedent.toml is a link.
    let t = repo();
    base_with(&t, || {
        std::fs::rename(t.path().join("precedent.toml"), t.path().join("real.toml")).unwrap();
        std::os::unix::fs::symlink("real.toml", t.path().join("precedent.toml")).unwrap();
    });
    stops(t.path(), &["precedent.toml is a link"]);

    // It isn't text.
    let t = repo();
    base_with(&t, || t.write("DECISIONS.md", b"# caf\xe9\n"));
    t.write("DECISIONS.md", &entries);
    stops(
        t.path(),
        &[
            "DECISIONS.md",
            "UTF-8",
            "Fix the file on main, merge main into this branch, then run this again.",
        ],
    );

    // A zero byte isn't text either.
    let t = repo();
    base_with(&t, || t.write("DECISIONS.md", b"a\0b"));
    t.write("DECISIONS.md", &entries);
    stops(t.path(), &["DECISIONS.md", "zero byte"]);

    // Git can't list the folder it was in, which is not the same as the file not being there.
    let t = repo();
    longer_loans(&t);
    lose(t.path(), "main^{tree}");
    stops(t.path(), &["can't read precedent.toml", "git says"]);

    // Git can't hand it over.
    let t = repo();
    let blob = git(t.path(), &["rev-parse", "main:DECISIONS.md"]);
    longer_loans(&t);
    std::fs::remove_file(
        t.path()
            .join(".git/objects")
            .join(&blob[..2])
            .join(&blob[2..]),
    )
    .unwrap();
    stops(t.path(), &["can't read DECISIONS.md", "git says"]);
}

/// Whether the clone holds an object, asked without letting git fetch it.
fn has(cwd: &Path, object: &str) -> bool {
    clean("git", cwd, &["cat-file", "-e", object])
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .unwrap()
        .status
        .success()
}

/// A clone that left files out, on a branch that changed decision 1, and the base's decisions file.
fn partial(filter: &str) -> (Temp, Temp, String) {
    let source = repo();
    git(source.path(), &["config", "uploadpack.allowFilter", "true"]);
    longer_loans(&source);
    commit(source.path(), "longer loans");
    // The clone takes its `origin/HEAD` from the branch checked out here.
    git(source.path(), &["switch", "-q", "main"]);
    let t = Temp::new("impact-partial");
    let url = format!("file://{}", source.path().display());
    let filter = format!("--filter={filter}");
    git(t.path(), &["clone", "-q", &filter, "-b", "work", &url, "."]);
    let blob = git(source.path(), &["rev-parse", "main:DECISIONS.md"]);
    assert!(
        !has(t.path(), &blob),
        "the clone should start without the base's file"
    );
    (source, t, blob)
}

// A clone without every file must not go and fetch one (§7).
#[test]
fn impact_never_fetches_a_missing_file() {
    let (_source, t, blob) = partial("blob:none");
    stops(t.path(), &["can't read DECISIONS.md"]);
    assert!(!has(t.path(), &blob), "impact fetched it");
}

// Paths are taken from the folder `precedent.toml` is in, not from the top of the git repo.
#[test]
fn impact_in_a_folder_of_a_bigger_repo_reads_that_folders_files() {
    let t = Temp::new("impact-sub");
    init(t.path(), "main");
    t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    t.write("DECISIONS.md", log(&[entry(1, "Another product", "Yes.")]));
    files(&t, "library/");
    commit(t.path(), "start");
    git(t.path(), &["switch", "-q", "-c", "work"]);
    let library = t.path().join("library");
    assert!(
        text(&library).contains("Nothing to compare: none of the files"),
        "{}",
        text(&library)
    );
    // A folder that wasn't there at the base has no decisions there.
    files(&t, "new/");
    assert!(text(&t.path().join("new")).contains("That commit has no precedent.toml"));
}

// An empty list would read as nothing to do (§22).
#[test]
fn impact_says_when_there_is_no_numbered_entry() {
    let t = repo();
    t.write("DECISIONS.md", "# Decisions\n");
    let out = text(t.path());
    assert!(out.contains("is gone: Loan length"), "{out}");
    assert!(
        out.contains(
            "\nDECISIONS.md has no numbered entries yet. Add one as ## 1. Title: **choice**.\n"
        ),
        "{out}"
    );
    // Nothing at the base and nothing now. What still cites a decision is left to `check`.
    base_with(&t, || {});
    assert_eq!(
        text(t.path()),
        format!(
            "Compared with {}, where this branch left main.\n\nDECISIONS.md has no numbered entries yet. Add one as ## 1. Title: **choice**.\ncheck finds 1 error, so this list may be incomplete. Run precedent check.\n",
            short(t.path(), "main")
        )
    );
}

#[test]
fn a_decisions_file_that_cannot_be_read_stops_impact_before_git() {
    let t = Temp::new("impact-nofile");
    t.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    stops(t.path(), &["there is no such file"]);
}

// Git sets variables for a hook that point it at the repo, and in a worktree they would make it
// read from the top instead of this folder. Run from a real hook, so they are the real ones.
#[test]
fn impact_in_a_hook_reads_the_folder_it_runs_in() {
    use std::os::unix::fs::PermissionsExt;
    let t = Temp::new("impact-hook");
    let main = t.path().join("repo");
    std::fs::create_dir(&main).unwrap();
    init(&main, "main");
    // One product at the top and one in lib/.
    files(&t, "repo/");
    files(&t, "repo/lib/");
    t.write(
        "repo/lib/DECISIONS.md",
        log(&[entry(1, "Another product", "Yes.")]),
    );
    commit(&main, "start");
    let seen = t.path().join("seen.txt");
    let vars = t.path().join("vars.txt");
    let hook = main.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        format!(
            "#!/bin/sh\nenv | grep '^GIT_' >> '{}'\ncd lib && '{}' impact > '{}' 2>&1\n",
            vars.display(),
            env!("CARGO_BIN_EXE_precedent"),
            seen.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let linked = t.path().join("linked");
    let path = linked.to_str().unwrap();
    git(&main, &["worktree", "add", "-q", "-b", "work", path]);

    // Only the top product's decision changes, so lib/ has nothing to list.
    let changed = log(&[
        entry(1, "Loan length", "Three weeks."),
        entry(2, "Late fees", "None."),
    ]);
    let unchanged = format!(
        "Compared with {}, where this branch left main.\n\nNothing to compare: none of the files precedent reads has changed since that commit. To see what cites a decision, run precedent impact 1.\n",
        short(&main, "main")
    );
    std::fs::write(linked.join("DECISIONS.md"), changed).unwrap();
    // `-a` makes git hand the hook a temporary index as well.
    git(&linked, &["commit", "-q", "-a", "-m", "longer loans"]);
    assert!(
        std::fs::read_to_string(&vars).unwrap().contains("GIT_DIR="),
        "the hook should be given GIT_DIR"
    );
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), unchanged);
}

/// Runs the command a message names, word for word, from `git` to the next full stop or comma.
fn follow(cwd: &Path, message: &str, starting: &str, branch: &str) {
    let from = message
        .find(&format!("git {starting}"))
        .unwrap_or_else(|| panic!("no git {starting} in {message}"));
    let rest = &message[from..];
    let end = [". ", ", ", ".\n", " to download"]
        .iter()
        .filter_map(|stop| rest.find(stop))
        .min()
        .unwrap();
    let command = rest[..end].replace("<branch>", branch);
    // Through a shell, so the quoting in it is tried too.
    let out = clean("sh", cwd, &["-c", &command]).output().unwrap();
    assert!(
        out.status.success(),
        "{command}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A clone of a repo whose main branch is `main`, holding only the branch `work`.
fn single_branch(main: &str, depth: &[&str]) -> (Temp, Temp) {
    let source = Temp::new("impact-source");
    init(source.path(), main);
    files(&source, "");
    commit(source.path(), "start");
    git(source.path(), &["switch", "-q", "-c", "work"]);
    commit(source.path(), "on work");
    git(source.path(), &["switch", "-q", main]);
    commit(source.path(), "main moves on");
    let t = Temp::new("impact-single");
    let url = format!("file://{}", source.path().display());
    let mut args = vec!["clone", "-q", "--single-branch", "-b", "work"];
    args.extend(depth);
    args.extend([url.as_str(), "."]);
    git(t.path(), &args);
    (source, t)
}

// A clone of one branch doesn't track main, so the command has to say where to put it.
#[test]
fn the_printed_fetch_finds_main_in_a_clone_of_one_branch() {
    let (_source, t) = single_branch("main", &[]);
    let err = stops(t.path(), &["can't find a main branch"]);
    follow(t.path(), &err, "fetch origin main", "");
    assert!(text(t.path()).contains("No decision changed."));

    // With one commit of history, there is one more command to follow.
    let (_source, t) = single_branch("main", &["--depth=1"]);
    let err = stops(t.path(), &["can't find a main branch"]);
    follow(t.path(), &err, "fetch origin main", "");
    let err = stops(t.path(), &["shallow"]);
    follow(t.path(), &err, "fetch --unshallow", "");
    assert!(text(t.path()).contains("No decision changed."));
}

#[test]
fn the_printed_commands_find_a_main_branch_with_another_name() {
    let (_source, t) = single_branch("trunk", &[]);
    let err = stops(t.path(), &["another name"]);
    let other = &err[err.find("another name").unwrap()..];
    follow(t.path(), other, "fetch origin <branch>", "trunk");
    follow(t.path(), other, "remote set-head", "trunk");
    assert!(
        text(t.path()).contains("where this branch left origin/trunk."),
        "{}",
        text(t.path())
    );
}

// With no answer for a file, stopping is the only way not to leave it out.
#[test]
fn impact_stops_when_git_cannot_hash_a_file() {
    use std::os::unix::fs::PermissionsExt;
    let t = repo();
    let path = std::env::var("PATH").unwrap();
    let real = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .unwrap();
    let shim = Temp::new("impact-nohash");
    shim.write(
        "git",
        format!(
            "#!/bin/sh\ncase \" $* \" in *\" hash-object \"*) exit 1 ;; esac\nexec '{}' \"$@\"\n",
            real.display()
        ),
    );
    std::fs::set_permissions(
        shim.path().join("git"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let out = clean(env!("CARGO_BIN_EXE_precedent"), t.path(), &["impact"])
        .env("PATH", format!("{}:{path}", shim.path().display()))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("can't tell which files changed"), "{err}");
}

// Git before 2.45 doesn't know GIT_NO_LAZY_FETCH, so this puts a git in front that forgets it (§7).
#[test]
fn an_older_git_never_fetches_a_missing_file_either() {
    use std::os::unix::fs::PermissionsExt;
    let (_source, t, blob) = partial("blob:none");
    let path = std::env::var("PATH").unwrap();
    let real = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .unwrap();
    let old = Temp::new("impact-oldgit");
    old.write(
        "git",
        format!(
            "#!/bin/sh\nunset GIT_NO_LAZY_FETCH\nexec '{}' \"$@\"\n",
            real.display()
        ),
    );
    std::fs::set_permissions(
        old.path().join("git"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let out = clean(env!("CARGO_BIN_EXE_precedent"), t.path(), &["impact"])
        .env("PATH", format!("{}:{path}", old.path().display()))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!has(t.path(), &blob), "impact fetched it");
}

/// Deletes one object, as a damaged repository would have lost it.
fn lose(cwd: &Path, rev: &str) {
    let object = git(cwd, &["rev-parse", rev]);
    let file = cwd
        .join(".git/objects")
        .join(&object[..2])
        .join(&object[2..]);
    std::fs::remove_file(file).unwrap();
}

// A main that can't be read is not a main that isn't there, so no older one stands in (§22).
#[test]
fn a_damaged_main_or_branch_stops_impact() {
    let t = repo();
    commit(t.path(), "newer");
    git(
        t.path(),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    git(t.path(), &["switch", "-q", "main"]);
    lose(t.path(), "refs/remotes/origin/main");
    stops(
        t.path(),
        &["can't read the commit", "origin/main", "git says", "Clone"],
    );

    // HEAD's own commit is gone, so the branch does have commits.
    let t = repo();
    commit(t.path(), "newer");
    lose(t.path(), "HEAD");
    let err = stops(t.path(), &["can't read the commit", "HEAD", "Clone"]);
    assert!(!err.contains("no commits yet"), "{err}");

    // A crash can leave a ref file empty, and a damaged one can hold anything.
    for content in ["", "garbage\n"] {
        let t = repo();
        commit(t.path(), "newer");
        git(
            t.path(),
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );
        std::fs::write(t.path().join(".git/refs/remotes/origin/main"), content).unwrap();
        stops(
            t.path(),
            &[
                "can't read the commit origin/main",
                "Clone",
                "ignoring broken ref",
            ],
        );

        std::fs::write(t.path().join(".git/refs/heads/work"), content).unwrap();
        std::fs::remove_file(t.path().join(".git/refs/remotes/origin/main")).unwrap();
        let err = stops(t.path(), &["can't read the commit HEAD", "Clone"]);
        assert!(!err.contains("no commits yet"), "{err}");
    }
}

// The file a clone left out is named, with the command that downloads it (§21).
#[test]
fn the_printed_command_downloads_what_a_partial_clone_left_out() {
    for (filter, first) in [("blob:none", "DECISIONS.md"), ("tree:0", "precedent.toml")] {
        let (_source, t, _) = partial(filter);
        let mut err = stops(t.path(), &[&format!("can't read {first} as it was at ")]);
        // Each run names the next file that is missing, and there are two that could be.
        for _ in 0..2 {
            follow(t.path(), &err, "show", "");
            let out = precedent(t.path(), &["impact"]);
            if out.code == 0 {
                err.clear();
                assert!(out.out.contains("changed: Loan length"), "{}", out.out);
                break;
            }
            err = out.err;
        }
        assert_eq!(err, "", "{filter}");
    }
}

// The command is typed into a shell, so a space in the path must not split it.
#[test]
fn the_printed_command_works_for_a_path_with_a_space() {
    let source = repo();
    git(source.path(), &["config", "uploadpack.allowFilter", "true"]);
    let at = "docs/the log.md";
    base_with(&source, || {
        source.write(at, log(&[entry(1, "Loan length", "Two weeks.")]));
        source.write("precedent.toml", CONFIG.replace("DECISIONS.md", at));
    });
    source.write(at, log(&[entry(1, "Loan length", "Three weeks.")]));
    commit(source.path(), "longer loans");
    git(source.path(), &["switch", "-q", "main"]);
    let t = Temp::new("impact-space");
    let url = format!("file://{}", source.path().display());
    git(
        t.path(),
        &["clone", "-q", "--filter=blob:none", "-b", "work", &url, "."],
    );
    let err = stops(t.path(), &["can't read docs/the log.md"]);
    follow(t.path(), &err, "show", "");
    assert!(text(t.path()).contains("changed: Loan length"));
}

// A folder where the file is now was not a missing file (§22).
#[test]
fn a_decisions_path_that_was_a_folder_stops_impact() {
    let t = repo();
    let config = CONFIG.replace("DECISIONS.md", "log");
    base_with(&t, || {
        t.write("log/old.md", "Old notes.\n");
        t.write("precedent.toml", &config);
    });
    std::fs::remove_dir_all(t.path().join("log")).unwrap();
    let entries = log(&[entry(1, "Loan length", "Two weeks.")]);
    t.write("log", &entries);
    let short = short(t.path(), "main");
    stops(
        t.path(),
        &[&format!(
            "can't read log as it was at {short}. It wasn't a file there. Put a file at that path on your main branch, merge it into this branch, then run this again."
        )],
    );
    // Following that.
    commit(t.path(), "a file now");
    git(t.path(), &["switch", "-q", "main"]);
    std::fs::remove_dir_all(t.path().join("log")).unwrap();
    t.write("log", &entries);
    commit(t.path(), "a file on main");
    git(t.path(), &["switch", "-q", "work"]);
    git(t.path(), &["merge", "-q", "--no-edit", "main"]);
    assert!(text(t.path()).contains("No decision changed."));
}

// The second list: decisions cited by what the branch changed (§11, RFC 0004).

/// What `impact` prints after "No decision changed.", on a branch that changed none.
fn second(cwd: &Path) -> String {
    let out = text(cwd);
    let (_, after) = out
        .split_once("\nNo decision changed.\n\n")
        .unwrap_or_else(|| panic!("a decision changed: {out}"));
    after.to_string()
}

const NONE: &str = "Nothing this branch changed cites a decision.\n";

/// The second list when it names one decision, with `under` below its title.
fn one_to_reread(number: u32, title: &str, under: &str) -> String {
    format!(
        "This branch changed places that cite this decision, and the decision stayed as it was:

{number}: {title}: yes
{under}
To reread: {number}
1 decision to reread. Check that each change still does what it says.
",
        number = decision(number)
    )
}

fn loans(under: &str) -> String {
    one_to_reread(1, "Loan length", under)
}

fn code(file: &str) -> String {
    format!("  code\n    {file}\n")
}

/// `repo()` with `change` made on main, then branched again.
fn repo_with(change: impl FnOnce(&Temp)) -> Temp {
    let t = repo();
    base_with(&t, || change(&t));
    t
}

/// A file that cites decision `n` in its first line.
fn citing(n: u32, rest: &str) -> String {
    format!("# {}\n{rest}\n", decision(n))
}

#[test]
fn code_changed_away_from_the_line_that_cites_lists_the_decision() {
    let t = repo();
    t.write("src/a.py", citing(1, "days = 30"));
    assert_eq!(second(t.path()), loans(&code("src/a.py")));
    // Committing it changes nothing.
    commit(t.path(), "thirty days");
    assert_eq!(second(t.path()), loans(&code("src/a.py")));
    assert_eq!(precedent(t.path(), &["impact"]).code, 0);
}

#[test]
fn a_changed_test_and_a_new_file_are_listed_by_group() {
    let t = repo();
    t.write("tests/test_a.py", citing(1, "assert True"));
    t.write("src/new.py", citing(2, "fee = 0"));
    let want = format!(
        "This branch changed places that cite these decisions, and the decisions stayed as they were:

{one}: Loan length: yes
  tests
    tests/test_a.py
{two}: Late fees: yes
  code
    src/new.py

To reread: {one}, {two}
2 decisions to reread. Check that each change still does what they say.
",
        one = decision(1),
        two = decision(2)
    );
    assert_eq!(second(t.path()), want);
}

#[test]
fn a_changed_rules_line_lists_what_that_line_cites() {
    let rules = |loans: &str, fees: &str| {
        format!(
            "# Rules\n\n- {loans} ({}).\n- {fees} ({}).\n",
            decision(1),
            decision(2)
        )
    };
    let t = repo_with(|t| t.write("PRODUCT.md", rules("Two weeks", "No fees")));
    t.write("PRODUCT.md", rules("Two weeks", "No fees at all"));
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", "  records\n    PRODUCT.md:4\n")
    );
    // A line taken away from beside one that cites, and a line that only moved.
    t.write(
        "PRODUCT.md",
        format!("# Rules\n\n- No fees ({}).\n", decision(2)),
    );
    assert_eq!(second(t.path()), NONE);
    t.write(
        "PRODUCT.md",
        format!(
            "# Rules\n\n- No fees ({}).\n-   Two   weeks ({}).\n",
            decision(2),
            decision(1)
        ),
    );
    assert_eq!(second(t.path()), NONE);
}

#[test]
fn a_changed_line_in_an_accepted_rfc_or_its_row_is_listed_and_a_draft_is_not() {
    let rfc = |status: &str, body: &str| {
        format!(
            "# RFC 0001: Holds\n\n- **Status**: {status}\n\n{body} ({}).\n\nAlso ({}).\n",
            decision(1),
            decision(2)
        )
    };
    let index = |title: &str| {
        format!(
            "| RFC | Title |\n| --- | --- |\n| 0001 | {title} {} |\n",
            decision(2)
        )
    };
    let t = repo_with(|t| {
        t.write("precedent.toml", format!("{CONFIG}rfcs = \"rfcs\"\n"));
        t.write("rfcs/0001-holds.md", rfc("Accepted", "Before"));
        t.write("rfcs/README.md", index("Holds"));
    });
    t.write("rfcs/0001-holds.md", rfc("Accepted", "After"));
    assert_eq!(
        second(t.path()),
        loans("  records\n    rfcs/0001-holds.md:5\n")
    );
    t.write("rfcs/0001-holds.md", rfc("Accepted", "Before"));
    t.write("rfcs/README.md", index("Longer holds"));
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", "  records\n    rfcs/README.md:3\n")
    );
    t.write("rfcs/README.md", index("Holds"));
    t.write("rfcs/0001-holds.md", rfc("Draft", "After"));
    assert_eq!(second(t.path()), NONE);
    // An RFC that was moved and edited counts whole. Only moved, it doesn't count.
    std::fs::remove_file(t.path().join("rfcs/0001-holds.md")).unwrap();
    t.write("rfcs/0001-held.md", rfc("Accepted", "Before"));
    assert_eq!(second(t.path()), NONE);
    t.write("rfcs/0001-held.md", rfc("Accepted", "Held"));
    let out = second(t.path());
    assert!(
        out.contains("rfcs/0001-held.md:5") && out.contains("rfcs/0001-held.md:7"),
        "{out}"
    );
}

#[test]
fn a_decision_in_the_first_list_is_not_listed_again() {
    let t = repo();
    longer_loans(&t);
    t.write("src/a.py", citing(1, "days = 21"));
    let out = text(t.path());
    assert_eq!(out.matches(": Loan length").count(), 1, "{out}");
    assert!(
        out.ends_with("\n\nWhat this branch changed cites no other decision.\n"),
        "{out}"
    );
    // Another decision the changed file cites is listed after the first part.
    t.write("src/a.py", citing(2, "days = 21"));
    let out = text(t.path());
    // With both lists, the numbers of both stand before the last line that counts.
    let second = one_to_reread(2, "Late fees", &code("src/a.py"));
    let second = second.replace("To reread", &format!("Changed: {}\nTo reread", decision(1)));
    assert!(out.ends_with(&format!("\n\n{second}")), "{out}");
}

#[test]
fn unchanged_and_ignored_files_and_files_that_cite_nothing_are_not_listed() {
    let t = repo_with(|t| {
        t.write(
            "precedent.toml",
            format!("{CONFIG}ignore = [\"src/vendor\"]\n"),
        );
        t.write("src/vendor/v.py", citing(1, "a = 1"));
    });
    t.write("src/vendor/v.py", citing(1, "a = 2"));
    t.write("src/plain.py", "nothing = 0\n");
    let out = precedent(t.path(), &["impact"]);
    assert_eq!(out.code, 0, "{}", out.err);
    assert!(
        out.out
            .ends_with(&format!("\nNo decision changed.\n\n{NONE}")),
        "{}",
        out.out
    );
}

#[test]
fn a_missing_decision_is_left_to_check() {
    let t = repo();
    t.write("src/a.py", citing(9, "days = 30"));
    assert_eq!(
        second(t.path()),
        format!(
            "{NONE}check finds 1 error, so this list may be incomplete. Run precedent check.\n"
        )
    );
}

#[test]
fn a_heading_with_no_choice_prints_the_title_alone() {
    let t = repo_with(|t| {
        t.write(
            "DECISIONS.md",
            "# Decisions\n\n## 1. Loan length\n\nDecided 2025-01-15.\n",
        )
    });
    t.write("src/a.py", citing(1, "days = 30"));
    let out = second(t.path());
    assert!(
        out.contains(&format!("\n{}: Loan length\n  code\n", decision(1))),
        "{out}"
    );
}

#[test]
fn a_file_only_moved_is_not_listed_and_one_changed_on_the_way_is() {
    let t = repo();
    std::fs::rename(t.path().join("src/a.py"), t.path().join("src/b.py")).unwrap();
    // Before git is told about it and after, the answer is the same.
    assert_eq!(second(t.path()), NONE);
    git(t.path(), &["add", "-A"]);
    assert_eq!(second(t.path()), NONE);
    t.write("src/b.py", citing(1, "days = 30"));
    assert_eq!(second(t.path()), loans(&code("src/b.py")));
    // A copy is a new file: the one it came from is still there.
    let same = format!("# {}\n", decision(1));
    t.write("src/a.py", &same);
    t.write("src/b.py", &same);
    let out = second(t.path());
    assert!(
        !out.contains("src/a.py") && out.contains("src/b.py"),
        "{out}"
    );
}

#[test]
fn becoming_executable_is_not_a_change() {
    use std::os::unix::fs::PermissionsExt;
    let t = repo();
    ahead(t.path());
    std::fs::set_permissions(
        t.path().join("src/a.py"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    assert_eq!(second(t.path()), NONE);
}

#[test]
fn odd_file_names_are_listed() {
    let t = repo();
    // The last is an accent kept as a separate mark, which a Mac stores as typed while git
    // records the one-character form. That part only means something on a Mac.
    let names = [
        "src/a b.py",
        "src/é.py",
        "src/a*.py",
        "src/:a.py",
        "src/o\u{308}.py",
    ];
    for name in names {
        t.write(name, citing(1, "new"));
    }
    let out = second(t.path());
    for name in names {
        assert!(out.contains(&format!("\n    {name}\n")), "{name}: {out}");
    }
    commit(t.path(), "names");
    // Moving main this way leaves the files on disk as they were typed.
    git(t.path(), &["branch", "-f", "main", "HEAD"]);
    ahead(t.path());
    assert_eq!(second(t.path()), NONE);
    t.write("src/o\u{308}.py", citing(1, "newer"));
    assert_eq!(second(t.path()), loans(&code("src/o\u{308}.py")));
}

// Only means something on a Mac, where the old name still opens the renamed file.
#[test]
fn a_file_renamed_only_in_case_and_changed_is_listed() {
    let t = repo_with(|t| t.write("src/casefile.py", citing(1, "old")));
    ahead(t.path());
    std::fs::rename(
        t.path().join("src/casefile.py"),
        t.path().join("src/CaseFile.py"),
    )
    .unwrap();
    assert_eq!(second(t.path()), NONE);
    t.write("src/CaseFile.py", citing(1, "new"));
    assert_eq!(second(t.path()), loans(&code("src/CaseFile.py")));
}

#[test]
fn a_linked_file_is_listed_only_when_what_it_reaches_changed() {
    use std::os::unix::fs::symlink;
    let rules = |loans: &str| {
        format!(
            "# Rules\n\n- {loans} ({}).\n- Fees ({}).\n",
            decision(1),
            decision(2)
        )
    };
    let t = repo_with(|t| {
        t.write("shared/RULES.md", rules("Two weeks"));
        t.write("shared/link.py", citing(2, "old"));
        std::fs::remove_file(t.path().join("PRODUCT.md")).unwrap();
        symlink("shared/RULES.md", t.path().join("PRODUCT.md")).unwrap();
        symlink("../shared/link.py", t.path().join("src/link.py")).unwrap();
    });
    ahead(t.path());
    assert_eq!(second(t.path()), NONE);
    t.write("shared/link.py", citing(2, "new"));
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", &code("src/link.py"))
    );
    // A linked record still goes by line, against what its target held.
    t.write("shared/link.py", citing(2, "old"));
    t.write("shared/RULES.md", rules("Three weeks"));
    assert_eq!(second(t.path()), loans("  records\n    PRODUCT.md:3\n"));
}

// Harder than one link to a file in the repository: it counts as changed, changed or not.
#[test]
fn a_link_that_cannot_be_followed_simply_counts_as_changed() {
    use std::os::unix::fs::symlink;
    let outside = Temp::new("impact-outside");
    outside.write("far.py", citing(2, "far"));
    let t = repo_with(|t| {
        t.write("shared/real.py", citing(2, "old"));
        symlink("real.py", t.path().join("shared/middle.py")).unwrap();
        symlink("../shared/middle.py", t.path().join("src/twice.py")).unwrap();
        symlink(outside.path().join("far.py"), t.path().join("src/out.py")).unwrap();
        symlink("../shared", t.path().join("src/folder")).unwrap();
    });
    let out = second(t.path());
    for name in ["src/twice.py", "src/out.py"] {
        assert!(out.contains(&format!("\n    {name}\n")), "{name}: {out}");
    }
    // A link made on this branch is new, even to a file that didn't change.
    symlink("../shared/real.py", t.path().join("src/fresh.py")).unwrap();
    let out = second(t.path());
    assert!(out.contains("\n    src/fresh.py\n"), "{out}");
}

// The link is what changed: the file it points at now did not.
#[test]
fn a_link_pointed_at_another_file_is_listed() {
    use std::os::unix::fs::symlink;
    let t = repo_with(|t| {
        t.write("shared/old.py", citing(2, "old"));
        t.write("shared/other.py", citing(2, "other"));
        symlink("../shared/old.py", t.path().join("src/link.py")).unwrap();
    });
    std::fs::remove_file(t.path().join("src/link.py")).unwrap();
    symlink("../shared/other.py", t.path().join("src/link.py")).unwrap();
    let out = second(t.path());
    assert!(out.contains("\n    src/link.py\n"), "{out}");
}

#[test]
fn a_linked_rules_file_pointed_at_another_file_is_listed() {
    use std::os::unix::fs::symlink;
    let t = repo_with(|t| {
        t.write("shared/old.md", format!("- Old ({}).\n", decision(2)));
        t.write("shared/other.md", format!("- Other ({}).\n", decision(2)));
        std::fs::remove_file(t.path().join("PRODUCT.md")).unwrap();
        symlink("shared/old.md", t.path().join("PRODUCT.md")).unwrap();
    });
    std::fs::remove_file(t.path().join("PRODUCT.md")).unwrap();
    symlink("shared/other.md", t.path().join("PRODUCT.md")).unwrap();
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", "  records\n    PRODUCT.md:1\n")
    );
}

#[test]
fn a_change_git_was_told_to_overlook_is_listed() {
    for flag in ["--skip-worktree", "--assume-unchanged"] {
        let t = repo();
        git(t.path(), &["update-index", flag, "src/a.py", "PRODUCT.md"]);
        t.write("src/a.py", citing(1, "days = 30"));
        t.write("PRODUCT.md", format!("- Thirty days ({}).\n", decision(1)));
        assert_eq!(
            second(t.path()),
            loans("  code\n    src/a.py\n  records\n    PRODUCT.md:1\n"),
            "{flag}"
        );
    }
}

#[test]
fn a_file_in_a_repository_inside_a_listed_folder_is_listed() {
    let t = repo();
    let inner = t.path().join("src/nested");
    std::fs::create_dir_all(&inner).unwrap();
    init(&inner, "main");
    // The same text as a file that has gone, which must not pass for a move.
    t.write("src/nested/n.py", format!("# {}\n", decision(1)));
    commit(&inner, "inner");
    std::fs::remove_file(t.path().join("src/a.py")).unwrap();
    let out = second(t.path());
    assert!(out.contains("\n    src/nested/n.py\n"), "{out}");
}

// Line endings are the repo's to set, so only what git would record counts.
#[test]
fn line_endings_alone_are_not_a_change() {
    let rules = format!("# Rules\r\n\r\n- Two weeks ({}).\r\n", decision(1));
    // Recorded with plain line ends and checked out with the other kind.
    let t = repo();
    ahead(t.path());
    git(t.path(), &["config", "core.autocrlf", "true"]);
    t.write("src/a.py", format!("# {}\r\n", decision(1)));
    t.write("PRODUCT.md", &rules);
    assert_eq!(second(t.path()), NONE);
    // Recorded with them, before the setting was turned on.
    let t = repo_with(|t| t.write("src/a.py", format!("# {}\r\n", decision(1))));
    git(t.path(), &["config", "core.autocrlf", "true"]);
    ahead(t.path());
    assert_eq!(second(t.path()), NONE);
    // And with no setting at all.
    let t = repo();
    ahead(t.path());
    t.write("src/a.py", format!("# {}\r\n", decision(1)));
    assert_eq!(second(t.path()), NONE);
}

#[test]
fn settings_for_git_diff_change_nothing() {
    let rules = |fees: &str| {
        format!(
            "# Rules\n\n- Two weeks ({}).\n- {fees} ({}).\n",
            decision(1),
            decision(2)
        )
    };
    let t = repo_with(|t| t.write("PRODUCT.md", rules("No fees")));
    for (key, value) in [
        ("diff.noprefix", "true"),
        ("diff.external", "false"),
        ("diff.interHunkContext", "50"),
        ("color.ui", "always"),
    ] {
        git(t.path(), &["config", key, value]);
    }
    t.write(".gitattributes", "PRODUCT.md -diff\n");
    t.write("PRODUCT.md", rules("No fees at all"));
    let want = one_to_reread(2, "Late fees", "  records\n    PRODUCT.md:4\n");
    assert_eq!(second(t.path()), want);
    let plain = text(t.path());
    for (name, value) in [("GIT_DIFF_OPTS", "-u3"), ("GIT_LITERAL_PATHSPECS", "1")] {
        let out = clean(env!("CARGO_BIN_EXE_precedent"), t.path(), &["impact"])
            .env(name, value)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), plain, "{name}");
    }
}

#[test]
fn a_touched_file_leaves_the_index_alone() {
    let t = repo();
    // Touched and not changed, which is what makes `git diff` rewrite the index.
    let file = std::fs::File::options()
        .write(true)
        .open(t.path().join("src/a.py"))
        .unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    let before = everything(&t.path().join(".git"));
    assert_eq!(text(t.path()), nothing_to_compare(t.path(), "main"));
    assert_eq!(everything(&t.path().join(".git")), before);
    ahead(t.path());
    let before = everything(&t.path().join(".git"));
    assert_eq!(second(t.path()), NONE);
    assert_eq!(everything(&t.path().join(".git")), before);
}

#[test]
fn a_folder_of_a_bigger_repo_and_a_worktree_list_their_own_files() {
    let t = Temp::new("impact-second-sub");
    let main = t.path().join("repo");
    std::fs::create_dir(&main).unwrap();
    init(&main, "main");
    files(&t, "repo/library/");
    commit(&main, "start");
    let linked = t.path().join("linked");
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "work",
            linked.to_str().unwrap(),
        ],
    );
    ahead(&linked);
    let library = linked.join("library");
    assert_eq!(second(&library), NONE);
    std::fs::write(library.join("src/a.py"), citing(1, "days = 30")).unwrap();
    assert_eq!(second(&library), loans(&code("src/a.py")));
}

#[test]
fn a_moved_rules_file_lists_only_its_edited_lines() {
    let rules = |second_line: &str| {
        format!(
            "# Rules\n\n- Two weeks ({}).\n- {second_line} ({}).\n",
            decision(1),
            decision(2)
        )
    };
    let t = repo_with(|t| t.write("PRODUCT.md", rules("No fees")));
    std::fs::remove_file(t.path().join("PRODUCT.md")).unwrap();
    t.write("docs/rules.md", rules("No fees at all"));
    t.write(
        "precedent.toml",
        CONFIG.replace("PRODUCT.md", "docs/rules.md"),
    );
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", "  records\n    docs/rules.md:4\n")
    );
}

#[test]
fn a_changed_rules_file_left_out_by_a_partial_clone_says_how_to_get_it() {
    let source = repo();
    git(source.path(), &["config", "uploadpack.allowFilter", "true"]);
    source.write("PRODUCT.md", format!("- Three weeks ({}).\n", decision(1)));
    commit(source.path(), "rules");
    git(source.path(), &["switch", "-q", "main"]);
    let t = Temp::new("impact-partial-rules");
    let url = format!("file://{}", source.path().display());
    git(
        t.path(),
        &["clone", "-q", "--filter=blob:none", "-b", "work", &url, "."],
    );
    let blob = git(source.path(), &["rev-parse", "main:PRODUCT.md"]);
    let err = stops(t.path(), &["can't read PRODUCT.md as it was at "]);
    assert!(!has(t.path(), &blob), "impact fetched it");
    follow(t.path(), &err, "show", "");
    assert_eq!(second(t.path()), loans("  records\n    PRODUCT.md:1\n"));
}

#[test]
fn files_git_cannot_hand_over_stop_impact() {
    // Git can't hand over a changed code file's folder.
    let t = repo();
    t.write("src/a.py", citing(1, "days = 30"));
    lose(t.path(), "main:src");
    stops(t.path(), &["git says"]);
}

// A folder that is a link could be pointed anywhere, so what is behind it isn't followed.
#[test]
fn a_link_under_a_linked_folder_counts_as_changed() {
    use std::os::unix::fs::symlink;
    let t = repo_with(|t| {
        t.write("real.md", format!("- Kept ({}).\n", decision(2)));
        std::fs::create_dir(t.path().join("shared")).unwrap();
        symlink("../real.md", t.path().join("shared/rules.md")).unwrap();
        symlink("shared", t.path().join("docs")).unwrap();
        std::fs::remove_file(t.path().join("PRODUCT.md")).unwrap();
        t.write(
            "precedent.toml",
            CONFIG.replace("PRODUCT.md", "docs/rules.md"),
        );
    });
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", "  records\n    docs/rules.md:1\n")
    );
}

/// Every file under `folder`, with what it holds.
fn everything(folder: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(everything(&path));
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    out
}

// A filter is a program of the repo's or the user's, which can write anywhere, `.git` included.
#[test]
fn impact_runs_no_filter_and_writes_nothing() {
    let marks = Temp::new("impact-marks");
    let marker = marks.path().join("ran");
    let t = repo();
    let clean = format!("sh -c 'echo ran >> \"{}\"; cat'", marker.display());
    git(t.path(), &["config", "filter.mine.clean", &clean]);
    git(t.path(), &["config", "filter.mine.required", "true"]);
    t.write(".gitattributes", "* filter=mine\n");
    t.write("src/a.py", citing(1, "days = 30"));
    let before = everything(&t.path().join(".git"));
    assert_eq!(second(t.path()), loans(&code("src/a.py")));
    assert!(!marker.exists(), "the filter ran");
    assert_eq!(everything(&t.path().join(".git")), before);
}

// Someone without the program, such as Git LFS, still gets the lists.
#[test]
fn a_filter_whose_program_is_missing_does_not_stop_impact() {
    let t = repo();
    git(
        t.path(),
        &["config", "filter.gone.clean", "no-such-program"],
    );
    git(t.path(), &["config", "filter.gone.required", "true"]);
    t.write(".gitattributes", "* filter=gone\n");
    t.write("src/a.py", citing(1, "days = 30"));
    assert_eq!(second(t.path()), loans(&code("src/a.py")));
}

// What a filter stores isn't what is on disk, and the filter isn't run to find out.
#[test]
fn a_file_stored_in_another_form_is_always_listed() {
    let t = Temp::new("impact-stored");
    init(t.path(), "main");
    files(&t, "");
    git(t.path(), &["config", "filter.upper.clean", "tr a-z A-Z"]);
    t.write(".gitattributes", "*.py filter=upper\n");
    commit(t.path(), "start");
    git(t.path(), &["switch", "-q", "-c", "work"]);
    t.write("src/a.py", citing(1, "days = 30"));
    commit(t.path(), "stored in capitals");
    git(t.path(), &["branch", "-f", "main", "HEAD"]);
    assert_eq!(second(t.path()), loans(&code("src/a.py")));
}

// More files than one command line takes.
#[test]
fn every_one_of_many_changed_files_is_listed() {
    let t = repo();
    for n in 0..501 {
        t.write(&format!("src/many/{n}.py"), citing(1, ""));
    }
    let out = second(t.path());
    assert_eq!(out.matches("    src/many/").count(), 501, "{out}");
}

// The first list covers the decisions file, so what its lines cite isn't read for the second.
#[test]
fn what_the_decisions_file_cites_is_not_in_the_second_list() {
    let t = repo();
    let see = format!("Three weeks, unlike {}.", decision(2));
    t.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", &see),
            entry(2, "Late fees", "None."),
        ]),
    );
    assert!(
        text(t.path()).ends_with("\n\nWhat this branch changed cites no other decision.\n"),
        "{}",
        text(t.path())
    );
}

// The branch may be what fixes it, so it counts whole instead of stopping both lists.
#[test]
fn an_old_record_that_is_not_text_counts_whole() {
    for old in [&b"- caf\xe9\n"[..], b"- a\0b\n"] {
        let t = repo_with(|t| t.write("PRODUCT.md", old));
        t.write(
            "PRODUCT.md",
            format!("- Kept.\n- Two weeks ({}).\n", decision(1)),
        );
        assert_eq!(second(t.path()), loans("  records\n    PRODUCT.md:2\n"));
    }
}

// What is read under a link can change while its new text is that of a file the branch deleted.
// That is a move for a file, not for a link.
#[test]
fn a_linked_file_git_does_not_track_never_passes_as_moved() {
    use std::os::unix::fs::symlink;
    let t = repo_with(|t| {
        t.write(".gitignore", "local\n");
        t.write("local/real.py", citing(2, "old"));
        t.write("shared/other.py", citing(2, "new"));
        symlink("../local/real.py", t.path().join("src/link.py")).unwrap();
    });
    t.write("local/real.py", citing(2, "new"));
    std::fs::remove_file(t.path().join("shared/other.py")).unwrap();
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", &code("src/link.py"))
    );
}

#[test]
fn a_link_that_reached_nothing_at_the_base_never_passes_as_moved() {
    use std::os::unix::fs::symlink;
    let t = repo_with(|t| {
        t.write("shared/other.py", citing(2, "new"));
        symlink("../shared/real.py", t.path().join("src/link.py")).unwrap();
    });
    std::fs::rename(
        t.path().join("shared/other.py"),
        t.path().join("shared/real.py"),
    )
    .unwrap();
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", &code("src/link.py"))
    );
}

// Its text is the same as the link's, and it cites a decision now and didn't before.
#[test]
fn a_text_file_that_becomes_a_link_counts_as_changed() {
    use std::os::unix::fs::symlink;
    let t = repo_with(|t| {
        t.write("shared/real.py", citing(2, "old"));
        t.write("src/link.py", "../shared/real.py");
    });
    std::fs::remove_file(t.path().join("src/link.py")).unwrap();
    symlink("../shared/real.py", t.path().join("src/link.py")).unwrap();
    assert_eq!(
        second(t.path()),
        one_to_reread(2, "Late fees", &code("src/link.py"))
    );
}

// `check` says nothing about a dotted number whose decision is gone, so `impact` has to (§9, §11).
#[test]
fn removing_a_decision_still_lists_the_places_that_cite_it_with_a_dot() {
    let t = repo_with(|t| {
        t.write("src/a.py", format!("# {}.2\n", decision(2)));
    });
    t.write(
        "DECISIONS.md",
        log(&[entry(1, "Loan length", "Two weeks.")]),
    );
    let out = text(t.path());
    assert!(out.contains("is gone: Late fees"), "{out}");
    assert!(out.contains("  code\n    src/a.py:1\n"), "{out}");
    let check = precedent(t.path(), &["check"]);
    assert_eq!(check.code, 0, "{}", check.out);
}

// Which files changed is decided by their content, so listing a pattern moves no file (§11, §12).
#[test]
fn adding_a_pattern_lists_nothing_as_changed_and_moves_places_to_tests() {
    let t = repo_with(|t| t.write("src/a_test.py", citing(2, "x = 1")));
    let listed = CONFIG.replace("[\"tests\"]", "[\"tests\", \"*_test.py\"]");
    t.write("precedent.toml", listed);
    let out = text(t.path());
    assert!(out.contains("No decision changed."), "{out}");
    assert!(
        out.contains("Nothing this branch changed cites a decision."),
        "{out}"
    );
    t.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "A krone a day."),
        ]),
    );
    let out = text(t.path());
    assert!(out.contains("  tests\n    src/a_test.py:1\n"), "{out}");
    assert!(!out.contains("  code\n"), "{out}");
}

fn nothing_to_compare(cwd: &Path, main: &str) -> String {
    format!(
        "Compared with {}, where this branch left {main}.\n\nNothing to compare: none of the files precedent reads has changed since that commit. To see what cites a decision, run precedent impact 1.\n",
        short(cwd, "HEAD")
    )
}

// On main right after a commit, "No decision changed." would read as an all-clear (§11).
#[test]
fn impact_says_when_there_is_nothing_to_compare() {
    let t = repo();
    git(t.path(), &["switch", "-q", "main"]);
    assert_eq!(text(t.path()), nothing_to_compare(t.path(), "main"));

    // A branch that main has moved past has nothing of its own either.
    commit(t.path(), "main moves on");
    git(t.path(), &["switch", "-q", "work"]);
    assert_eq!(text(t.path()), nothing_to_compare(t.path(), "main"));

    // A file precedent doesn't list isn't work it could compare.
    t.write("notes.txt", "Ask about the van.\n");
    assert_eq!(text(t.path()), nothing_to_compare(t.path(), "main"));
}

// The real name of the base, which is what a clone calls it.
#[test]
fn impact_names_the_base_when_there_is_nothing_to_compare() {
    let (_source, t) = single_branch("main", &[]);
    git(
        t.path(),
        &["fetch", "-q", "origin", "work:refs/remotes/origin/main"],
    );
    assert_eq!(text(t.path()), nothing_to_compare(t.path(), "origin/main"));
}

#[test]
fn impact_compares_when_a_listed_file_differs_or_main_lacks_a_commit() {
    let same = |t: &Temp| {
        let out = text(t.path());
        assert!(
            out.ends_with(
                "\n\nNo decision changed.\n\nNothing this branch changed cites a decision.\n"
            ),
            "{out}"
        );
    };
    // An edited file that cites nothing.
    let t = repo();
    t.write("tests/test_b.py", "x = 1\n");
    commit(t.path(), "more");
    git(t.path(), &["switch", "-q", "main"]);
    git(t.path(), &["merge", "-q", "work"]);
    t.write("tests/test_b.py", "x = 2\n");
    same(&t);

    // A new file git doesn't know yet, and a deleted one.
    let t = repo();
    t.write("src/new.py", "x = 1\n");
    same(&t);
    let t = repo();
    t.write("src/plain.py", "x = 1\n");
    commit(t.path(), "plain");
    git(t.path(), &["switch", "-q", "main"]);
    git(t.path(), &["merge", "-q", "work"]);
    std::fs::remove_file(t.path().join("src/plain.py")).unwrap();
    same(&t);

    // The config itself.
    let t = repo();
    t.write("precedent.toml", format!("{CONFIG}# Ours.\n"));
    same(&t);

    // A commit main doesn't have.
    let t = repo();
    commit(t.path(), "nothing in it");
    same(&t);
}

// A record is compared by the path `check` reads it at, even where listing folders misses it.
#[test]
fn impact_compares_a_record_git_ignores() {
    let t = repo();
    git(t.path(), &["switch", "-q", "main"]);
    git(t.path(), &["rm", "-q", "--cached", "PRODUCT.md"]);
    t.write(".gitignore", "PRODUCT.md\n");
    commit(t.path(), "rules kept out of git");
    let out = second(t.path());
    assert!(out.contains("\n    PRODUCT.md:3\n"), "{out}");
}

#[test]
fn impact_compares_rfcs_under_a_linked_folder_and_an_index_git_ignores() {
    let with_rfcs = format!("{CONFIG}rfcs = \"docs/rfcs\"\n");
    let t = repo_with(|t| {
        t.write("shared/rfcs/0001-a.md", "- **Status**: Draft\n");
        std::os::unix::fs::symlink("shared", t.path().join("docs")).unwrap();
        t.write("precedent.toml", &with_rfcs);
    });
    assert_eq!(second(t.path()), NONE);

    let t = repo_with(|t| {
        t.write(".gitignore", "README.md\n");
        t.write("docs/rfcs/README.md", "| RFC |\n| --- |\n");
        t.write("precedent.toml", &with_rfcs);
    });
    assert_eq!(second(t.path()), NONE);
}

// A deleted file in a folder of a bigger repo, where the base's names start at that folder.
#[test]
fn impact_sees_a_deleted_file_in_a_folder_of_a_bigger_repo() {
    let t = Temp::new("impact-sub-deleted");
    init(t.path(), "main");
    files(&t, "library/");
    t.write("library/src/plain.py", "x = 1\n");
    commit(t.path(), "start");
    let library = t.path().join("library");
    assert_eq!(text(&library), nothing_to_compare(&library, "main"));
    std::fs::remove_file(library.join("src/plain.py")).unwrap();
    assert_eq!(second(&library), NONE);
}

// One file that can't be opened is `check`'s to report, and `impact` still runs (§22).
#[test]
fn a_listed_file_that_cannot_be_opened_does_not_stop_impact_on_main() {
    use std::os::unix::fs::PermissionsExt;
    let t = repo();
    t.write("src/plain.py", "x = 1\n");
    commit(t.path(), "plain");
    git(t.path(), &["switch", "-q", "main"]);
    git(t.path(), &["merge", "-q", "work"]);
    let plain = t.path().join("src/plain.py");
    std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&plain).is_ok() {
        return; // running as root
    }
    let out = text(t.path());
    std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(out.contains("\nNo decision changed.\n"), "{out}");
    assert!(out.contains("check finds 1 error"), "{out}");
}
