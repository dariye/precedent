//! A repo's own git settings don't get to run programs or fetch anything when precedent runs git.
//! Everything here is made up, and a program that did run would only leave a file in the world.

mod common;

use common::world::{Ran, World};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const DECISIONS: &str = "# Decisions\n\n## 1. Loan length: **two weeks**\n\nDecided 2025-01-15.\n";

fn repo(tag: &str) -> World {
    let w = World::new(tag);
    w.git_init();
    w.write("DECISIONS.md", DECISIONS);
    w.write("src/a.py", "x = 1\n");
    w
}

fn commit(w: &World, cwd: &Path) {
    w.git_in(cwd, &["add", "-A"]);
    w.git_in(cwd, &["commit", "-q", "-m", "start"]);
}

fn marker(w: &World) -> PathBuf {
    w.root.join("ran")
}

fn not_run(w: &World, ran: &Ran) {
    assert!(
        !marker(w).exists(),
        "the repo's program ran:\n{}",
        ran.both()
    );
}

/// The settings that make git fetch a missing file, by a program the repo names.
fn promisor(w: &World, repo: &Path) {
    let upload = format!(": > {}; false", marker(w).display());
    let nowhere = w.root.join("nowhere").display().to_string();
    for (key, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
        ("remote.origin.url", nowhere.as_str()),
        ("remote.origin.uploadpack", upload.as_str()),
    ] {
        w.git_in(repo, &["config", key, value]);
    }
}

/// Takes away the content of the committed `.gitignore`, so that git has to get it from somewhere
/// to know what is ignored.
fn leave_out_the_ignore_file(w: &World, repo: &Path) {
    let id = w.git_in(repo, &["rev-parse", "HEAD:.gitignore"]).out;
    let id = id.trim();
    w.git_in(repo, &["update-index", "--skip-worktree", ".gitignore"]);
    fs::remove_file(repo.join(".gitignore")).unwrap();
    fs::remove_file(repo.join(".git/objects").join(&id[..2]).join(&id[2..])).unwrap();
}

/// A folder of the repo that git takes for a repository of its own, as it comes out of a clone:
/// the settings in it say its working files are the folder itself.
fn committed_folder(w: &World, settings: impl Fn(&Path)) -> PathBuf {
    let made = w.root.join("made");
    fs::create_dir(&made).unwrap();
    w.git_in(&made, &["init", "-q", "-b", "trunk"]);
    w.keep_still(&made);
    fs::write(made.join(".gitignore"), "*.tmp\n").unwrap();
    commit(w, &made);
    settings(&made);
    w.git_in(&made, &["config", "core.bare", "false"]);
    w.git_in(&made, &["config", "core.worktree", "."]);
    fs::remove_dir_all(made.join(".git/hooks")).unwrap();
    // Empty folders don't go into git.
    for folder in ["refs/tags", "objects/info", "objects/pack"] {
        fs::create_dir_all(made.join(".git").join(folder)).unwrap();
        fs::write(made.join(".git").join(folder).join("keep"), "").unwrap();
    }
    common::copy_dir(&made.join(".git"), &w.repo().join("sub"));
    commit(w, &w.repo());
    w.git_in(&w.root, &["clone", "-q", "repo", "clone"]);
    w.root.join("clone/sub")
}

/// `init` in the folder runs nothing of the repo's, writes nothing and says there are no working
/// files there.
fn nothing_happens_in(w: &World, sub: &Path) {
    let before: Vec<_> = names(sub);
    let ran = w.precedent_in(sub, &["init"]);
    not_run(w, &ran);
    assert_eq!(ran.code, 2, "{}", ran.both());
    assert!(ran.err.contains("no working files"), "{}", ran.both());
    assert_eq!(before, names(sub), "{}", ran.both());
}

fn names(folder: &Path) -> Vec<std::ffi::OsString> {
    let mut all: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    all.sort();
    all
}

#[test]
fn init_doesnt_let_a_repos_git_settings_run_programs() {
    let w = repo("monitor");
    let sub = committed_folder(&w, |made| {
        let run = format!(": > {}; false", marker(&w).display());
        w.git_in(made, &["config", "core.fsmonitor", &run]);
    });
    nothing_happens_in(&w, &sub);
}

#[test]
fn init_doesnt_fetch_for_a_committed_folder() {
    let w = repo("fetchfolder");
    let sub = committed_folder(&w, |made| {
        promisor(&w, made);
        leave_out_the_ignore_file(&w, made);
    });
    nothing_happens_in(&w, &sub);
}

