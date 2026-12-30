//! Open work in `impact` (RFC 0008, §7, §9, §11, §14, §27): when `bd` is run, what it sees, when
//! it is refused, and one trial against the real `bd` when this machine has it. Every fixture
//! section sign is written as an escape so `precedent check` reads only the real citations here.

mod common;

use common::Temp;
use common::world::{Ran, World};
use std::collections::BTreeMap;
use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn cite(n: u32) -> String {
    format!("\u{a7}{n}")
}

fn entry(number: u32, title: &str, body: &str) -> String {
    format!("## {number}. {title}: **yes**\n\nDecided 2025-01-15.\n{body}\n\n")
}

fn log(entries: &[String]) -> String {
    format!("# Decisions\n\n{}", entries.concat())
}

const CONFIG: &str =
    "rules = \"PRODUCT.md\"\ndecisions = \"DECISIONS.md\"\ncode = [\"src\"]\ntests = [\"tests\"]\n";

/// A repo on branch `work` off `main`, with decisions 1 and 2, and a stand-in `bd` ready on PATH.
fn repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.git(&["branch", "-M", "main"]);
    let one = cite(1);
    w.write("precedent.toml", CONFIG);
    w.write("PRODUCT.md", format!("# Rules\n\n- Two weeks ({one}).\n"));
    w.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "None."),
        ]),
    );
    w.write("src/a.py", format!("# {one}\n"));
    w.write("tests/test_a.py", format!("# {one}\n"));
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
    w.git(&["switch", "-q", "-c", "work"]);
    stand_in(&w, "printf '[]\\n'");
    w
}

/// Gives `folder` (such as `w.repo()`) an embedded Dolt beads store with a sentinel file inside.
fn add_store_at(folder: &Path, db: &str) {
    let noms = folder
        .join(".beads/embeddeddolt")
        .join(db)
        .join(".dolt/noms");
    fs::create_dir_all(&noms).unwrap();
    fs::write(noms.join("manifest"), "manifest\n").unwrap();
    fs::write(noms.join("keep"), "intact\n").unwrap();
    fs::write(
        folder.join(".beads/metadata.json"),
        format!(
            "{{\"database\":\"dolt\",\"backend\":\"dolt\",\"dolt_mode\":\"embedded\",\"dolt_database\":\"{db}\",\"project_id\":\"proj-123\"}}\n"
        ),
    )
    .unwrap();
    fs::write(folder.join(".beads/config.yaml"), "no-git-ops: true\n").unwrap();
}

fn add_store(w: &World) {
    add_store_at(&w.repo(), "library");
}

/// Installs a stand-in `bd` that records how it was called, copies the metadata it saw, and runs `script`.
fn stand_in(w: &World, script: &str) {
    let record = w.root.join("record").display().to_string();
    let meta = w.root.join("seen-meta").display().to_string();
    let path = w.root.join("stub/bd");
    fs::write(
        &path,
        format!(
            "#!/bin/sh
{{
  echo \"args $*\"
  echo \"pwd $(pwd -P)\"
  echo \"HOME $HOME\"
  echo \"XDG_CONFIG_HOME $XDG_CONFIG_HOME\"
  echo \"XDG_DATA_HOME $XDG_DATA_HOME\"
  echo \"XDG_STATE_HOME $XDG_STATE_HOME\"
  echo \"XDG_CACHE_HOME $XDG_CACHE_HOME\"
  echo \"BD_DISABLE_METRICS $BD_DISABLE_METRICS\"
  echo \"BD_EXTRA ${{BD_EXTRA-unset}}\"
  echo \"BEADS_DIR ${{BEADS_DIR-unset}}\"
  echo \"BEADS_EXTRA ${{BEADS_EXTRA-unset}}\"
  echo \"DOLT_ROOT_PATH ${{DOLT_ROOT_PATH-unset}}\"
  echo \"GIT_SSH_COMMAND ${{GIT_SSH_COMMAND-unset}}\"
  echo \"GIT_CONFIG_GLOBAL ${{GIT_CONFIG_GLOBAL-unset}}\"
  echo \"GIT_CONFIG_COUNT ${{GIT_CONFIG_COUNT-unset}}\"
  echo \"GIT_NO_LAZY_FETCH ${{GIT_NO_LAZY_FETCH-unset}}\"
  echo \"GIT_ALLOW_PROTOCOL ${{GIT_ALLOW_PROTOCOL-unset}}\"
  echo \"GIT_CEILING_DIRECTORIES ${{GIT_CEILING_DIRECTORIES-unset}}\"
  echo \"link $(readlink \"$BEADS_DIR/embeddeddolt\")\"
  [ -e \"$BEADS_DIR/config.yaml\" ] && echo \"saw config.yaml\"
  [ -e \"$BEADS_DIR/redirect\" ] && echo \"saw redirect\"
  for f in \"$HOME\"/* \"$HOME\"/.[!.]*; do [ -e \"$f\" ] && echo \"in home $f\"; done
}} >> '{record}'
[ -f \"$BEADS_DIR/metadata.json\" ] && cat \"$BEADS_DIR/metadata.json\" > '{meta}'
{script}
"
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn stand_in_json(w: &World, list_json: &str) {
    let payload = w.root.join("payload.json");
    fs::write(&payload, list_json).unwrap();
    stand_in(w, &format!("cat '{}'", payload.display()));
}

fn calls(w: &World) -> String {
    fs::read_to_string(w.root.join("record")).unwrap_or_default()
}

fn change_two(w: &World) {
    w.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "One krone a day."),
        ]),
    );
}

fn change_both(w: &World) {
    w.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Three weeks."),
            entry(2, "Late fees", "One krone a day."),
        ]),
    );
}

fn impact(w: &World) -> Ran {
    w.precedent_in(&w.repo(), &["impact"])
}

fn inert(ran: &Ran) {
    for text in [&ran.out, &ran.err] {
        for line in text.lines() {
            assert!(!line.trim_start().starts_with("::"), "{line:?}\n{text}");
            assert!(!line.contains("##["), "{line:?}\n{text}");
        }
        let raw = |c: char| {
            (c.is_control() && c != '\n')
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        };
        assert!(!text.chars().any(raw), "{text:?}");
    }
}

