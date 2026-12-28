//! `init` (§23): what it writes, what it leaves alone, and what the hook it adds does.
//! Every repo here is made up and lives in a temporary folder.

mod common;

use common::world::{Ran, World};
use std::fs;

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

fn check_passes(w: &World) {
    let ran = w.precedent_in(&w.repo(), &["check", "--strict"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
}

fn ok(ran: &Ran) {
    assert_eq!(ran.code, 0, "{}", ran.both());
}

fn says(ran: &Ran, text: &str) {
    assert!(
        ran.out.contains(text),
        "missing {text:?} in:\n{}",
        ran.both()
    );
}

#[test]
fn the_tests_see_no_bd_and_no_settings_from_this_machine() {
    let w = World::new("closed");
    w.git_init();
    let bd = w.run_in(&w.repo(), "sh", &["-c", "command -v bd"]);
    assert_ne!(bd.code, 0, "{}", bd.both());
    let settings = w.git(&["config", "--list", "--show-origin"]);
    let outside: Vec<&str> = settings
        .out
        .lines()
        .filter(|l| !l.starts_with("file:.git/config"))
        .collect();
    assert!(outside.is_empty(), "{outside:?}");
}

// Git would otherwise tidy a repo after a test's own commit, while a test compares `.git`.
#[test]
fn a_new_repo_never_tidies_itself_behind_a_test() {
    let w = World::new("still");
    w.git_init();
    assert_eq!(w.git(&["config", "maintenance.auto"]).out, "false\n");
    assert_eq!(w.git(&["config", "gc.auto"]).out, "0\n");
}

/// A repo with each kind of folder `init` has to tell apart.
fn library(w: &World) {
    w.write("PRODUCT.md", "# Product\n");
    w.write("DECISIONS.md", DECISIONS);
    w.write("rfcs/README.md", "# RFCs\n");
    w.write("src/loans.py", "x = 1\n");
    w.write("scripts/run.sh", "echo\n");
    w.write("latest/notes.py", "x = 2\n");
    w.write("Tests/loans.py", "x = 3\n");
    w.write("docs/guide.md", "Cite like this.\n");
    w.write("examples/a.py", "x = 4\n");
    w.write(".github/workflows/ci.yml", "on: push\n");
    w.write("README.md", "# Library\n");
}

#[test]
fn a_first_run_writes_the_config_from_what_is_there() {
    let w = World::new("first");
    w.git_init();
    library(&w);
    let ran = w.init();
    ok(&ran);
    let expected = "\
Wrote
  ✓ precedent.toml         says what gets checked
      rules      PRODUCT.md
      decisions  DECISIONS.md
      rfcs       rfcs
      code       latest, scripts, src
      tests      Tests
  ✓ .git/hooks/pre-commit  runs precedent check before each commit

Note
  - Left out docs and examples, because their text often shows citations as examples.
  - Left out .github, because hidden folders usually hold settings.
  - Add any of these to precedent.toml if you want them checked.
";
    assert!(ran.out.starts_with(expected), "{}", ran.both());
    says(
        &ran,
        "\nNext\n  1. Read precedent.toml and correct anything it got wrong.\n  2. Run precedent check, here and in CI.\n",
    );
    says(
        &ran,
        "  3. On pull requests in CI, also run precedent impact, with full git history.\n",
    );
    says(
        &ran,
        "     CI needs precedent installed first. The Install part of precedent's README says how.\n",
    );
    let toml = w.read("precedent.toml");
    for line in [
        "rules = \"PRODUCT.md\"",
        "decisions = \"DECISIONS.md\"",
        "rfcs = \"rfcs\"",
        "code = [\"latest\", \"scripts\", \"src\"]",
        "tests = [\"Tests\"]",
        "# ignore = [\"src/vendor\"]",
    ] {
        let at = toml
            .lines()
            .position(|l| l == line)
            .unwrap_or_else(|| panic!("no {line} in:\n{toml}"));
        assert!(
            toml.lines().nth(at - 1).unwrap().starts_with("# "),
            "no comment above {line}:\n{toml}"
        );
    }
    check_passes(&w);
}

// With one folder left out, what to do about it belongs to that item (§27).
#[test]
fn one_folder_left_out_keeps_its_instruction_on_the_same_item() {
    let w = World::new("onefolder");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w.write(".github/ci.yml", "on: push\n");
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "  - Left out .github, because hidden folders usually hold settings.\n    Add it to precedent.toml if you want it checked.\n",
    );
}

// The skill keeps its logs and hand-over page in this one, in any case, so it isn't code.
#[test]
fn the_skills_own_folder_is_left_out_and_named() {
    let w = World::new("skill");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w.write("Precedent/log.md", "notes\n");
    w.write("precedents/a.py", "x = 1\n");
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "  - Left out Precedent, because it holds precedent's own notes, not code.\n    Add it to precedent.toml if you want it checked.\n",
    );
    let toml = w.read("precedent.toml");
    assert!(
        toml.contains("\ncode = [\"precedents\", \"src\"]\n"),
        "{toml}"
    );
}

