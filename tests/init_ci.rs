//! `init --ci` (§23): when the workflow is written, what is in it, and when nothing is written.
//! Every repo here is made up and lives in a temporary folder.

mod common;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";
const WORKFLOW: &str = ".github/workflows/precedent.yml";

/// A repo on `branch`, with a decisions file and a little code.
fn repo_on(tag: &str, branch: &str) -> World {
    let w = World::new(tag);
    w.git(&["init", "-q", "-b", branch]);
    w.keep_still(&w.repo());
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w
}

fn repo(tag: &str) -> World {
    repo_on(tag, "main")
}

fn ci_in(w: &World, cwd: &Path) -> Ran {
    w.precedent_in(cwd, &["init", "--ci"])
}

fn ci(w: &World) -> Ran {
    ci_in(w, &w.repo())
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

fn wrote(ran: &Ran) -> bool {
    ran.out.contains(&format!("✓ {WORKFLOW} "))
}

fn commit(w: &World) {
    w.git(&["add", "-A"]);
    w.git(&["commit", "-q", "-m", "start"]);
}

/// Lines of the written workflow, without their indent.
fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|l| l.trim() == line)
}

#[test]
fn no_workflow_is_written_without_the_flag() {
    let w = repo("noflag");
    w.git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/lib/loans.git",
    ]);
    w.write(".github/CODEOWNERS", "* @lib\n");
    for _ in 0..2 {
        let ran = w.init();
        ok(&ran);
        assert!(!w.has(".github/workflows"), "{}", ran.both());
    }
}

#[test]
fn without_the_flag_next_says_ci_is_optional_and_how_to_add_it() {
    let w = repo("optional");
    let ran = w.init();
    ok(&ran);
    says(
        &ran,
        "CI is optional. precedent init --ci adds a GitHub Actions workflow, which checks what the hook can't: other clones, pull requests and cloud sessions.\n",
    );
    assert!(!ran.out.contains("here and in CI"), "{}", ran.both());
}

// A clone of a project that has the workflow, a subfolder and a folder outside git: `init --ci`
// would write nothing in any of them.
#[test]
fn ci_is_not_offered_where_init_would_write_no_workflow() {
    let cloned = repo("hasworkflow");
    cloned.write(".github/workflows/ci.yml", "      - run: precedent check\n");
    let sub = repo("offersub");
    sub.write("api/DECISIONS.md", DECISIONS);
    let outside = World::new("offernogit");
    outside.write("DECISIONS.md", DECISIONS);
    for (w, cwd) in [
        (&cloned, cloned.repo()),
        (&sub, sub.repo().join("api")),
        (&outside, outside.repo()),
    ] {
        let ran = w.precedent_in(&cwd, &["init"]);
        ok(&ran);
        says(&ran, "Run precedent check.");
        assert!(!ran.out.contains("CI is optional"), "{}", ran.both());
    }
}

const POINTERS: [&str; 2] = [
    "#a-line-for-the-projects-agent-file",
    "#write-a-decision-and-cite-it",
];

// A project that has decisions is past both, and one with none isn't yet.
#[test]
fn a_later_run_points_at_the_first_decision_only_while_there_is_none() {
    for (tag, decisions, shown) in [
        ("laterwith", DECISIONS, false),
        ("laterwithout", "# Decisions\n", true),
    ] {
        let w = repo(tag);
        w.write("log/choices.md", decisions);
        w.write("precedent.toml", "decisions = \"log/choices.md\"\n");
        let ran = ci(&w);
        ok(&ran);
        assert!(wrote(&ran), "{}", ran.both());
        for pointer in POINTERS {
            assert_eq!(ran.out.contains(pointer), shown, "{tag}: {}", ran.both());
        }
    }
    // A first run shows them, whatever the file holds.
    let w = repo("firstwith");
    let ran = ci(&w);
    ok(&ran);
    for pointer in POINTERS {
        says(&ran, pointer);
    }
}