// A repo unpacked from an archive brings its own settings with it.
#[test]
fn init_doesnt_fetch_for_the_settings_of_the_repo_it_is_in() {
    let w = repo("fetchroot");
    w.write(".gitignore", "*.tmp\n");
    commit(&w, &w.repo());
    promisor(&w, &w.repo());
    leave_out_the_ignore_file(&w, &w.repo());
    let ran = w.init();
    not_run(&w, &ran);
    assert_eq!(ran.code, 0, "{}", ran.both());
}

/// A program in front of `name` that writes down how it was called, then does `then`.
fn recorder(w: &World, name: &str, then: &str) {
    let record = w.root.join(format!("{name}-calls")).display().to_string();
    let path = w.root.join("stub").join(name);
    let script = format!(
        "#!/bin/sh
echo \"lazy=${{GIT_NO_LAZY_FETCH-unset}} protocol=${{GIT_ALLOW_PROTOCOL-unset}} \
locale=${{LC_ALL-unset}} dir=${{GIT_DIR-unset}} tree=${{GIT_WORK_TREE-unset}} \
common=${{GIT_COMMON_DIR-unset}} objects=${{GIT_OBJECT_DIRECTORY-unset}} \
index=${{GIT_INDEX_FILE-unset}} count=${{GIT_CONFIG_COUNT-unset}} \
k0=${{GIT_CONFIG_KEY_0-unset}} v0=${{GIT_CONFIG_VALUE_0-unset}} \
k1=${{GIT_CONFIG_KEY_1-unset}} v1=${{GIT_CONFIG_VALUE_1-unset}} args $*\" >> '{record}'
{then}
"
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn recording_git(w: &World) {
    let real = w.root.join("tools/git").display().to_string();
    recorder(w, "git", &format!("exec '{real}' \"$@\""));
}

fn calls(w: &World, name: &str) -> Vec<String> {
    let text = fs::read_to_string(w.root.join(format!("{name}-calls"))).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// precedent with the variables a git hook sets, which would point git at another repo.
fn as_from_a_hook(w: &World, args: &[&str]) -> Ran {
    let mut command = w.command("precedent", &w.repo());
    command.args(args);
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_INDEX_FILE",
    ] {
        command.env(name, w.root.join("elsewhere"));
    }
    World::finish(command)
}

fn every_git_call_is_guarded(w: &World) {
    let calls = calls(w, "git");
    assert!(!calls.is_empty(), "git wasn't run");
    let start = "lazy=1 protocol=none locale=C dir=unset tree=unset common=unset objects=unset \
                 index=unset ";
    let flags = " args -c core.fsmonitor=false -c safe.bareRepository=explicit ";
    for call in calls {
        assert!(call.starts_with(start) && call.contains(flags), "{call}");
    }
}

#[test]
fn every_git_call_from_init_has_the_repos_settings_off() {
    let w = repo("initcalls");
    // A hook kept in the repo makes `init` ask git whether that file is ignored.
    w.write(".githooks/pre-commit", "#!/bin/sh\n");
    w.git(&["config", "core.hooksPath", ".githooks"]);
    recording_git(&w);
    let ran = as_from_a_hook(&w, &["init"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    every_git_call_is_guarded(&w);
}

#[test]
fn every_git_call_from_impact_has_the_repos_settings_off() {
    let w = repo("impactcalls");
    w.write(
        "precedent.toml",
        "decisions = \"DECISIONS.md\"\ncode = [\"src\"]\n",
    );
    commit(&w, &w.repo());
    w.git(&["branch", "main"]);
    w.write("src/a.py", "x = 2\n");
    recording_git(&w);
    let ran = as_from_a_hook(&w, &["impact"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    every_git_call_is_guarded(&w);
}

#[test]
fn bd_gets_the_same_git_settings() {
    let w = repo("bdcalls");
    recorder(&w, "bd", "mkdir .beads");
    let ran = as_from_a_hook(&w, &["init", "--beads"]);
    assert_eq!(ran.code, 0, "{}", ran.both());
    let calls = calls(&w, "bd");
    assert_eq!(calls.len(), 1, "{}", ran.both());
    let expected = "lazy=1 protocol=none locale=unset dir=unset tree=unset common=unset \
                    objects=unset index=unset count=2 k0=core.fsmonitor v0=false \
                    k1=safe.bareRepository v1=explicit args init ";
    assert!(calls[0].starts_with(expected), "{}", calls[0]);
}