const TOP_FILES: &str =
    "files at the top aren't listed. code = [\".\"] checks them, the README included\n";
const NO_CODE_YET: &str = "add it to precedent.toml when you have it\n";

// §23: with no code folder, files at the top would otherwise pass `check` unread.
#[test]
fn a_flat_repo_is_told_its_files_at_the_top_are_not_listed() {
    for git in [true, false] {
        let w = World::new(if git { "flat" } else { "flatnogit" });
        if git {
            w.git_init();
        }
        w.write("DECISIONS.md", DECISIONS);
        w.write("app.py", "x = 1\n");
        w.write("test_app.py", "x = 2\n");
        let ran = w.init();
        ok(&ran);
        says(&ran, TOP_FILES);
        assert!(!ran.out.contains(NO_CODE_YET), "{}", ran.both());
        let toml = w.read("precedent.toml");
        assert!(toml.contains("\n# code = [\"src\"]\n"), "{toml}");
        // What the hint says to write works.
        w.write(
            "precedent.toml",
            toml.replace("# code = [\"src\"]", "code = [\".\"]"),
        );
        check_passes(&w);
    }
}

/// A flat repo with one file at the top and, in each of `folders`, a citation of no decision, as an
/// example would have it. Runs what the hint says to write, which has to name `ignored`.
fn the_hint_names_ignore(w: &World, folders: &[&str], ignored: &str) {
    w.git_init();
    w.write("app.py", "x = 1\n");
    for folder in folders {
        w.write(&format!("{folder}/notes.md"), format!("See §{}.\n", 99));
    }
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        &format!("code = [\".\"] checks them, the README included. Add ignore = {ignored} with it"),
    );
    let toml = w.read("precedent.toml");
    assert!(toml.contains("\n# code = [\"src\"]\n"), "{toml}");
    // `code` alone reads the examples too.
    w.write(
        "precedent.toml",
        toml.replace("# code = [\"src\"]", "code = [\".\"]"),
    );
    let alone = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!(alone.code, 1, "{}", alone.both());
    w.write(
        "precedent.toml",
        toml.replace(
            "# code = [\"src\"]",
            &format!("code = [\".\"]\nignore = {ignored}"),
        ),
    );
    check_passes(w);
}

// The list is said once, and what follows it fits one folder or several.
#[test]
fn the_hint_says_each_folder_once() {
    for (folders, end) in [
        (
            &["docs"][..],
            "Add ignore = [\"docs\"] with it, or check reads it too\n",
        ),
        (
            &["docs", "examples"],
            "Add ignore = [\"docs\", \"examples\"] with it, or check reads those too\n",
        ),
    ] {
        let w = World::new("flatonce");
        w.git_init();
        w.write("DECISIONS.md", DECISIONS);
        w.write("app.py", "x = 1\n");
        for folder in folders {
            w.write(&format!("{folder}/notes.md"), "Notes.\n");
        }
        let ran = w.init();
        ok(&ran);
        says(&ran, end);
    }
}