#[test]
fn bd_runs_once_isolated_with_three_settings_keys_and_cleans_up() {
    let w = repo("isolated");
    add_store(&w);
    change_both(&w);
    stand_in_json(
        &w,
        &format!(
            "[{{\"id\":\"lib-2\",\"title\":\"Charge late fee ({})\"}},{{\"id\":\"lib-1\",\"title\":\"Extend loans ({})\"}}]",
            cite(2),
            cite(1)
        ),
    );

    let mut cmd = w.command("precedent", &w.repo());
    cmd.arg("impact")
        .env("BD_DISABLE_METRICS", "0")
        .env("BD_EXTRA", "leak")
        .env("BEADS_DIR", w.root.join("elsewhere"))
        .env("BEADS_EXTRA", "leak")
        .env("DOLT_ROOT_PATH", w.root.join("elsewhere"))
        .env("GIT_SSH_COMMAND", "theirs")
        .env("XDG_DATA_HOME", w.root.join("home/data"))
        .env("XDG_STATE_HOME", w.root.join("home/state"))
        .env("XDG_CACHE_HOME", w.root.join("home/cache"));
    let ran = World::finish(cmd);
    assert_eq!(ran.code, 0, "{}", ran.both());

    let seen = calls(&w);
    assert_eq!(
        seen.matches("args ").count(),
        1,
        "bd ran more than once:\n{seen}"
    );
    let line = |key: &str| {
        seen.lines()
            .find_map(|l| l.strip_prefix(key))
            .unwrap_or_else(|| panic!("missing {key} in:\n{seen}"))
            .trim()
            .to_string()
    };
    assert_eq!(line("args"), "list --limit 0 --json --readonly");
    let pwd = PathBuf::from(line("pwd"));
    assert!(pwd.starts_with(w.root.join("tmp")), "pwd={pwd:?}");
    assert_eq!(
        PathBuf::from(line("BEADS_DIR")),
        pwd.join(".beads"),
        "{seen}"
    );
    assert_eq!(
        PathBuf::from(line("GIT_CEILING_DIRECTORIES")),
        w.root.join("tmp"),
        "{seen}"
    );
    assert_eq!(line("BD_DISABLE_METRICS"), "1");
    assert_eq!(line("BD_EXTRA"), "unset");
    assert_eq!(line("BEADS_EXTRA"), "unset");
    assert_eq!(line("DOLT_ROOT_PATH"), "unset");
    assert_eq!(line("GIT_SSH_COMMAND"), "unset");
    assert_eq!(line("GIT_CONFIG_GLOBAL"), "unset");
    assert_eq!(line("GIT_NO_LAZY_FETCH"), "1");
    assert_eq!(line("GIT_ALLOW_PROTOCOL"), "none");
    assert_eq!(
        PathBuf::from(line("link")),
        w.repo().join(".beads/embeddeddolt")
    );
    let home = PathBuf::from(line("HOME"));
    assert!(home.starts_with(w.root.join("tmp")), "home={home:?}");
    for xdg in [
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
    ] {
        assert_eq!(PathBuf::from(line(xdg)), home, "{xdg}");
    }
    assert!(!seen.contains("saw config.yaml"), "{seen}");
    assert!(!seen.contains("saw redirect"), "{seen}");
    assert!(!seen.contains("in home"), "{seen}");

    // Only the three keys go in our metadata.json, nothing else from the repo's metadata.json.
    let meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(w.root.join("seen-meta")).unwrap()).unwrap();
    assert_eq!(
        meta,
        serde_json::json!({
            "backend": "dolt",
            "dolt_mode": "embedded",
            "dolt_database": "library",
        })
    );

    // Every temporary folder is gone, and the sentinel file in the real database is still there.
    assert_eq!(fs::read_dir(w.root.join("tmp")).unwrap().count(), 0);
    assert_eq!(
        w.read(".beads/embeddeddolt/library/.dolt/noms/keep"),
        "intact\n"
    );
}

#[test]
fn matching_fields_ranges_backticks_types_and_sorting_follow_code_citation_rules() {
    let w = repo("matching");
    add_store(&w);
    change_two(&w);
    let two = cite(2);
    let list = serde_json::json!([
        {"id": "lib-d", "title": "In acceptance", "acceptance_criteria": format!("Must follow {two}.")},
        {"id": "lib-b", "title": "In description", "description": format!("In backticks `{two}`."), "status": "in_progress", "issue_type": "bug"},
        {"id": "lib-c", "title": "In design", "design": format!("Covers \u{a7}\u{a7}1-3."), "issue_type": "decision"},
        {"id": "lib-a", "title": format!("In title {two}"), "notes": format!("Also {two}"), "issue_type": "question"},
        {"id": "lib-notes", "title": "Only notes", "notes": format!("Was {two}"), "comments": [{"body": format!("{two}")}]},
        {"id": "lib-twenty", "title": format!("Higher number {}0", two)},
        {"id": "lib-rfc", "title": format!("RFC 0002 {two} section")}
    ]);
    stand_in_json(&w, &list.to_string());

    let ran = impact(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let want = format!(
        "{two} changed: Late fees
  open work
    lib-a  In title {two}
    lib-b  In description
    lib-c  In design
    lib-d  In acceptance

Changed: {two}
1 decision changed, cited in no file yet. Check the open work.
"
    );
    assert!(ran.out.contains(&want), "{}", ran.out);
    assert!(!ran.out.contains("Nothing cites it yet."), "{}", ran.out);
    for excluded in ["lib-notes", "lib-twenty", "lib-rfc"] {
        assert!(
            !ran.out.contains(excluded),
            "{excluded} leaked:\n{}",
            ran.out
        );
    }
}

#[test]
fn added_gone_with_dotted_citation_two_decisions_second_list_and_single_decision() {
    let w = repo("shapes");
    add_store(&w);
    // Decision 1 stays as it is (and src/a.py changes so decision 1 goes in the second list).
    // Decision 2 is removed (cited only via a dotted 2.1 citation in a bead), and decision 3 is added.
    w.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(3, "Holds", "Two holds."),
        ]),
    );
    w.write("src/a.py", format!("x = 2  # {}\n", cite(1)));
    let list = serde_json::json!([
        {"id": "lib-1", "title": "Touches first", "description": cite(1)},
        {"id": "lib-2", "title": "Touches gone and added", "description": format!("{}.1 and {}", cite(2), cite(3))}
    ]);
    stand_in_json(&w, &list.to_string());

    let ran = impact(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let (one, two, three) = (cite(1), cite(2), cite(3));
    assert!(
        ran.out.contains(&format!(
            "{three} added: Holds\n  open work\n    lib-2  Touches gone and added\n"
        )),
        "{}",
        ran.out
    );
    assert!(
        ran.out.contains(&format!(
            "{two} is gone: Late fees\n  open work\n    lib-2  Touches gone and added\n  Point it at another decision.\n"
        )),
        "{}",
        ran.out
    );
    // Decision 1 is in the second list only, so lib-1 is NOT listed under it.
    assert!(
        ran.out
            .contains(&format!("To reread: {one}\n1 decision to reread.")),
        "{}",
        ran.out
    );
    assert!(!ran.out.contains("lib-1"), "{}", ran.out);

    // `impact 1` lists lib-1 even outside git (PATH stripped of git).
    fs::remove_file(w.root.join("tools/git")).unwrap();
    let single = w.precedent_in(&w.repo(), &["impact", "1"]);
    assert_eq!(single.code, 0, "{}", single.both());
    assert!(
        single
            .out
            .contains("  records\n    PRODUCT.md:3\n  open work\n    lib-1  Touches first\n"),
        "{}",
        single.out
    );
}