#[test]
fn next_points_at_the_agent_file_lines_and_ends_on_the_first_decision() {
    let w = repo("pointers");
    for ran in [w.init(), {
        let w = repo("pointersci");
        ci(&w)
    }] {
        let agent = "https://github.com/dariye/precedent/blob/main/skill/references/formats.md#a-line-for-the-projects-agent-file";
        let decision = "https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it";
        says(&ran, agent);
        says(&ran, decision);
        assert!(ran.out.trim_end().ends_with(decision), "{}", ran.both());
        assert!(
            ran.out.find(agent) < ran.out.find(decision),
            "{}",
            ran.both()
        );
    }
    // Both addresses lead to a heading that is there.
    for (file, heading) in [
        (
            "skill/references/formats.md",
            "## A line for the project's agent file",
        ),
        ("docs/setup.md", "## Write a decision and cite it"),
    ] {
        let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
        assert!(text.lines().any(|l| l == heading), "{file}");
    }
}

#[test]
fn the_flag_writes_the_workflow_for_this_version() {
    let w = repo("writes");
    let ran = ci(&w);
    ok(&ran);
    assert!(wrote(&ran), "{}", ran.both());
    says(&ran, "GitHub Actions only");
    says(&ran, &format!("Commit {WORKFLOW}"));
    says(
        &ran,
        "A failing job stops a merge only when your branch rules require the job, which is called precedent.\n",
    );
    says(
        &ran,
        "change the version in the install address in that file",
    );
    assert!(!ran.out.contains("CI is optional"), "{}", ran.both());

    let text = w.read(WORKFLOW);
    assert!(text.starts_with("name: precedent\n"), "{text}");
    // The installer runs after the checkout, so no token is left there for it, and the action
    // can't change under anyone.
    assert!(has_line(&text, "persist-credentials: false"), "{text}");
    let actions: Vec<&str> = text.lines().filter(|l| l.contains("uses:")).collect();
    assert!(!actions.is_empty(), "{text}");
    for action in actions {
        let pin = action.rsplit('@').next().unwrap();
        assert!(
            pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()),
            "{action}"
        );
    }
    for line in [
        "branches: ['main']",
        "contents: read",
        "precedent:",
        "fetch-depth: 0",
        "precedent check || status=$?",
    ] {
        assert!(has_line(&text, line), "no {line:?} in:\n{text}");
    }
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        text.contains(&format!(
            "/releases/download/v{version}/precedent-installer.sh"
        )),
        "{text}"
    );
    assert!(!text.contains('\u{a7}'), "{text}");
    for not in ["--strict", "write", "set-head", "@"] {
        let found = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .any(|l| l.contains(not) && !l.contains("actions/checkout@") && !l.contains("$@"));
        assert!(!found, "{not:?} in:\n{text}");
    }
}

#[test]
fn a_later_run_writes_it_and_the_run_after_changes_nothing() {
    let w = repo("later");
    ok(&w.init());
    let ran = ci(&w);
    ok(&ran);
    assert!(wrote(&ran), "{}", ran.both());
    assert!(!ran.out.contains("Nothing changed"), "{}", ran.both());
    says(&ran, &format!("Commit {WORKFLOW}"));

    let before = w.snapshot();
    let ran = ci(&w);
    ok(&ran);
    says(
        &ran,
        &format!("{WORKFLOW} already runs precedent check, so no workflow was written.\n"),
    );
    says(&ran, "Nothing changed.\n");
    assert_eq!(before, w.snapshot());

    let ran = w.init();
    ok(&ran);
    says(&ran, "Nothing changed.\n");
    assert_eq!(before, w.snapshot());
}

#[test]
fn another_workflow_that_runs_the_check_is_named_and_nothing_is_written() {
    for (n, (file, line)) in [
        ("ci.yml", "      - run: precedent check"),
        ("lint.yaml", "          precedent check --strict"),
        ("ci.yml", "  run: ./bin/precedent check && echo ok"),
        ("ci.yml", "  run: precedent check # lint"),
        // A `#` inside quotes, or inside a word, starts no comment.
        // In a block, YAML starts no comment of its own, so the shell's quotes are what count.
        ("ci.yml", "  run: |\n    echo \"a # b\"; precedent check"),
        ("ci.yml", "  run: |\n    echo 'a # b'; precedent check"),
        ("ci.yml", "  run: |\n    echo 'it''s # b'; precedent check"),
        (
            "ci.yml",
            "  run: |\n    echo \"say \\\"a # b\\\"\"; precedent check",
        ),
        ("ci.yml", "  run: echo a#b; precedent check"),
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo(&format!("other{n}"));
        w.write(&format!(".github/workflows/{file}"), format!("{line}\n"));
        let ran = ci(&w);
        ok(&ran);
        says(
            &ran,
            &format!(
                ".github/workflows/{file} already runs precedent check, so no workflow was written.\n"
            ),
        );
        assert!(!w.has(WORKFLOW), "{}", ran.both());
    }
}