// §23: the hint also names the folders that only show citations or hold precedent's notes.
#[test]
fn the_hint_names_docs_examples_and_precedent_as_they_are_on_disk() {
    let w = World::new("flatfolders");
    w.write("DECISIONS.md", DECISIONS);
    the_hint_names_ignore(
        &w,
        &["Docs", "examples", "precedent"],
        "[\"Docs\", \"examples\", \"precedent\"]",
    );
}

#[test]
fn the_hint_names_only_the_folders_that_are_there() {
    let w = World::new("flatnotes");
    w.write("DECISIONS.md", DECISIONS);
    the_hint_names_ignore(&w, &["precedent"], "[\"precedent\"]");
}

// The records are read by their own paths, so ignoring `docs` doesn't hide them.
#[test]
fn the_hint_names_docs_when_the_records_are_in_it() {
    let w = World::new("flatrecords");
    w.write("docs/PRODUCT.md", "# Product\n");
    w.write("docs/DECISIONS.md", DECISIONS);
    w.write("docs/rfcs/README.md", "# RFCs\n");
    the_hint_names_ignore(&w, &["docs"], "[\"docs\"]");
    let status = w.precedent_in(&w.repo(), &["status"]);
    says(&status, "docs/DECISIONS.md, 1 decision");
}

// Telling someone to ignore a folder and to add it, in one output, would be opposite advice.
#[test]
fn a_folder_the_hint_has_ignored_isnt_also_offered_to_be_checked() {
    let w = World::new("flatadvice");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("app.py", "x = 1\n");
    w.write("docs/notes.md", "Notes.\n");
    w.write("precedent/log.md", "notes\n");
    let ran = w.init();
    ok(&ran);
    says(&ran, "Add ignore = [\"docs\", \"precedent\"] with it");
    says(
        &ran,
        "Left out docs, because its text often shows citations as examples.\n",
    );
    says(
        &ran,
        "Left out precedent, because it holds precedent's own notes, not code.\n",
    );
    assert!(!ran.out.contains("you want"), "{}", ran.both());
}

// `code = ["."]` reads hidden folders, so the note mustn't offer them as something to add.
#[test]
fn a_flat_repo_is_told_that_hidden_folders_are_read_anyway() {
    for hidden in [&[".github"][..], &[".github", ".vscode"]] {
        let w = World::new("flathidden");
        w.git_init();
        w.write("DECISIONS.md", DECISIONS);
        w.write("app.py", "x = 1\n");
        w.write("docs/notes.md", "Notes.\n");
        for folder in hidden {
            w.write(&format!("{folder}/a.yml"), "on: push\n");
        }
        let ran = w.init();
        ok(&ran);
        says(
            &ran,
            "because hidden folders usually hold settings.\n    code = [\".\"] reads hidden folders too, apart from what ignore names.\n",
        );
        assert!(!ran.out.contains("you want"), "{}", ran.both());
    }
}

/// The skill's own files, as an installer would copy them into the folder `at`.
fn install_skill(w: &World, at: &str) {
    for (name, text) in precedent::skill::FILES {
        w.write(&format!("{at}/{name}"), text);
    }
}

const CLAUDE: &str = ".claude/skills/precedent";
const AGENTS: &str = ".agents/skills/precedent";

/// A flat repo with one decision, so the skill's examples cite what isn't there.
fn flat(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("app.py", "x = 1\n");
    w
}

/// Runs what the hint says to write, which has to name `ignored`: `code` alone fails.
fn follow_the_hint(w: &World, ignored: &str) {
    let ran = w.init();
    ok(&ran);
    says(&ran, &format!("Add ignore = {ignored} with it"));
    let toml = w.read("precedent.toml");
    w.write(
        "precedent.toml",
        toml.replace("# code = [\"src\"]", "code = [\".\"]"),
    );
    let alone = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!(alone.code, 1, "{}", alone.both());
    w.write(
        "precedent.toml",
        toml.replace(
            "# code = [\"src\"]",
            &format!("code = [\".\"]\nignore = {ignored}"),
        ),
    );
    check_passes(w);
}