#[test]
fn gone_decision_counts_files_and_beads_together_and_only_beads_plural_and_added_lines() {
    // 1. Gone with 2 beads and 0 files -> "Point these at another decision."
    let w = repo("gone-two-beads");
    add_store(&w);
    w.write(
        "DECISIONS.md",
        log(&[entry(1, "Loan length", "Two weeks.")]),
    );
    stand_in_json(
        &w,
        &serde_json::json!([
            {"id": "lib-1", "title": "First", "description": cite(2)},
            {"id": "lib-2", "title": "Second", "description": cite(2)}
        ])
        .to_string(),
    );
    let out = impact(&w).out;
    assert!(
        out.contains("  Point these at another decision.\n"),
        "{out}"
    );
    assert!(
        out.contains("1 decision changed, cited in no file yet. Check the open work.\n"),
        "{out}"
    );

    // 2. Gone with 1 file and 1 bead -> "Point these at another decision.", file count stays 1.
    w.write("src/b.py", format!("# {}\n", cite(2)));
    stand_in_json(
        &w,
        &serde_json::json!([{"id": "lib-1", "title": "Only one bead", "description": cite(2)}])
            .to_string(),
    );
    let out = impact(&w).out;
    assert!(
        out.contains("  code\n    src/b.py:1\n  open work\n    lib-1  Only one bead\n  Point these at another decision.\n"),
        "{out}"
    );
    assert!(
        out.contains("1 decision changed, cited in 1 place. Check that it still holds.\n"),
        "{out}"
    );

    // 3. Two added decisions, cited only by beads -> "2 decisions added, cited in no file yet..."
    let w = repo("two-added-beads");
    add_store(&w);
    w.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "None."),
            entry(3, "Holds", "One."),
            entry(4, "Renewals", "Two."),
        ]),
    );
    stand_in_json(
        &w,
        &serde_json::json!([{"id": "lib-3", "title": "Holds", "description": cite(3)}]).to_string(),
    );
    let out = impact(&w).out;
    assert!(
        out.contains("Added: \u{a7}3, \u{a7}4\n2 decisions added, cited in no file yet. Check the open work.\n"),
        "{out}"
    );

    // 4. Two changed decisions, cited only by beads -> "2 decisions changed, cited in no file yet..."
    let w = repo("two-changed-beads");
    add_store(&w);
    w.write("precedent.toml", "decisions = \"DECISIONS.md\"\n");
    w.write(
        "DECISIONS.md",
        log(&[
            entry(1, "Loan length", "Three weeks."),
            entry(2, "Late fees", "A krone."),
        ]),
    );
    stand_in_json(
        &w,
        &serde_json::json!([{"id": "lib-2", "title": "Fees", "description": cite(2)}]).to_string(),
    );
    let out = impact(&w).out;
    assert!(
        out.contains("2 decisions changed, cited in no file yet. Check the open work.\n"),
        "{out}"
    );

    // 5. `impact 2` when only a bead cites decision 2 -> no "Nothing cites it yet."
    let single = w.precedent_in(&w.repo(), &["impact", "2"]);
    assert_eq!(
        single.out,
        format!("{}: Late fees\n  open work\n    lib-2  Fees\n", cite(2))
    );
}

#[test]
fn bd_never_starts_without_database_without_changed_decisions_or_from_other_commands() {
    // No .beads at all -> byte-for-byte identical, bd not started.
    let w = repo("not-started");
    change_two(&w);
    let without = impact(&w);
    assert_eq!(without.code, 0);
    assert_eq!(calls(&w), "");

    // .beads with settings only and no embeddeddolt -> passed over, byte-for-byte identical.
    w.write(".beads/config.yaml", "no-git-ops: true\n");
    let settings_only = impact(&w);
    assert_eq!(settings_only.out, without.out);
    assert_eq!(calls(&w), "");

    // No decision changed (even with a broken symlink .beads!) -> not even looked at!
    let w = repo("no-change");
    symlink("nowhere", w.repo().join(".beads")).unwrap();
    let untouched = impact(&w);
    assert_eq!(untouched.code, 0);
    assert!(!untouched.out.contains("Open work wasn't read"));
    w.write("src/a.py", format!("x = 9  # {}\n", cite(1)));
    let code_only = impact(&w);
    assert_eq!(code_only.code, 0);
    assert!(!code_only.out.contains("Open work wasn't read"));
    assert_eq!(calls(&w), "");

    // check, status, coverage, entries, and pre-commit hook never touch beads or run bd.
    let w = repo("other-commands");
    stand_in(&w, "exit 99");
    let check_without = w.precedent_in(&w.repo(), &["check", "--strict"]).out;
    add_store(&w);
    for args in [
        &["check"][..],
        &["check", "--strict"],
        &["status"],
        &["status", "--json"],
        &["coverage"],
        &["entries"],
        &["entries", "--json"],
    ] {
        let ran = w.precedent_in(&w.repo(), args);
        assert_eq!(ran.code, 0, "{args:?}: {}", ran.both());
    }
    assert_eq!(
        w.precedent_in(&w.repo(), &["check", "--strict"]).out,
        check_without
    );
    assert_eq!(w.init().code, 0);
    w.write("src/new.py", "y = 1\n");
    w.git(&["add", "src/new.py"]);
    w.git(&["commit", "-q", "-m", "hook runs check only"]);
    assert_eq!(calls(&w), "");
}

#[test]
fn worktree_and_subfolder_find_main_checkout_beads_and_bare_worktree_does_not() {
    let w = repo("worktree");
    add_store(&w);
    stand_in_json(
        &w,
        &serde_json::json!([{"id": "lib-9", "title": "From main checkout", "description": cite(2)}])
            .to_string(),
    );

    // Linked worktree with a settings-only .beads falls through to the main checkout's store.
    w.git(&["worktree", "add", "-q", "../tree", "-b", "feature"]);
    let tree = w.root.join("tree");
    fs::create_dir_all(tree.join(".beads")).unwrap();
    fs::write(tree.join(".beads/config.yaml"), "no-git-ops: true\n").unwrap();
    fs::write(
        tree.join("DECISIONS.md"),
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "Two kroner."),
        ]),
    )
    .unwrap();
    let ran = w.precedent_in(&tree, &["impact"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out.contains("    lib-9  From main checkout\n"),
        "{}",
        ran.out
    );

    // Subfolder with its own precedent.toml and no local .beads finds .beads at repo top.
    w.write("sub/precedent.toml", "decisions = \"DECISIONS.md\"\n");
    w.write("sub/DECISIONS.md", log(&[entry(2, "Sub", "Yes.")]));
    let sub_ran = w.precedent_in(&w.repo().join("sub"), &["impact", "2"]);
    assert_eq!(sub_ran.code, 0, "{}", sub_ran.both());
    assert!(
        sub_ran.out.contains("    lib-9  From main checkout\n"),
        "{}",
        sub_ran.out
    );

    // Worktree reached through a symbolic link still finds the main checkout's store.
    let via_link = w.root.join("tree-link");
    symlink(&tree, &via_link).unwrap();
    let linked_ran = w.precedent_in(&via_link, &["impact"]);
    assert_eq!(linked_ran.code, 0, "{}", linked_ran.both());
    assert!(
        linked_ran.out.contains("    lib-9  From main checkout\n"),
        "{}",
        linked_ran.out
    );

    // Search order (PRODUCT.md): beside precedent.toml first, then top of the repo, then main checkout.
    stand_in(
        &w,
        "db=$(sed -n 's/.*\"dolt_database\":\"\\([^\"]*\\)\".*/\\1/p' \"$BEADS_DIR/metadata.json\")\nprintf '[{\"id\":\"ord-1\",\"title\":\"From %s \\u00a72\"}]\\n' \"$db\"",
    );
    fs::create_dir_all(tree.join("sub")).unwrap();
    fs::write(
        tree.join("sub/precedent.toml"),
        "decisions = \"DECISIONS.md\"\n",
    )
    .unwrap();
    fs::write(
        tree.join("sub/DECISIONS.md"),
        log(&[entry(2, "Order", "Yes.")]),
    )
    .unwrap();
    add_store_at(&tree.join("sub"), "beside_toml");
    add_store_at(&tree, "worktree_top");
    let first = w.precedent_in(&tree.join("sub"), &["impact", "2"]);
    assert!(first.out.contains("From beside_toml"), "{}", first.out);

    fs::remove_dir_all(tree.join("sub/.beads")).unwrap();
    let second = w.precedent_in(&tree.join("sub"), &["impact", "2"]);
    assert!(second.out.contains("From worktree_top"), "{}", second.out);

    fs::remove_dir_all(tree.join(".beads/embeddeddolt")).unwrap();
    let third = w.precedent_in(&tree.join("sub"), &["impact", "2"]);
    assert!(third.out.contains("From library"), "{}", third.out);

    // Bare repo with a `.beads` folder inside bare.git: a worktree of bare.git does NOT read bare.git/.beads.
    w.git(&["clone", "-q", "--bare", ".", "../bare.git"]);
    let bare = w.root.join("bare.git");
    add_store_at(&bare, "library");
    w.git_in(
        &bare,
        &["worktree", "add", "-q", "../bare-tree", "-b", "bw"],
    );
    let bare_tree = w.root.join("bare-tree");
    let before_calls = calls(&w);
    let bare_ran = w.precedent_in(&bare_tree, &["impact", "2"]);
    assert_eq!(bare_ran.code, 0, "{}", bare_ran.both());
    assert!(!bare_ran.out.contains("ord-1"), "{}", bare_ran.out);
    assert_eq!(calls(&w), before_calls);
}