#[test]
fn a_comment_or_other_words_do_not_count_as_running_the_check() {
    for (n, line) in [
        "  # precedent check",
        "run: precedent checks",
        "run: my-precedent check",
        "run: precedent check-all",
        "run: precedent impact",
        "run: make # precedent check",
        "run: make\t# precedent check",
        "run: echo don't # precedent check",
        r#"run: echo "a" # precedent check"#,
        r#"run: echo \" # precedent check"#,
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo(&format!("words{n}"));
        w.write(".github/workflows/ci.yml", format!("{line}\n"));
        // Only workflow files count, and only those directly in the folder.
        w.write(".github/workflows/notes.md", "precedent check\n");
        w.write(".github/workflows/old/ci.yml", "precedent check\n");
        let ran = ci(&w);
        ok(&ran);
        assert!(wrote(&ran), "{line}: {}", ran.both());
    }
}

// Opening a named pipe would wait for ever.
#[test]
fn only_a_regular_file_is_read_as_a_workflow() {
    let w = repo("pipe");
    fs::create_dir_all(w.repo().join(".github/workflows")).unwrap();
    let made = w.run_in(&w.repo(), "mkfifo", &[".github/workflows/pipe.yml"]);
    ok(&made);
    let ran = ci(&w);
    ok(&ran);
    assert!(wrote(&ran), "{}", ran.both());
}

#[test]
fn a_precedent_yml_that_does_not_run_the_check_is_left_and_said_so() {
    let w = repo("unrelated");
    w.write(WORKFLOW, "name: something else\n");
    let ran = ci(&w);
    ok(&ran);
    says(
        &ran,
        &format!("{WORKFLOW} doesn't run precedent check, and it was left as it is."),
    );
    assert_eq!(w.read(WORKFLOW), "name: something else\n");
}

/// Nothing is written under `.github`, and the run says why.
fn left(w: &World, cwd: &Path, why: &str) -> Ran {
    let before = w.snapshot();
    let ran = ci_in(w, cwd);
    ok(&ran);
    says(&ran, why);
    assert!(!wrote(&ran), "{}", ran.both());
    let after = w.snapshot();
    for (path, was) in &after {
        if path.to_string_lossy().contains(".github") {
            assert_eq!(before.get(path), Some(was), "{}", path.display());
        }
    }
    ran
}

#[test]
fn links_and_other_odd_paths_are_left_alone() {
    let folder_next = "Make it a real folder, then run precedent init --ci again.";
    let file_next = "Remove or rename it, then run precedent init --ci again.";
    let link = |next: &str| format!("is a link, so no workflow was written. {next}");
    let folder = format!("isn't a folder, so no workflow was written. {folder_next}");
    let file = format!("isn't a file, so no workflow was written. {file_next}");

    for (tag, at, why) in [
        ("linkgithub", ".github", link(folder_next)),
        ("linkworkflows", ".github/workflows", link(folder_next)),
    ] {
        let w = repo(tag);
        fs::create_dir(w.root.join("repo/elsewhere")).unwrap();
        fs::create_dir_all(w.repo().join(at).parent().unwrap()).unwrap();
        symlink(w.repo().join("elsewhere"), w.repo().join(at)).unwrap();
        left(&w, &w.repo(), &format!("{at} {why}"));
        assert_eq!(
            fs::read_dir(w.repo().join("elsewhere")).unwrap().count(),
            0,
            "{tag}"
        );
    }

    let w = repo("brokenfile");
    fs::create_dir_all(w.repo().join(".github/workflows")).unwrap();
    symlink("nowhere.yml", w.repo().join(WORKFLOW)).unwrap();
    left(&w, &w.repo(), &format!("{WORKFLOW} {}", link(file_next)));
    assert!(!w.has(".github/workflows/nowhere.yml"));

    for (tag, at) in [
        ("githubfile", ".github"),
        ("workflowsfile", ".github/workflows"),
    ] {
        let w = repo(tag);
        w.write(at, "x\n");
        left(&w, &w.repo(), &format!("{at} {folder}"));
    }

    let w = repo("folderfile");
    fs::create_dir_all(w.repo().join(WORKFLOW)).unwrap();
    left(&w, &w.repo(), &format!("{WORKFLOW} {file}"));
}