// §23: the skill's examples cite decisions this repo doesn't have.
#[test]
fn the_hint_names_the_skill_installed_in_the_project() {
    let w = flat("oneskill");
    install_skill(&w, CLAUDE);
    follow_the_hint(&w, &format!("[\"{CLAUDE}\"]"));
}

#[test]
fn the_hint_names_each_copy_of_the_skill_after_the_other_folders() {
    let w = flat("twoskills");
    install_skill(&w, CLAUDE);
    install_skill(&w, AGENTS);
    w.write("docs/notes.md", format!("See §{}.\n", 99));
    follow_the_hint(&w, &format!("[\"docs\", \"{AGENTS}\", \"{CLAUDE}\"]"));
}

// A folder that is already named covers what is in it.
#[test]
fn a_copy_inside_a_named_folder_is_not_named_twice() {
    let w = flat("skillindocs");
    install_skill(&w, &format!("docs/{CLAUDE}"));
    follow_the_hint(&w, "[\"docs\"]");
}

/// `init` names nothing to ignore, and `check` passes with `code` alone.
fn no_skill_is_named(w: &World) {
    let ran = w.init();
    ok(&ran);
    says(&ran, TOP_FILES);
    let toml = w.read("precedent.toml");
    w.write(
        "precedent.toml",
        toml.replace("# code = [\"src\"]", "code = [\".\"]"),
    );
    check_passes(w);
}

#[test]
fn a_copy_that_git_ignores_is_not_named() {
    let w = flat("ignoredskill");
    w.write(".gitignore", ".claude\n");
    install_skill(&w, CLAUDE);
    no_skill_is_named(&w);
}

// The folder is reached without a link, and `check` reads what is in it, so it is named.
#[test]
fn a_copy_whose_skill_file_is_a_link_is_named() {
    let w = flat("linkedfile");
    install_skill(&w, CLAUDE);
    let outside = w.root.join("SKILL.md");
    fs::rename(w.repo().join(CLAUDE).join("SKILL.md"), &outside).unwrap();
    std::os::unix::fs::symlink(&outside, w.repo().join(CLAUDE).join("SKILL.md")).unwrap();
    follow_the_hint(&w, &format!("[\"{CLAUDE}\"]"));
}

// An installer may link one agent's folder to another's, and `check` doesn't follow the link.
#[test]
fn a_linked_copy_is_not_named_beside_the_real_one() {
    let w = flat("linkedskill");
    install_skill(&w, AGENTS);
    fs::create_dir_all(w.repo().join(".claude/skills")).unwrap();
    std::os::unix::fs::symlink("../../.agents/skills/precedent", w.repo().join(CLAUDE)).unwrap();
    follow_the_hint(&w, &format!("[\"{AGENTS}\"]"));
}

// Git still lists the files by their old path, which now leads through a link out of the repo.
#[test]
fn a_copy_reached_through_a_link_is_not_named() {
    let w = flat("movedskill");
    install_skill(&w, CLAUDE);
    w.git(&["add", ".claude"]);
    let outside = w.root.join("moved");
    fs::rename(w.repo().join(".claude"), &outside).unwrap();
    std::os::unix::fs::symlink(&outside, w.repo().join(".claude")).unwrap();
    no_skill_is_named(&w);
}

// Only a folder that is the skill: by its name, the folder it is in and the file it holds.
#[test]
fn another_folder_of_the_same_name_is_not_named() {
    let w = flat("lookalike");
    w.write(".tool/precedent/SKILL.md", "Another.\n");
    w.write(".tool/skills/precedent/notes.md", "Notes.\n");
    w.write(".tool/skills/other/SKILL.md", "Another.\n");
    no_skill_is_named(&w);
}