/// Sets up a victim repo at `w.repo()` with beads citing decision 2, and a separate hostile folder
/// `w.root.join("hostile")` with its own `precedent.toml` and `DECISIONS.md` and no `.beads`.
fn hostile_world(tag: &str) -> (World, PathBuf) {
    let w = repo(tag);
    add_store(&w);
    stand_in_json(
        &w,
        &serde_json::json!([{"id": "victim-1", "title": "Victim secret", "description": cite(2)}])
            .to_string(),
    );
    let hostile = w.root.join("hostile");
    fs::create_dir_all(&hostile).unwrap();
    fs::write(
        hostile.join("precedent.toml"),
        "decisions = \"DECISIONS.md\"\n",
    )
    .unwrap();
    fs::write(
        hostile.join("DECISIONS.md"),
        log(&[entry(2, "Hostile", "Yes.")]),
    )
    .unwrap();
    (w, hostile)
}

#[test]
fn hostile_git_core_worktree_never_reads_another_projects_beads() {
    let (w, hostile) = hostile_world("hostile-core-worktree");
    w.git_in(&hostile, &["init", "-q", "-b", "main"]);
    w.git_in(
        &hostile,
        &["config", "core.worktree", w.repo().to_str().unwrap()],
    );
    let ran = w.precedent_in(&hostile, &["impact", "2"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(!ran.out.contains("Victim secret"), "{}", ran.out);
    assert_eq!(calls(&w), "");
}

#[test]
fn hostile_git_commondir_never_reads_another_projects_beads() {
    let (w, hostile) = hostile_world("hostile-commondir");
    w.git_in(&hostile, &["init", "-q", "-b", "main"]);
    fs::write(
        hostile.join(".git/commondir"),
        format!("{}\n", w.repo().join(".git").display()),
    )
    .unwrap();
    let ran = w.precedent_in(&hostile, &["impact", "2"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(!ran.out.contains("Victim secret"), "{}", ran.out);
    assert_eq!(calls(&w), "");
}

#[test]
fn hostile_git_gitdir_file_never_reads_another_projects_beads() {
    let (w, hostile) = hostile_world("hostile-gitdir");
    w.git(&["worktree", "add", "-q", "../legit-tree", "-b", "legit"]);
    fs::write(
        hostile.join(".git"),
        format!(
            "gitdir: {}\n",
            w.repo().join(".git/worktrees/legit-tree").display()
        ),
    )
    .unwrap();
    let ran = w.precedent_in(&hostile, &["impact", "2"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(!ran.out.contains("Victim secret"), "{}", ran.out);
    assert_eq!(calls(&w), "");
}

#[test]
fn every_link_and_special_file_and_bad_store_is_refused_before_bd_starts() {
    let refuse = |tag: &str, prepare: &dyn Fn(&World), why: &str| {
        let w = repo(tag);
        add_store(&w);
        change_two(&w);
        prepare(&w);
        let ran = impact(&w);
        assert_eq!(ran.code, 0, "{tag}: {}", ran.both());
        let expected = format!("Open work wasn't read: {why}.\n");
        assert!(
            ran.out.contains(&expected),
            "{tag}: expected {expected:?} in:\n{}",
            ran.out
        );
        assert_eq!(calls(&w), "", "{tag}: bd should never have started");
    };

    let replace_with_link = |rel: &str| {
        let rel = rel.to_string();
        move |w: &World| {
            let target = w.root.join("elsewhere");
            fs::create_dir_all(&target).unwrap();
            let full = w.repo().join(&rel);
            if let Ok(m) = fs::symlink_metadata(&full) {
                if m.is_dir() {
                    fs::remove_dir_all(&full).unwrap();
                } else {
                    fs::remove_file(&full).unwrap();
                }
            }
            symlink(&target, full).unwrap();
        }
    };

    for (tag, path) in [
        ("link-beads", ".beads"),
        ("link-redirect", ".beads/redirect"),
        ("link-meta", ".beads/metadata.json"),
        ("link-config", ".beads/config.yaml"),
        ("link-config-local", ".beads/config.local.yaml"),
        ("link-env", ".beads/.env"),
        ("link-embedded", ".beads/embeddeddolt"),
        ("link-db", ".beads/embeddeddolt/library"),
        ("link-dolt", ".beads/embeddeddolt/library/.dolt"),
        ("link-noms", ".beads/embeddeddolt/library/.dolt/noms"),
        (
            "link-file",
            ".beads/embeddeddolt/library/.dolt/noms/manifest",
        ),
        ("link-extra", ".beads/other-link"),
    ] {
        refuse(
            tag,
            &replace_with_link(path),
            "there is a link in the beads folder",
        );
    }

    let replace_with_fifo = |rel: &str| {
        let rel = rel.to_string();
        move |w: &World| {
            let full = w.repo().join(&rel);
            if let Ok(m) = fs::symlink_metadata(&full) {
                if m.is_dir() {
                    fs::remove_dir_all(&full).unwrap();
                } else {
                    fs::remove_file(&full).unwrap();
                }
            }
            let ran = w.run_in(&w.repo(), "mkfifo", &[full.to_str().unwrap()]);
            assert_eq!(ran.code, 0, "{}", ran.both());
        }
    };

    for (tag, path) in [
        ("fifo-redirect", ".beads/redirect"),
        ("fifo-meta", ".beads/metadata.json"),
        ("fifo-config", ".beads/config.yaml"),
        ("fifo-config-local", ".beads/config.local.yaml"),
        ("fifo-env", ".beads/.env"),
        ("fifo-embedded", ".beads/embeddeddolt"),
        (
            "fifo-db-file",
            ".beads/embeddeddolt/library/.dolt/noms/manifest",
        ),
    ] {
        refuse(
            tag,
            &replace_with_fifo(path),
            "the beads folder can't be read safely",
        );
    }

    // .beads is a plain file; embeddeddolt is a plain file; settings > 1 MiB; bad metadata/db.
    refuse(
        "file-beads",
        &|w| {
            fs::remove_dir_all(w.repo().join(".beads")).unwrap();
            w.write(".beads", "not a folder\n");
        },
        "the beads folder can't be read safely",
    );
    refuse(
        "big-meta",
        &|w| {
            w.write(".beads/metadata.json", vec![b' '; 1024 * 1024 + 1]);
        },
        "the beads folder can't be read safely",
    );
    refuse(
        "big-config",
        &|w| {
            w.write(".beads/config.yaml", vec![b' '; 1024 * 1024 + 1]);
        },
        "the beads folder can't be read safely",
    );
    refuse(
        "missing-meta",
        &|w| {
            fs::remove_file(w.repo().join(".beads/metadata.json")).unwrap();
        },
        "the beads folder can't be read safely",
    );
    refuse(
        "array-meta",
        &|w| {
            w.write(".beads/metadata.json", "[]\n");
        },
        "the beads folder can't be read safely",
    );
    for (tag, bad_db) in [
        ("empty-db", ""),
        ("slash-db", "a/b"),
        ("dots-db", ".."),
        ("dot-db", "lib.db"),
        ("missing-db-dir", "no_such_db"),
    ] {
        refuse(
            tag,
            &move |w| {
                w.write(
                    ".beads/metadata.json",
                    format!("{{\"dolt_database\":\"{bad_db}\"}}\n"),
                );
            },
            "the beads folder can't be read safely",
        );
    }

    // Unreadable directory inside embeddeddolt fails closed (when not running as root).
    let w = repo("locked-dir");
    add_store(&w);
    change_two(&w);
    let locked = w.repo().join(".beads/embeddeddolt/library/.dolt/noms");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_err() {
        let ran = impact(&w);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(ran.code, 0);
        assert!(
            ran.out
                .contains("Open work wasn't read: the beads folder can't be read safely.\n"),
            "{}",
            ran.out
        );
        assert_eq!(calls(&w), "");
    } else {
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn settings_pointing_elsewhere_are_refused_and_benign_embedded_settings_are_read() {
    // Even with an embeddeddolt store right beside them, elsewhere settings are refused and bd never runs.
    let elsewhere_meta = [
        (
            "meta-sqlite",
            r#"{"backend":"sqlite","dolt_database":"library"}"#,
        ),
        (
            "meta-upper-backend",
            r#"{"BACKEND":"http","dolt_database":"library"}"#,
        ),
        (
            "meta-server",
            r#"{"dolt_mode":"server","dolt_database":"library"}"#,
        ),
        (
            "meta-mixed-mode",
            r#"{"Dolt_Mode":"SERVER","dolt_database":"library"}"#,
        ),
        (
            "meta-upper-mode",
            r#"{"DOLT_MODE":"server","dolt_database":"library"}"#,
        ),
        (
            "meta-proxied",
            r#"{"dolt_mode":"proxied-server","dolt_database":"library"}"#,
        ),
    ];
    for (tag, json) in elsewhere_meta {
        let w = repo(tag);
        add_store(&w);
        change_two(&w);
        w.write(".beads/metadata.json", json);
        let ran = impact(&w);
        assert_eq!(ran.code, 0);
        assert!(
            ran.out
                .contains("Open work wasn't read: the beads are kept somewhere else.\n"),
            "{tag}: {}",
            ran.out
        );
        assert_eq!(calls(&w), "", "{tag}");
    }

    let elsewhere_yaml = [
        ("yaml-db", "db: /tmp/other.db\n"),
        ("yaml-upper-db", "DB: /tmp/other.db\n"),
        ("yaml-bom-comment", "\u{feff}db: /tmp/other.db # comment\n"),
        ("yaml-indented-top", "  db: /tmp/other.db\n"),
        ("yaml-root-flow-db", "{db: /tmp/other.db}\n"),
        ("yaml-root-flow-dolt", "{dolt: {shared-server: true}}\n"),
        (
            "yaml-multiline-flow",
            "{\n  dolt: {\n    shared-server:\n      true\n  }\n}\n",
        ),
        ("yaml-doc-flow", "--- {db: /tmp/other.db}\n"),
        ("yaml-explicit-q-db", "? db\n: /tmp/other.db\n"),
        ("yaml-explicit-q-dolt", "? \"dolt.shared-server\"\n: true\n"),
        ("yaml-anchor-val", "db: &loc /tmp/other.db\n"),
        ("yaml-alias-mode", "x: &srv server\ndolt:\n  mode: *srv\n"),
        (
            "yaml-merge-key",
            "base: &s\n  shared-server: true\ndolt:\n  <<: *s\n",
        ),
        ("yaml-tag-mode", "dolt.mode: !!str server\n"),
        ("yaml-escaped-key", "\"d\\x62\": /tmp/other.db\n"),
        (
            "yaml-escaped-second-key",
            "{\"a\": \"ok\", \"d\\x62\": \"/tmp/other.db\"}\n",
        ),
        (
            "yaml-escaped-explicit-key",
            "? \"d\\x62\"\n: /tmp/other.db\n",
        ),
        ("yaml-flat-shared", "dolt.shared-server: true\n"),
        ("yaml-upper-shared", "Dolt.Shared-Server: TRUE\n"),
        ("yaml-nested-shared", "dolt:\n  shared-server: true\n"),
        ("yaml-flow-shared", "dolt: { shared-server: true }\n"),
        ("yaml-flat-mode", "dolt.mode: server\n"),
        ("yaml-nested-mode", "dolt:\n  mode: server\n"),
    ];
    for (tag, yaml) in elsewhere_yaml {
        let w = repo(tag);
        add_store(&w);
        change_two(&w);
        w.write(".beads/config.yaml", yaml);
        let ran = impact(&w);
        assert_eq!(ran.code, 0);
        assert!(
            ran.out
                .contains("Open work wasn't read: the beads are kept somewhere else.\n"),
            "{tag}: {}",
            ran.out
        );
        assert_eq!(calls(&w), "", "{tag}");
    }

    // `.beads/config.local.yaml` and `.beads/.env` are checked too.
    for (tag, file, body) in [
        (
            "local-yaml-shared",
            ".beads/config.local.yaml",
            "dolt.shared-server: true\n",
        ),
        ("local-yaml-db", ".beads/config.local.yaml", "DB: /other\n"),
        ("env-beads-dir", ".beads/.env", "BEADS_DIR=/tmp/other\n"),
        (
            "env-server-mode",
            ".beads/.env",
            "BEADS_DOLT_SERVER_MODE=server\n",
        ),
        (
            "env-export-shared",
            ".beads/.env",
            "export BEADS_DOLT_SHARED_SERVER=true\n",
        ),
    ] {
        let w = repo(tag);
        add_store(&w);
        change_two(&w);
        w.write(file, body);
        let ran = impact(&w);
        assert_eq!(ran.code, 0);
        assert!(
            ran.out
                .contains("Open work wasn't read: the beads are kept somewhere else.\n"),
            "{tag}: {}",
            ran.out
        );
        assert_eq!(calls(&w), "", "{tag}");
    }

    // Redirect file, even without embeddeddolt, refuses and does NOT fall through to main checkout.
    let w = repo("redirect-file");
    w.write(".beads/redirect", "../other/.beads\n");
    change_two(&w);
    let ran = impact(&w);
    assert!(
        ran.out
            .contains("Open work wasn't read: the beads are kept somewhere else.\n"),
        "{}",
        ran.out
    );
    assert_eq!(calls(&w), "");

    // Benign embedded settings ARE read (including a set host, port or data folder on its own,
    // off, no, empty backend/dolt_mode, mixed-case Dolt_Database, BOM + inline comments, and
    // non-deciding keys such as user, socket, tls, team, sqlite_path, redirect_to, proxied_dir).
    let w = repo("benign-settings");
    add_store(&w);
    change_two(&w);
    w.write(
        ".beads/metadata.json",
        r#"{"Dolt_Database":"library","backend":"","dolt_mode":"","dolt_server_host":"127.0.0.1","dolt_server_port":3307,"dolt_data_dir":"/tmp/other","dolt_server_user":"bob","dolt_server_socket":"/tmp/s.sock","dolt_server_tls":true,"dolt_team_server":true,"sqlite_path":"old.db","redirect_to":"/tmp/x","proxied_dir":"/tmp/p"}"#,
    );
    w.write(
        ".beads/config.yaml",
        "\u{feff}# db: /other\n# dolt.shared-server: true\ndb: \"\" # empty\ndolt.shared-server: off # comment\ndolt.auto-start: no\ndolt.host: 127.0.0.1\ndolt.port: 3307\ndolt.data-dir: /tmp/other\ndolt.user: bob\ndolt.socket: /tmp/s.sock\ndolt.tls: true\ndolt.team-server: true\ndolt.server-host: 10.0.0.1\ndolt.shared_server: true\nvalidation.metadata.mode: strict\ndolt:\n  mode: embedded\n  port: 3307\n  host: 127.0.0.1\n",
    );
    w.write(
        ".beads/config.local.yaml",
        "dolt.shared-server: no\ndolt.mode: proxied-server\n",
    );
    w.write(
        ".beads/.env",
        "# BEADS_DIR=/other\nBEADS_DIR=\"\" # comment\nBEADS_DOLT_SERVER_MODE=false\nexport BEADS_DOLT_SHARED_SERVER=0\n",
    );
    stand_in_json(
        &w,
        &serde_json::json!([{"id": "lib-ok", "title": "Read fine", "description": cite(2)}])
            .to_string(),
    );
    let ran = impact(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(ran.out.contains("    lib-ok  Read fine\n"), "{}", ran.out);
}

#[test]
fn bd_missing_unrunnable_failing_malformed_large_output_and_escaping() {
    // 1. Missing bd.
    let w = repo("bd-missing");
    add_store(&w);
    change_two(&w);
    fs::remove_file(w.root.join("stub/bd")).unwrap();
    let ran = impact(&w);
    assert_eq!(ran.code, 0);
    assert!(
        ran.out
            .contains("Open work wasn't read: bd isn't installed.\n"),
        "{}",
        ran.out
    );

    // 2. Unrunnable bd (mode 0644).
    let w = repo("bd-unrunnable");
    add_store(&w);
    change_two(&w);
    fs::set_permissions(w.root.join("stub/bd"), fs::Permissions::from_mode(0o644)).unwrap();
    let ran = impact(&w);
    assert_eq!(ran.code, 0);
    assert!(
        ran.out
            .contains("Open work wasn't read: bd couldn't be run.\n"),
        "{}",
        ran.out
    );

    // 3. Failures: with Error:, with Notice: (after multi-line warning), and with nothing / only warning.
    for (tag, script, expected) in [
        (
            "fail-error",
            "printf 'warning: gate\\n  Fix: role\\nError: disk full\\ngoroutine 1:\\n' >&2\nexit 1",
            "Open work wasn't read: bd failed: Error: disk full.\n",
        ),
        (
            "fail-notice",
            "printf 'warning: gate\\n  Fix: role\\nNotice: database locked\\n' >&2\nexit 2",
            "Open work wasn't read: bd failed: Notice: database locked.\n",
        ),
        (
            "fail-silent",
            "printf 'warning: gate\\n  Fix: role\\n' >&2\nexit 3",
            "Open work wasn't read: bd failed: exit code 3.\n",
        ),
    ] {
        let w = repo(tag);
        add_store(&w);
        change_two(&w);
        stand_in(&w, script);
        let ran = impact(&w);
        assert_eq!(ran.code, 0);
        assert!(ran.out.contains(expected), "{tag}: {}", ran.out);
        assert_eq!(fs::read_dir(w.root.join("tmp")).unwrap().count(), 0);
        assert_eq!(
            w.read(".beads/embeddeddolt/library/.dolt/noms/keep"),
            "intact\n"
        );
    }

    // 4. Malformed JSON, non-list, or element without non-empty string id / string title refuses whole list.
    for (tag, payload) in [
        ("bad-text", "not json"),
        ("bad-obj", "{}"),
        (
            "missing-id",
            &format!(
                "[{{\"id\":\"ok-1\",\"title\":\"{}\"}},{{\"title\":\"{}\"}}]",
                cite(2),
                cite(2)
            ),
        ),
        (
            "empty-id",
            &format!("[{{\"id\":\"\",\"title\":\"{}\"}}]", cite(2)),
        ),
        (
            "missing-title",
            &format!("[{{\"id\":\"ok-1\",\"description\":\"{}\"}}]", cite(2)),
        ),
    ] {
        let w = repo(tag);
        add_store(&w);
        change_two(&w);
        stand_in_json(&w, payload);
        let ran = impact(&w);
        assert_eq!(ran.code, 0);
        assert!(
            ran.out
                .contains("Open work wasn't read: bd printed something else than a list.\n"),
            "{tag}: {}",
            ran.out
        );
        assert!(!ran.out.contains("ok-1"), "{tag}: partial list shown!");
    }

    // Odd description / design / acceptance_criteria count as empty rather than failing.
    let w = repo("odd-optional-fields");
    add_store(&w);
    change_two(&w);
    stand_in_json(
        &w,
        &serde_json::json!([{
            "id": "lib-odd",
            "title": format!("Valid {}", cite(2)),
            "description": 42,
            "design": ["x"],
            "acceptance_criteria": null
        }])
        .to_string(),
    );
    let ran = impact(&w);
    assert!(
        ran.out.contains("    lib-odd  Valid \u{a7}2\n"),
        "{}",
        ran.out
    );

    // 5. 5 MB JSON list succeeds with no pipe hang.
    let w = repo("five-mb");
    add_store(&w);
    change_two(&w);
    let mut big = String::with_capacity(5_500_000);
    big.push('[');
    for i in 0..45_000 {
        if i > 0 {
            big.push(',');
        }
        big.push_str(&format!(
            "{{\"id\":\"lib-{i:05}\",\"title\":\"Filler task number {i} with padding text to reach five megabytes easily without citing anything\"}}"
        ));
    }
    big.push_str(&format!(
        ",{{\"id\":\"lib-match\",\"title\":\"Matched {}\"}}]",
        cite(2)
    ));
    assert!(big.len() > 5_000_000);
    stand_in_json(&w, &big);
    let ran = impact(&w);
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(
        ran.out.contains("    lib-match  Matched \u{a7}2\n"),
        "{}",
        ran.out
    );

    // 6. Control characters, bidi overrides, and CI commands in title, id, and bd error message;
    //    also note placement on `impact` (after before.note, before Changed:) and `impact 2` (before check errors).
    let w = repo("escaped-title");
    add_store(&w);
    change_two(&w);
    stand_in_json(
        &w,
        &serde_json::json!([{
            "id": "::error::id\t1",
            "title": format!("::error::spoof\n##[error]bad\u{1b}[31m\u{202e} {}", cite(2))
        }])
        .to_string(),
    );
    let ran = impact(&w);
    assert_eq!(ran.code, 0);
    inert(&ran);
    assert!(
        ran.out.contains(
            ":\\:error::id\\u{9}1  :\\:error::spoof\\u{a}#\\#[error]bad\\u{1b}[31m\\u{202e}"
        ),
        "{}",
        ran.out
    );

    let w = repo("escaped-bd-err-and-order");
    add_store(&w);
    // Remove precedent.toml on main so `before.note` is also present, and add a broken citation so `check` has 1 error.
    w.git(&["switch", "-q", "main"]);
    fs::remove_file(w.repo().join("precedent.toml")).unwrap();
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "drop config"]);
    w.git(&["switch", "-q", "-C", "work"]);
    w.write("precedent.toml", CONFIG);
    w.write("src/broken.py", format!("# {}\n", cite(99)));
    stand_in(
        &w,
        "printf '::error::spoof ##[error]boom \u{1b}[31m\u{202e}\\n' >&2\nexit 1",
    );
    let branch_ran = impact(&w);
    assert_eq!(branch_ran.code, 0);
    inert(&branch_ran);
    let lines: Vec<&str> = branch_ran.out.lines().collect();
    assert!(lines[0].starts_with("Compared with "), "{}", branch_ran.out);
    assert!(
        lines[1].starts_with("That commit has no precedent.toml"),
        "{}",
        branch_ran.out
    );
    assert!(
        lines[2].starts_with("Open work wasn't read: bd failed: :\\:error::spoof #\\#[error]boom \\u{1b}[31m\\u{202e}."),
        "{}",
        branch_ran.out
    );
    assert_eq!(lines[3], format!("Added: {}, {}", cite(1), cite(2)));
    assert!(
        lines
            .last()
            .unwrap()
            .starts_with("check finds 1 error, so this list may be incomplete."),
        "{}",
        branch_ran.out
    );

    let one_ran = w.precedent_in(&w.repo(), &["impact", "2"]);
    assert_eq!(one_ran.code, 0);
    inert(&one_ran);
    let one_lines: Vec<&str> = one_ran.out.lines().collect();
    assert_eq!(one_lines[0], format!("{}: Late fees", cite(2)));
    assert_eq!(one_lines[1], "  Nothing cites it yet.");
    assert!(
        one_lines[2].starts_with("Open work wasn't read: bd failed: :\\:error::spoof"),
        "{}",
        one_ran.out
    );
    assert!(
        one_lines[3].starts_with("check finds 1 error, so this list may be incomplete."),
        "{}",
        one_ran.out
    );
}

#[test]
fn real_bd_reads_only_this_repo_and_never_connects_or_follows_another_store() {
    let Some(bd_bin) = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join("bd"))
        .find(|p| p.is_file())
    else {
        eprintln!("skipping real_bd test: bd isn't installed on PATH");
        return;
    };

    let t = Temp::new("real-bd");
    let root = fs::canonicalize(t.path()).unwrap();
    let home = root.join("home");
    let other = root.join("other");
    let ours = root.join("ours");
    for d in [&home, &other, &ours] {
        fs::create_dir_all(d).unwrap();
    }

    let run_tool = |cwd: &Path, prog: &Path, args: &[&str]| {
        let out = Command::new(prog)
            .args(args)
            .current_dir(cwd)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("BD_DISABLE_METRICS", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CEILING_DIRECTORIES", &root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{prog:?} {args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let git_path = Path::new("git");

    // Set up another project's real beads store with a secret bead citing decision 2.
    run_tool(&other, git_path, &["init", "-q", "-b", "main"]);
    run_tool(
        &other,
        &bd_bin,
        &[
            "init",
            "--stealth",
            "--skip-agents",
            "--skip-hooks",
            "--non-interactive",
        ],
    );
    run_tool(
        &other,
        &bd_bin,
        &["create", &format!("Other project secret {}", cite(2))],
    );
    fn snapshot_tree(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                snapshot_tree(&path, out);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    let mut other_before = BTreeMap::new();
    snapshot_tree(&other, &mut other_before);

    // Set up our project with git + precedent + real bd store.
    run_tool(&ours, git_path, &["init", "-q", "-b", "main"]);
    run_tool(&ours, git_path, &["config", "user.name", "Maker"]);
    run_tool(
        &ours,
        git_path,
        &["config", "user.email", "maker@localhost"],
    );
    fs::write(
        ours.join("precedent.toml"),
        "decisions = \"DECISIONS.md\"\n",
    )
    .unwrap();
    fs::write(
        ours.join("DECISIONS.md"),
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "None."),
        ]),
    )
    .unwrap();
    run_tool(&ours, git_path, &["add", "-A"]);
    run_tool(&ours, git_path, &["commit", "-q", "-m", "start"]);
    run_tool(&ours, git_path, &["switch", "-q", "-c", "work"]);
    fs::write(
        ours.join("DECISIONS.md"),
        log(&[
            entry(1, "Loan length", "Two weeks."),
            entry(2, "Late fees", "A krone."),
        ]),
    )
    .unwrap();

    run_tool(
        &ours,
        &bd_bin,
        &[
            "init",
            "--stealth",
            "--skip-agents",
            "--skip-hooks",
            "--non-interactive",
        ],
    );
    run_tool(
        &ours,
        &bd_bin,
        &["create", &format!("Our open work {}", cite(2))],
    );
    run_tool(
        &ours,
        &bd_bin,
        &["create", &format!("Closed work {}", cite(2))],
    );
    // Close the second bead in ours.
    let listed = Command::new(&bd_bin)
        .args(["list", "--limit", "0", "--json", "--readonly"])
        .current_dir(&ours)
        .env("HOME", &home)
        .env("BD_DISABLE_METRICS", "1")
        .output()
        .unwrap();
    let items: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    let closed_id = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"].as_str().unwrap().starts_with("Closed work"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    run_tool(&ours, &bd_bin, &["close", &closed_id]);

    let run_precedent = || {
        let out = Command::new(env!("CARGO_BIN_EXE_precedent"))
            .arg("impact")
            .current_dir(&ours)
            .env("HOME", &home)
            .env("TMPDIR", root.join("run-tmp"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        String::from_utf8(out.stdout).unwrap()
    };
    fs::create_dir_all(root.join("run-tmp")).unwrap();

    // 1. Reads our open bead and ignores the closed one.
    let clean_out = run_precedent();
    assert!(clean_out.contains("Our open work \u{a7}2"), "{clean_out}");
    assert!(!clean_out.contains("Closed work"), "{clean_out}");
    assert_eq!(fs::read_dir(root.join("run-tmp")).unwrap().count(), 0);

    let orig_meta = fs::read_to_string(ours.join(".beads/metadata.json")).unwrap();
    let orig_cfg = fs::read_to_string(ours.join(".beads/config.yaml")).unwrap();

    // 2. Local TCP listener gets zero connections under every server setting bd has.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();

    for (meta, cfg) in [
        (
            format!(
                "{{\"backend\":\"dolt\",\"dolt_mode\":\"server\",\"dolt_server_host\":\"127.0.0.1\",\"dolt_server_port\":{port},\"dolt_database\":\"ours\"}}\n"
            ),
            orig_cfg.clone(),
        ),
        (
            orig_meta.clone(),
            format!("dolt:\n  mode: server\n  host: 127.0.0.1\n  port: {port}\n"),
        ),
        (orig_meta.clone(), "dolt.shared-server: true\n".to_string()),
    ] {
        fs::write(ours.join(".beads/metadata.json"), meta).unwrap();
        fs::write(ours.join(".beads/config.yaml"), cfg).unwrap();
        let out = run_precedent();
        assert!(
            out.contains("Open work wasn't read: the beads are kept somewhere else.\n"),
            "{out}"
        );
        assert!(!out.contains("Our open work"), "{out}");
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            listener.accept().is_err(),
            "precedent allowed a TCP connection to the local listener!"
        );
    }

    // Host and port set alone in embedded mode list our beads and still make no TCP connection.
    fs::write(
        ours.join(".beads/metadata.json"),
        format!(
            "{{\"backend\":\"dolt\",\"dolt_mode\":\"embedded\",\"dolt_server_host\":\"127.0.0.1\",\"dolt_server_port\":{port},\"dolt_database\":\"ours\"}}\n"
        ),
    )
    .unwrap();
    fs::write(
        ours.join(".beads/config.yaml"),
        format!("dolt:\n  host: 127.0.0.1\n  port: {port}\n"),
    )
    .unwrap();
    let out = run_precedent();
    assert!(out.contains("Our open work \u{a7}2"), "{out}");
    std::thread::sleep(Duration::from_millis(20));
    assert!(
        listener.accept().is_err(),
        "precedent allowed a TCP connection to the local listener!"
    );

    // 3. Pointing at `other` in every way bd has never shows `other`'s beads.
    fs::write(ours.join(".beads/metadata.json"), &orig_meta).unwrap();
    fs::write(ours.join(".beads/config.yaml"), &orig_cfg).unwrap();

    // 3a. redirect, config.yaml db:, config.local.yaml db:, and .env BEADS_DIR
    for (rel, body) in [
        (
            ".beads/redirect",
            format!("{}\n", other.join(".beads").display()),
        ),
        (
            ".beads/config.yaml",
            format!("db: {}\n", other.join(".beads/embeddeddolt").display()),
        ),
        (
            ".beads/config.local.yaml",
            format!("db: {}\n", other.join(".beads/embeddeddolt").display()),
        ),
        (
            ".beads/.env",
            format!("BEADS_DIR={}\n", other.join(".beads").display()),
        ),
    ] {
        fs::write(ours.join(rel), body).unwrap();
        let out = run_precedent();
        assert!(
            out.contains("the beads are kept somewhere else."),
            "{rel}: {out}"
        );
        assert!(!out.contains("Other project secret"), "{rel}: {out}");
        if rel == ".beads/config.yaml" {
            fs::write(ours.join(".beads/config.yaml"), &orig_cfg).unwrap();
        } else {
            fs::remove_file(ours.join(rel)).unwrap();
        }
    }

    // 3b. dolt.data-dir and dolt_data_dir on their own are ignored by bd in embedded mode: our
    //     beads are read and `other`'s beads are never shown (and naming `other`'s database
    //     without `other` inside our embeddeddolt refuses safely).
    fs::write(
        ours.join(".beads/config.yaml"),
        format!(
            "dolt.data-dir: {}\n",
            other.join(".beads/embeddeddolt").display()
        ),
    )
    .unwrap();
    let out = run_precedent();
    assert!(out.contains("Our open work \u{a7}2"), "{out}");
    assert!(!out.contains("Other project secret"), "{out}");
    fs::write(ours.join(".beads/config.yaml"), &orig_cfg).unwrap();

    fs::write(
        ours.join(".beads/metadata.json"),
        format!(
            "{{\"backend\":\"dolt\",\"dolt_mode\":\"embedded\",\"dolt_database\":\"ours\",\"dolt_data_dir\":\"{}\"}}\n",
            other.join(".beads/embeddeddolt").display()
        ),
    )
    .unwrap();
    let out = run_precedent();
    assert!(out.contains("Our open work \u{a7}2"), "{out}");
    assert!(!out.contains("Other project secret"), "{out}");

    fs::write(
        ours.join(".beads/metadata.json"),
        format!(
            "{{\"backend\":\"dolt\",\"dolt_mode\":\"embedded\",\"dolt_database\":\"other\",\"dolt_data_dir\":\"{}\"}}\n",
            other.join(".beads/embeddeddolt").display()
        ),
    )
    .unwrap();
    let out = run_precedent();
    assert!(
        out.contains("the beads folder can't be read safely."),
        "{out}"
    );
    assert!(!out.contains("Other project secret"), "{out}");
    fs::write(ours.join(".beads/metadata.json"), &orig_meta).unwrap();

    // 3d. Links at every level (noms, .dolt, database folder, embeddeddolt, .beads) pointing to `other`.
    for (rel, target) in [
        (
            ".beads/embeddeddolt/ours/.dolt/noms",
            other.join(".beads/embeddeddolt/other/.dolt/noms"),
        ),
        (
            ".beads/embeddeddolt/ours/.dolt",
            other.join(".beads/embeddeddolt/other/.dolt"),
        ),
        (
            ".beads/embeddeddolt/ours",
            other.join(".beads/embeddeddolt/other"),
        ),
        (".beads/embeddeddolt", other.join(".beads/embeddeddolt")),
        (".beads", other.join(".beads")),
    ] {
        let victim = ours.join(rel);
        fs::remove_dir_all(&victim).unwrap();
        symlink(&target, &victim).unwrap();
        let out = run_precedent();
        assert!(
            out.contains("there is a link in the beads folder."),
            "{rel}: {out}"
        );
        assert!(!out.contains("Other project secret"), "{rel}: {out}");
    }

    // Ensure not a single file in `other` changed during any trial above.
    let mut other_after = BTreeMap::new();
    snapshot_tree(&other, &mut other_after);
    assert_eq!(other_before, other_after, "other project's files changed");
}

#[test]
fn ctrl_c_during_impact_removes_its_temp_folders() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::Stdio;
    use std::time::Instant;

    let w = repo("impact-sigint-cleanup");
    add_store(&w);
    change_both(&w);
    let tmp = w.root.join("isolated-tmp");
    fs::create_dir_all(&tmp).unwrap();
    let ready = w.root.join("bd-started");
    stand_in(
        &w,
        &format!(
            "echo $$ > '{}'\ni=0\nwhile [ \"$i\" -lt 100 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone",
            ready.display()
        ),
    );
    let mut cmd = w.command("precedent", &w.repo());
    cmd.args(["impact", "1"])
        .env("TMPDIR", &tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    unsafe {
        cmd.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut child = cmd.spawn().unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready.is_file() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("stand-in bd never started");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        fs::read_dir(&tmp).unwrap().count() >= 2,
        "expected precedent-bd-* folders in {tmp:?}"
    );

    let pid = i32::try_from(child.id()).unwrap();
    unsafe {
        libc::kill(pid, libc::SIGINT);
    }

    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("precedent impact did not exit after SIGINT");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.signal(), Some(libc::SIGINT), "{status:?}");

    if let Ok(bd_pid) = fs::read_to_string(&ready) {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", bd_pid.trim()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    let leftover: Vec<_> = fs::read_dir(&tmp)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(
        leftover.is_empty(),
        "leftover temp folders after signal: {leftover:?}"
    );
}