#[test]
fn a_workflows_folder_that_cannot_be_listed_is_left_alone() {
    let w = repo("unlisted");
    let folder = w.repo().join(".github/workflows");
    fs::create_dir_all(&folder).unwrap();
    let mode = |m| fs::set_permissions(&folder, fs::Permissions::from_mode(m)).unwrap();
    mode(0o311);
    let ran = ci(&w);
    mode(0o755);
    ok(&ran);
    says(&ran, ".github/workflows can't be read");
    says(
        &ran,
        "so no workflow was written. Make it readable, then run precedent init --ci again.\n",
    );
    assert!(!w.has(WORKFLOW), "{}", ran.both());
}

// It might be the one that runs the check, so nothing is written beside it.
#[test]
fn a_workflow_that_cannot_be_read_writes_nothing_and_is_named() {
    let w = repo("unreadable");
    let files = ["b.yml", "a.yaml"].map(|f| w.repo().join(".github/workflows").join(f));
    for file in ["b.yml", "a.yaml"] {
        w.write(
            &format!(".github/workflows/{file}"),
            "run: precedent check\n",
        );
    }
    let mode = |m| {
        for file in &files {
            fs::set_permissions(file, fs::Permissions::from_mode(m)).unwrap();
        }
    };
    mode(0o000);
    let ran = ci(&w);
    mode(0o644);
    ok(&ran);
    says(&ran, ".github/workflows/a.yaml can't be read (");
    says(
        &ran,
        "Make it readable, then run precedent init --ci again.",
    );
    assert!(!w.has(WORKFLOW), "{}", ran.both());

    // One that is seen to run the check is named first.
    w.write(".github/workflows/c.yml", "run: precedent check\n");
    mode(0o000);
    let ran = ci(&w);
    mode(0o644);
    ok(&ran);
    says(&ran, ".github/workflows/c.yml already runs precedent check");
}

#[test]
fn in_a_folder_inside_a_repo_it_says_why_and_prints_the_commands() {
    let w = repo("sub");
    w.write("api/DECISIONS.md", DECISIONS);
    let ran = left(
        &w,
        &w.repo().join("api"),
        "because this folder is inside a bigger git repo, and GitHub reads workflows only at its top.",
    );
    says(&ran, "  precedent check\n");
    says(&ran, "  precedent impact");
    // Without it, `impact` can't find where the branch left main.
    says(&ran, "with full git history:\n");
    assert!(!w.has("api/.github"), "{}", ran.both());
    assert!(!w.has(".github"), "{}", ran.both());
}

#[test]
fn outside_a_git_repo_it_says_why_and_prints_the_commands() {
    let w = World::new("nogit");
    w.write("DECISIONS.md", DECISIONS);
    let ran = left(&w, &w.repo(), "because this isn't a git repo.");
    says(&ran, "  precedent check\n");
    says(&ran, "  precedent impact");
    says(&ran, "precedent init --ci");
    assert!(!w.has(".github"), "{}", ran.both());
}

/// The step that tells git which branch is main, run by a shell with a stand-in for git.
fn set_head_argument(w: &World, text: &str) -> String {
    let line = text
        .lines()
        .find(|l| l.contains("remote set-head"))
        .unwrap_or_else(|| panic!("no set-head step:\n{text}"));
    // GitHub would read this as an expression of its own, whatever the shell does with it.
    assert!(!line.contains("${{"), "{line}");
    let script = format!("git() {{ printf %s \"$4\"; }}\n{}\n", line.trim());
    w.run_in(&w.repo(), "sh", &["-c", &script]).out
}

/// The branch `init --ci` wrote, and whether it added the step for it.
fn branch_of(w: &World) -> (String, bool) {
    let ran = ci(w);
    ok(&ran);
    let text = w.read(WORKFLOW);
    let branches = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("branches: "))
        .unwrap_or_else(|| panic!("no branches:\n{text}"));
    (branches.to_string(), text.contains("set-head"))
}