#[test]
fn the_skill_is_found_without_git() {
    let w = World::new("skillnogit");
    w.write("DECISIONS.md", DECISIONS);
    w.write("app.py", "x = 1\n");
    install_skill(&w, CLAUDE);
    follow_the_hint(&w, &format!("[\"{CLAUDE}\"]"));
}

// A folder that a clone wouldn't have can't be listed, or `check` would fail in CI.
#[test]
fn the_hint_names_no_folder_that_git_ignores() {
    let w = World::new("flatignored");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("app.py", "x = 1\n");
    w.write(".gitignore", "examples\n");
    w.write("examples/a.py", "x = 1\n");
    let ran = w.init();
    ok(&ran);
    says(&ran, TOP_FILES);
}

#[test]
fn a_repo_with_a_code_folder_hears_nothing_about_its_files_at_the_top() {
    let w = World::new("topandfolder");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w.write("app.py", "x = 1\n");
    let ran = w.init();
    ok(&ran);
    assert!(!ran.out.contains("files at the top"), "{}", ran.both());
    assert!(!ran.out.contains("a code folder"), "{}", ran.both());
}

// Records, hidden files and what git ignores aren't code waiting to be read.
#[test]
fn records_hidden_and_ignored_files_at_the_top_are_not_counted() {
    let w = World::new("onlyrecords");
    w.git_init();
    w.write("product.md", "# Product\n");
    w.write("DECISIONS.md", DECISIONS);
    w.write(".gitignore", "local.py\n");
    w.write("local.py", "x = 1\n");
    w.write("docs/guide.md", "Read me.\n");
    std::os::unix::fs::symlink("docs", w.repo().join("linked")).unwrap();
    let ran = w.init();
    ok(&ran);
    says(&ran, NO_CODE_YET);
    assert!(!ran.out.contains("files at the top"), "{}", ran.both());
}

#[test]
fn a_new_folder_gets_an_empty_decisions_file_and_is_told_what_is_missing() {
    let w = World::new("new");
    let ran = w.init();
    ok(&ran);
    let expected = "\
Wrote
  ✓ DECISIONS.md    empty, for your decisions
  ✓ precedent.toml  says what gets checked
      decisions  DECISIONS.md

Not found
  - PRODUCT.md      add a rules line to precedent.toml when you have one
  - an rfcs folder  if you add one, list it in precedent.toml
  - a code folder   add it to precedent.toml when you have it

Note
  - This isn't a git repo, so no hook was added. Run git init, then precedent init again, which adds the hook.
";
    assert!(ran.out.starts_with(expected), "{}", ran.both());
    assert!(w.read("DECISIONS.md").starts_with("# Decisions\n"));
    let toml = w.read("precedent.toml");
    assert!(toml.contains("\n# rules = \"PRODUCT.md\"\n"), "{toml}");
    assert!(toml.contains("\n# code = [\"src\"]\n"), "{toml}");
    check_passes(&w);
}

// §23: what the note above says to do.
#[test]
fn git_init_and_a_second_init_add_the_hook() {
    let w = World::new("later");
    ok(&w.init());
    assert!(!w.repo().join(".git").exists());
    w.git_init();
    let ran = w.init();
    ok(&ran);
    says(&ran, ".git/hooks/pre-commit");
    let hook = w.read(".git/hooks/pre-commit");
    assert!(hook.contains("precedent check"), "{hook}");
}

#[test]
fn records_in_docs_are_found_and_the_root_wins() {
    let w = World::new("docs");
    w.git_init();
    w.write("docs/PRODUCT.md", "# Product\n");
    w.write("docs/DECISIONS.md", DECISIONS);
    w.write("docs/rfcs/README.md", "# RFCs\n");
    let ran = w.init();
    ok(&ran);
    let toml = w.read("precedent.toml");
    assert!(toml.contains("rules = \"docs/PRODUCT.md\""), "{toml}");
    assert!(toml.contains("decisions = \"docs/DECISIONS.md\""), "{toml}");
    assert!(toml.contains("rfcs = \"docs/rfcs\""), "{toml}");
    check_passes(&w);

    let w = World::new("both");
    w.git_init();
    w.write("PRODUCT.md", "# Product\n");
    w.write("docs/PRODUCT.md", "# Product\n");
    w.write("DECISIONS.md", DECISIONS);
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "Both PRODUCT.md and docs/PRODUCT.md exist. precedent.toml uses the one at the root.\n",
    );
    assert!(w.read("precedent.toml").contains("rules = \"PRODUCT.md\""));
}

// On a Mac a wrongly cased name would pass here and fail on Linux, so the text itself is checked.
#[test]
fn a_record_is_named_the_way_it_is_on_disk() {
    let w = World::new("case");
    w.git_init();
    w.write("Decisions.md", DECISIONS);
    w.write("Product.md", "# Product\n");
    w.write("RFCs/README.md", "# RFCs\n");
    ok(&w.init());
    let toml = w.read("precedent.toml");
    assert!(toml.contains("decisions = \"Decisions.md\""), "{toml}");
    assert!(toml.contains("rules = \"Product.md\""), "{toml}");
    assert!(toml.contains("rfcs = \"RFCs\""), "{toml}");
    assert!(!toml.contains("code = [\"RFCs\"]"), "{toml}");
}

#[test]
fn what_git_would_not_clone_is_not_listed() {
    let w = World::new("ignored");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w.write("local-notes/a.txt", "mine\n");
    w.write("scratch/a.txt", "mine\n");
    w.write("build/a.txt", "out\n");
    w.write(".gitignore", "build/\n");
    w.write("PRODUCT.md", "# Product\n");
    w.write(".git/info/exclude", "local-notes/\nPRODUCT.md\n");
    fs::write(w.root.join("home/ignore"), "scratch/\n").unwrap();
    let ignore = w.root.join("home/ignore");
    fs::write(
        w.root.join("home/.gitconfig"),
        format!("[core]\n\texcludesFile = {}\n", ignore.display()),
    )
    .unwrap();
    fs::create_dir(w.repo().join("rfcs")).unwrap();
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "git ignores PRODUCT.md, so it was left out of precedent.toml.\n",
    );
    let toml = w.read("precedent.toml");
    assert!(toml.contains("code = [\"src\"]"), "{toml}");
    assert!(toml.contains("\n# rules = "), "{toml}");
    assert!(toml.contains("\n# rfcs = "), "{toml}");

    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "--no-verify", "-m", "start"]);
    w.git(&["clone", "-q", ".", "../clone"]);
    let ran = w.precedent_in(&w.root.join("clone"), &["check", "--strict"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
}

#[test]
fn a_folder_name_with_a_quote_still_loads() {
    let w = World::new("quote");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("it's \"odd\"/a.py", "x = 1\n");
    ok(&w.init());
    check_passes(&w);
}

#[test]
fn an_existing_config_means_nothing_is_guessed_again() {
    let w = World::new("kept");
    w.git_init();
    w.write("src/a.py", "x = 1\n");
    ok(&w.init());
    fs::remove_file(w.repo().join("DECISIONS.md")).unwrap();
    w.write("notes/choices.md", DECISIONS);
    w.write("precedent.toml", "decisions = \"notes/choices.md\"\n");
    w.write("more/a.py", "x = 1\n");
    let before = w.snapshot();
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "precedent.toml is already here, so it was left as it is.\n",
    );
    says(&ran, "Nothing changed.\n");
    assert_eq!(before, w.snapshot());
}

#[test]
fn a_config_that_cannot_be_used_is_reported_and_left() {
    let w = World::new("broken");
    w.git_init();
    w.write("precedent.toml", "decisions = \n");
    let ran = w.init();
    ok(&ran);
    says(&ran, "precedent.toml can't be used");
    says(
        &ran,
        "\nNext\n  1. Fix precedent.toml.\n  2. Run precedent check, here and in CI.\n",
    );
    assert_eq!(w.read("precedent.toml"), "decisions = \n");
    assert!(!w.has("DECISIONS.md"));
}