#[test]
fn the_branch_is_the_one_origin_head_names() {
    let w = repo_on("originhead", "main");
    commit(&w);
    w.git(&["update-ref", "refs/remotes/origin/develop", "HEAD"]);
    w.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/develop",
    ]);
    assert_eq!(branch_of(&w), ("['develop']".to_string(), true));
    assert_eq!(set_head_argument(&w, &w.read(WORKFLOW)), "develop");
}

// A clone keeps `origin/HEAD` after the branch it names is renamed away and pruned (§11).
#[test]
fn an_origin_head_that_names_a_branch_that_is_gone_is_passed_over() {
    for (tag, there, want) in [
        ("staleandmain", Some("main"), ("['main']", false)),
        ("stalealone", None, ("['topic']", true)),
    ] {
        let w = repo_on(tag, "topic");
        commit(&w);
        if let Some(name) = there {
            w.git(&["update-ref", &format!("refs/remotes/origin/{name}"), "HEAD"]);
        }
        w.git(&[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/old",
        ]);
        assert_eq!(branch_of(&w), (want.0.to_string(), want.1), "{tag}");
    }
}

// The branch is a guess, so it is always shown, with how to put it right.
#[test]
fn next_names_the_branch_the_workflow_checks_and_how_to_change_it() {
    for name in ["main", "fix-typo"] {
        let w = repo_on(&format!("named{name}"), name);
        let ran = ci(&w);
        ok(&ran);
        says(
            &ran,
            &format!(
                "It checks pushes to {name}. If that isn't your main branch, change the name under branches in that file. Any name but main or master also needs a step that runs git remote set-head origin <name>, and those two need none.\n"
            ),
        );
    }
}

#[test]
fn without_origin_head_main_or_master_is_used_when_there_is_one() {
    for name in ["main", "master"] {
        let w = repo_on(&format!("has{name}"), name);
        commit(&w);
        w.git(&["checkout", "-q", "-b", "work"]);
        assert_eq!(branch_of(&w), (format!("['{name}']"), false));
    }
    // Only what was fetched counts too, as it does for `impact`.
    let w = repo_on("fetched", "work");
    commit(&w);
    w.git(&["update-ref", "refs/remotes/origin/master", "HEAD"]);
    assert_eq!(branch_of(&w), ("['master']".to_string(), false));
}

#[test]
fn otherwise_the_current_branch_is_used_with_or_without_commits() {
    let w = repo_on("trunk", "trunk");
    assert_eq!(branch_of(&w), ("['trunk']".to_string(), true));
    let w = repo_on("trunkdone", "trunk");
    commit(&w);
    assert_eq!(branch_of(&w), ("['trunk']".to_string(), true));
    let w = repo_on("unborn", "master");
    assert_eq!(branch_of(&w), ("['master']".to_string(), false));
}

#[test]
fn a_detached_head_with_no_main_writes_no_workflow() {
    let w = repo_on("detached", "trunk");
    commit(&w);
    w.git(&["checkout", "-q", "--detach"]);
    let ran = left(&w, &w.repo(), "can't tell which branch is the main one");
    says(&ran, "precedent init --ci");
    assert!(!w.has(".github"), "{}", ran.both());
}

// A branch name is text from the repo. It goes into YAML, a branch filter and a shell line.
#[test]
fn an_odd_branch_name_stays_text() {
    for (n, (name, filter)) in [
        ("it's$HOME", "'it''s$HOME'"),
        ("a+b", r"'a\+b'"),
        ("!keep", r"'\!keep'"),
        ("y;echo`id`", "'y;echo`id`'"),
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo_on(&format!("odd{n}"), name);
        let (branches, step) = branch_of(&w);
        assert_eq!(
            (branches.as_str(), step),
            (format!("[{filter}]").as_str(), true)
        );
        assert_eq!(set_head_argument(&w, &w.read(WORKFLOW)), name);
    }
}