#[test]
fn a_decisions_file_that_is_not_a_file_stops_before_anything_is_written() {
    let w = World::new("notfile");
    w.git_init();
    fs::create_dir(w.repo().join("decisions.md")).unwrap();
    let before = w.snapshot();
    let ran = w.init();
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert!(ran.err.contains("decisions.md"), "{}", ran.both());
    assert_eq!(before, w.snapshot());
}

#[test]
fn a_file_that_cannot_be_written_is_named_and_exits_2() {
    let w = World::new("readonly");
    let lock = |mode| {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(w.repo(), fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(0o555);
    let ran = w.init();
    lock(0o755);
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert_eq!(
        ran.err,
        "precedent: couldn't write DECISIONS.md: permission denied.\n"
    );
}

#[test]
fn a_config_that_is_a_link_to_nothing_is_said_to_be_one() {
    let w = World::new("deadlink");
    std::os::unix::fs::symlink("nowhere.toml", w.repo().join("precedent.toml")).unwrap();
    let says = format!(
        "precedent.toml in {} is a link to a file that doesn't exist. Point it at a file that does, or remove it and run precedent init.",
        w.repo().display()
    );
    let ran = w.init();
    assert_eq!(ran.code, 0, "{}", ran.both());
    assert!(ran.out.contains(&says), "{}", ran.both());
    let ran = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!((ran.code, ran.err), (2, format!("precedent: {says}\n")));
}

// A clone has neither, so they aren't code, and they are named (§23).
#[test]
fn links_to_folders_and_other_git_repos_are_left_out_and_named() {
    let w = World::new("others");
    w.git_init();
    w.write("src/a.py", "x = 1\n");
    std::os::unix::fs::symlink("src", w.repo().join("linked")).unwrap();
    for name in ["lib", "vendor"] {
        w.write(&format!("{name}/a.py"), "x = 1\n");
        let inner = w.repo().join(name);
        w.git_in(&inner, &["init", "-q", "-b", "work"]);
        w.git_in(&inner, &["add", "-A"]);
        w.git_in(&inner, &["commit", "-q", "-m", "start"]);
    }
    // `lib` is a submodule to git, `vendor` a repo it doesn't track.
    w.git(&["add", "lib"]);
    let ran = w.init();
    assert!(ran.out.contains("      code       src\n"), "{}", ran.both());
    for says in [
        "Left out linked, because it is a link to a folder.\n",
        "Left out lib and vendor, because they are git repos of their own.\n",
    ] {
        assert!(ran.out.contains(says), "missing {says:?}: {}", ran.both());
    }
    assert!(!ran.out.contains("want it checked"), "{}", ran.both());
}

#[test]
fn a_config_that_git_ignores_is_said_to_stay_behind() {
    let w = World::new("ignoredtoml");
    w.git_init();
    w.write(".gitignore", "*.toml\n");
    let ran = w.init();
    assert!(
        ran.out
            .contains("git ignores precedent.toml, so others and CI won't have it.\n"),
        "{}",
        ran.both()
    );
}

#[test]
fn check_without_a_config_points_at_init() {
    let w = World::new("hint");
    let ran = w.precedent_in(&w.repo(), &["check"]);
    assert_eq!(ran.code, 2);
    assert!(
        ran.err
            .contains("Run precedent init to create one, or go to the repo root"),
        "{}",
        ran.err
    );
}

// Tests kept beside the code are listed by the usual names, and the first `check` passes (§23).
#[test]
fn test_files_beside_the_code_are_listed_as_patterns() {
    let w = World::new("beside");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    for file in [
        "src/loans_test.go",
        "src/a/loans.test.ts",
        "web/holds.spec.js",
        "tools/test_fines.py",
        "tools/fines_test.py",
        "tests/test_loans.py",
    ] {
        w.write(file, "x\n");
    }
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "  tests      tests, *_test.go, *.test.*, *.spec.*, test_*.py, *_test.py\n",
    );
    let toml = w.read("precedent.toml");
    assert!(
        toml.contains("\n# Folders with tests, or test file names such as *_test.go. Their citations show which decisions have a test.\ntests = [\"tests\", \"*_test.go\", \"*.test.*\", \"*.spec.*\", \"test_*.py\", \"*_test.py\"]\n"),
        "{toml}"
    );
    check_passes(&w);
}

// A name only counts where `check` would read it, or the first `check` would fail.
#[test]
fn a_test_file_that_check_would_not_read_gives_no_pattern() {
    let w = World::new("unread");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.go", "x\n");
    // In git, though `.gitignore` names it.
    w.write("src/build/a_test.go", "x\n");
    w.write(".gitignore", "build/\n");
    w.git(&["add", "-f", "src/build/a_test.go"]);
    w.write("tests/test_a.py", "x\n");
    // A link to a folder is not followed, so its name is no test file's name.
    std::os::unix::fs::symlink("../tests", w.repo().join("src/b_test.go")).unwrap();
    // Read as an RFC folder, not as code.
    w.write("rfcs/README.md", "# RFCs\n");
    w.write("rfcs/a.spec.md", "notes\n");
    ok(&w.init());
    let toml = w.read("precedent.toml");
    assert!(toml.contains("\ntests = [\"tests\"]\n"), "{toml}");
    check_passes(&w);
}

// What only this clone ignores isn't in the next one, so no pattern may rest on it (§23).
#[test]
fn a_test_file_that_git_ignores_gives_no_pattern() {
    let w = World::new("excluded");
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.go", "x\n");
    w.write("tests/test_a.py", "x\n");
    w.write("src/scratch/a_test.go", "x\n");
    w.write(".git/info/exclude", "scratch/\n");
    ok(&w.init());
    let toml = w.read("precedent.toml");
    assert!(toml.contains("\ntests = [\"tests\"]\n"), "{toml}");
    // As a fresh clone would see it.
    fs::remove_dir_all(w.repo().join("src/scratch")).unwrap();
    check_passes(&w);
}

/// What `init` says about a folder that looks like decision records.
fn records_note(folder: &str) -> String {
    format!(
        "{folder} looks like a folder of decision records. precedent reads one file, so add the ones that still hold to DECISIONS.md as numbered entries.\n"
    )
}

#[test]
fn init_names_a_folder_of_decision_records_and_says_what_to_do() {
    for folder in ["adr", "decisions", "doc/adr", "docs/decisions", "Docs/ADRs"] {
        let w = World::new("records");
        w.git_init();
        w.write("src/a.py", "x = 1\n");
        w.write(&format!("{folder}/0001-loans.md"), "# Loans\n");
        let ran = w.init();
        ok(&ran);
        says(&ran, &records_note(folder));
        assert!(w.read("DECISIONS.md").starts_with("# Decisions\n"));
        check_passes(&w);
    }
}

/// A name, and what it adds to a new repo.
type Case = (&'static str, fn(&World));

#[test]
fn init_says_nothing_of_records_when_there_is_nothing_to_move() {
    let cases: [Case; 4] = [
        ("there is a decisions file", |w| {
            w.write("DECISIONS.md", DECISIONS);
            w.write("doc/adr/0001-loans.md", "# Loans\n");
        }),
        ("no markdown in it", |w| w.write("adr/notes.txt", "x\n")),
        ("git ignores its files", |w| {
            w.write(".gitignore", "*.md\n");
            w.write("docs/adr/0001-loans.md", "# Loans\n");
        }),
        ("it is a link", |w| {
            w.write("shared/0001-loans.md", "# Loans\n");
            std::os::unix::fs::symlink("shared", w.repo().join("adr")).unwrap();
        }),
    ];
    for (what, set_up) in cases {
        let w = World::new("no-records");
        w.git_init();
        w.write("src/a.py", "x = 1\n");
        set_up(&w);
        let ran = w.init();
        ok(&ran);
        assert!(
            !ran.out.contains("decision records"),
            "{what}: {}",
            ran.both()
        );
    }
}