// Git allows these, and a workflow can't hold them as they are.
#[test]
fn a_branch_name_a_workflow_cannot_hold_writes_nothing() {
    for (n, name) in [
        "x${{github.token}}",
        "a\u{2028}b",
        "a\u{2029}b",
        "a\u{85}b",
        "a\u{9b}b",
        "a\u{fffe}b",
        "a\u{ffff}b",
        "-x",
    ]
    .into_iter()
    .enumerate()
    {
        let w = repo(&format!("unsafe{n}"));
        // `git branch` won't make a name that starts with `-`, so the ref is named by hand.
        w.git(&["symbolic-ref", "HEAD", &format!("refs/heads/{name}")]);
        let ran = left(&w, &w.repo(), "can't be written safely into a workflow");
        says(&ran, "  precedent check\n");
        assert!(!w.has(".github"), "{name:?}: {}", ran.both());
    }
}

#[test]
fn ci_and_beads_together_set_up_both() {
    let w = repo("both");
    let bd = w.root.join("stub/bd");
    fs::write(&bd, "#!/bin/sh\nmkdir .beads\n").unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = w.precedent_in(&w.repo(), &["init", "--ci", "--beads"]);
    ok(&ran);
    assert!(wrote(&ran), "{}", ran.both());
    assert!(w.has(".beads"), "{}", ran.both());
}

// `bd` is the first thing that writes, so what to do about the workflow is settled before it runs.
#[test]
fn the_workflow_is_decided_before_anything_is_written() {
    let w = repo("before");
    let bd = w.root.join("stub/bd");
    let script = "#!/bin/sh\nmkdir -p .beads .github/workflows\necho 'run: precedent check' > .github/workflows/bd.yml\n";
    fs::write(&bd, script).unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = w.precedent_in(&w.repo(), &["init", "--ci", "--beads"]);
    ok(&ran);
    assert!(w.has(".github/workflows/bd.yml"), "{}", ran.both());
    assert!(wrote(&ran), "{}", ran.both());
}

// What was looked at before `bd` ran may have changed, so it is looked at again at the write.
#[test]
fn a_folder_that_became_a_link_is_not_written_through() {
    let w = repo("linkedlate");
    let outside = w.root.join("outside");
    fs::create_dir(&outside).unwrap();
    let bd = w.root.join("stub/bd");
    let script = format!(
        "#!/bin/sh\nmkdir .beads\n/bin/ln -s '{}' .github\n",
        outside.display()
    );
    fs::write(&bd, script).unwrap();
    fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = w.precedent_in(&w.repo(), &["init", "--ci", "--beads"]);
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0, "{}", ran.both());
}

#[test]
fn the_docs_show_the_workflow_init_writes() {
    let w = repo("docs");
    ok(&ci(&w));
    let docs =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/setup.md")).unwrap();
    let shown = docs.split("```yaml\nname: precedent\n").nth(1).unwrap();
    let shown = shown.split("```\n").next().unwrap();
    assert_eq!(w.read(WORKFLOW), format!("name: precedent\n{shown}"));
}

// The hook lives in another checkout and the workflow in this one, so each is told apart (§23).
#[test]
fn from_a_worktree_next_says_where_to_commit_the_hook_and_the_workflow() {
    let w = repo("worktree-hook");
    let hook = w.repo().join(".beads/hooks/pre-commit");
    w.write(".beads/hooks/pre-commit", "#!/usr/bin/env sh\n");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    w.git(&["add", "-A"]);
    commit(&w);
    let hooks = hook.parent().unwrap().display().to_string();
    w.git(&["config", "core.hooksPath", &hooks]);
    w.git(&["worktree", "add", "-q", "../tree", "-b", "work"]);
    let tree = w.root.join("tree");
    let ran = ci_in(&w, &tree);
    ok(&ran);
    let there = fs::canonicalize(w.repo()).unwrap();
    let next = ran.out.split("Next").nth(1).expect("a Next list");
    let hook_line = format!(
        ".beads/hooks/pre-commit was changed in {}, another checkout of this repo. Commit it there so others get it too.",
        there.display()
    );
    let ci_line = format!("Commit {WORKFLOW}, with the files it checks.");
    let at = |line: &str| {
        next.find(line)
            .unwrap_or_else(|| panic!("missing {line:?} in:\n{}", ran.both()))
    };
    assert!(at(&hook_line) < at(&ci_line), "{}", ran.both());
    assert!(tree.join(WORKFLOW).is_file());
    assert!(!w.repo().join(WORKFLOW).exists());
}
