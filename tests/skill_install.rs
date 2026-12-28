//! `skill install` writes into a home folder, so every test here gets a temporary one (§24).

mod common;

use common::{Temp, run_with_home};
use precedent::skill;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

type Files = &'static [(&'static str, &'static str)];

/// Made-up file sets, standing in for versions of the skill.
const FIRST: Files = &[
    ("SKILL.md", "Version 1.\n"),
    ("references/review.md", "Read the rules.\n"),
];
const SECOND: Files = &[
    ("SKILL.md", "Version 2.\n"),
    ("references/review.md", "Read all the rules.\n"),
    ("references/examples.md", "Examples.\n"),
];
/// Drops the whole `references` folder.
const THIRD: Files = &[("SKILL.md", "Version 3.\n")];

const INSTALLED: &str = "✓ Installed the precedent skill in ~/.claude/skills/precedent.\n\n\
Next\n  Claude Code looks there, so type /precedent to start.\n  \
For another agent, run npx skills add dariye/precedent.\n";
const UPDATED: &str = "✓ Updated the precedent skill in ~/.claude/skills/precedent.\n";
const CURRENT: &str = "✓ The precedent skill is already installed and up to date.\n";
/// What an update says with one file in the folder that isn't the skill's.
fn updated_beside(file: &str) -> String {
    format!(
        "{UPDATED}\nNot part of the skill, and left alone\n  ~/.claude/skills/precedent/{file}\n"
    )
}
const EDITED_END: &str = "To keep your changes, move the files somewhere else. If you don't need them, delete them. Then run precedent skill install again.";
/// The folder has no list it can use and may hold someone's edits.
const LOOK_FIRST: &str = "~/.claude/skills/precedent is already there, and precedent can't tell what is in it. Nothing was changed. It may hold edits of yours, so look in it first. Then move or delete that folder and run precedent skill install again.";
/// The folder has no list, and nothing in it differs from what would be written.
const ONLY_OURS: &str = "~/.claude/skills/precedent is already there without a list of what was installed. Nothing was changed. It holds nothing but this version's own files, so it is safe to delete. Delete it, then run precedent skill install again.";

fn folder(home: &Temp) -> PathBuf {
    home.path().join(".claude/skills/precedent")
}

fn read(home: &Temp, rel: &str) -> String {
    fs::read_to_string(folder(home).join(rel)).unwrap()
}

fn put(home: &Temp, rel: &str, text: &str) {
    home.write(&format!(".claude/skills/precedent/{rel}"), text);
}

fn install(home: &Temp, files: Files) -> Result<String, String> {
    // The library's text holds its colours, which only the command line takes out.
    skill::install(home.path(), files).map(|said| anstream::adapter::strip_str(&said).to_string())
}

/// Every folder, file and link under `dir`, with what each holds. Links aren't followed.
fn snapshot(dir: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, under: &Path, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(under).unwrap().display().to_string();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_symlink() {
                let target = fs::read_link(&path).unwrap();
                out.insert(name, format!("link to {}", target.display()));
            } else if meta.is_dir() {
                out.insert(name, "folder".to_string());
                walk(&path, under, out);
            } else {
                out.insert(name, fs::read_to_string(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Installing stops, says `message`, and leaves the whole home folder as it was.
fn stops(home: &Temp, files: Files, message: &str) {
    let before = snapshot(home.path());
    let said = install(home, files).unwrap_err();
    assert_eq!(said, message);
    assert_eq!(snapshot(home.path()), before, "something was changed");
}

fn edited(paths: &[&str]) -> String {
    let paths: Vec<String> = paths
        .iter()
        .map(|p| format!("~/.claude/skills/precedent/{p}"))
        .collect();
    format!(
        "These files were edited, so nothing was changed:\n{}\n{EDITED_END}",
        paths.join("\n")
    )
}

fn in_the_way(path: &str) -> String {
    format!(
        "~/.claude/skills/precedent/{path} isn't part of the installed skill, but this version needs that name. Nothing was changed. Move or delete it, then run precedent skill install again."
    )
}

fn linked(path: &str, target: &Path) -> String {
    format!(
        "{path} is a link to {}, so nothing was changed. Remove the link, then run precedent skill install again. The files it points to stay as they are. If you installed it with npx skills add, run that again instead.",
        target.display()
    )
}

// The files are written as they are, and nothing else is left beside them (§24).
#[test]
fn a_first_install_writes_the_files_and_the_list() {
    let home = Temp::new("first");
    assert_eq!(install(&home, FIRST).unwrap(), INSTALLED);
    assert_eq!(read(&home, "SKILL.md"), "Version 1.\n");
    assert_eq!(read(&home, "references/review.md"), "Read the rules.\n");
    let names: Vec<String> = snapshot(&folder(&home)).into_keys().collect();
    assert_eq!(
        names,
        [
            ".installed.json",
            "SKILL.md",
            "references",
            "references/review.md"
        ]
    );
    let list: serde_json::Value = serde_json::from_str(&read(&home, ".installed.json")).unwrap();
    let listed: Vec<&String> = list["files"].as_object().unwrap().keys().collect();
    assert_eq!(listed, ["SKILL.md", "references/review.md"]);
    assert!(
        list["files"]["SKILL.md"]
            .as_str()
            .is_some_and(|h| h.len() == 64)
    );
}

// RFC 0003, "Installing twice changes nothing the second time".
#[test]
fn installing_twice_changes_nothing() {
    let home = Temp::new("twice");
    install(&home, FIRST).unwrap();
    let before = snapshot(home.path());
    let written = |rel: &str| fs::metadata(folder(&home).join(rel)).unwrap().modified();
    let at = [
        written("SKILL.md").unwrap(),
        written(".installed.json").unwrap(),
    ];
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(install(&home, FIRST).unwrap(), CURRENT);
    assert_eq!(snapshot(home.path()), before);
    assert_eq!(written("SKILL.md").unwrap(), at[0]);
    assert_eq!(written(".installed.json").unwrap(), at[1]);
}

// The hashes are of the files as written, so a new version's changes aren't taken for edits (§24).
#[test]
fn a_new_version_replaces_the_files_nobody_edited() {
    let home = Temp::new("update");
    install(&home, FIRST).unwrap();
    assert_eq!(install(&home, SECOND).unwrap(), UPDATED);
    assert_eq!(read(&home, "SKILL.md"), "Version 2.\n");
    assert_eq!(read(&home, "references/review.md"), "Read all the rules.\n");
    assert_eq!(read(&home, "references/examples.md"), "Examples.\n");
    assert_eq!(install(&home, SECOND).unwrap(), CURRENT);
}

/// The files 0.1.1 installed, by name. Their text here is made up.
const RELEASED_0_1_1: Files = &[
    ("SKILL.md", "Version 1.\n"),
    ("references/adopt.md", "Adopt.\n"),
    ("references/continuity.md", "Compare.\n"),
    ("references/formats.md", "Formats.\n"),
    ("references/handoff.md", "Hand over.\n"),
    ("references/product.md", "Interview.\n"),
    ("references/review.md", "Review.\n"),
];

#[test]
fn an_update_from_0_1_1_adds_the_files_that_are_new() {
    let home = Temp::new("from-0-1-1");
    install(&home, RELEASED_0_1_1).unwrap();
    assert_eq!(install(&home, skill::FILES).unwrap(), UPDATED);
    for (name, text) in skill::FILES {
        assert_eq!(read(&home, name), *text, "{name}");
    }
    for name in ["decide", "guide", "next", "refine", "rfc", "setup"] {
        assert!(folder(&home).join(format!("references/{name}.md")).exists());
    }
}

#[test]
fn a_file_the_new_version_dropped_is_removed_and_the_rest_stays() {
    let home = Temp::new("dropped");
    install(&home, SECOND).unwrap();
    put(&home, "notes.md", "Mine.\n");
    assert_eq!(install(&home, THIRD).unwrap(), updated_beside("notes.md"));
    let names: Vec<String> = snapshot(&folder(&home)).into_keys().collect();
    assert_eq!(names, [".installed.json", "SKILL.md", "notes.md"]);
    assert_eq!(read(&home, "notes.md"), "Mine.\n");
}

// A folder that still holds the user's own file stays when the file we put there goes.
#[test]
fn a_folder_with_the_users_own_file_in_it_stays() {
    let home = Temp::new("own-folder");
    install(&home, FIRST).unwrap();
    put(&home, "references/mine.md", "Mine.\n");
    install(&home, THIRD).unwrap();
    assert_eq!(read(&home, "references/mine.md"), "Mine.\n");
}

// RFC 0003, "An edited file stops the install, is kept, and is named with what to do".
#[test]
fn an_edited_file_stops_the_install() {
    let home = Temp::new("edited");
    install(&home, FIRST).unwrap();
    put(&home, "references/review.md", "Read them twice.\n");
    stops(&home, SECOND, &edited(&["references/review.md"]));
    // The same version stops too.
    stops(&home, FIRST, &edited(&["references/review.md"]));
}

#[test]
fn every_edited_file_is_named() {
    let home = Temp::new("edited-two");
    install(&home, FIRST).unwrap();
    put(&home, "SKILL.md", "Mine.\n");
    put(&home, "references/review.md", "Read them twice.\n");
    stops(
        &home,
        SECOND,
        &edited(&["SKILL.md", "references/review.md"]),
    );
}

#[test]
fn an_edited_file_the_new_version_dropped_stops_it_too() {
    let home = Temp::new("edited-dropped");
    install(&home, FIRST).unwrap();
    put(&home, "references/review.md", "Read them twice.\n");
    stops(&home, THIRD, &edited(&["references/review.md"]));
}

#[test]
fn following_the_advice_about_an_edited_file_works() {
    let home = Temp::new("advice");
    install(&home, FIRST).unwrap();
    put(&home, "references/review.md", "Read them twice.\n");
    fs::remove_file(folder(&home).join("references/review.md")).unwrap();
    assert_eq!(install(&home, FIRST).unwrap(), UPDATED);
    assert_eq!(read(&home, "references/review.md"), "Read the rules.\n");
}

// A file of the user's own where a newer version writes one (§24).
#[test]
fn a_file_of_the_users_own_where_a_new_one_belongs_stops_it() {
    let home = Temp::new("in-the-way");
    install(&home, FIRST).unwrap();
    put(&home, "references/examples.md", "My examples.\n");
    stops(&home, SECOND, &in_the_way("references/examples.md"));
}

// It already holds exactly what would be written, so nothing is lost.
#[test]
fn a_file_that_already_holds_the_new_text_is_no_reason_to_stop() {
    let home = Temp::new("same-text");
    install(&home, FIRST).unwrap();
    put(&home, "references/examples.md", "Examples.\n");
    assert_eq!(install(&home, SECOND).unwrap(), UPDATED);
    assert_eq!(read(&home, "references/examples.md"), "Examples.\n");
}

// An install that stopped halfway leaves new files beside the old list.
#[test]
fn an_update_that_stopped_halfway_is_not_an_edit() {
    let home = Temp::new("halfway");
    install(&home, FIRST).unwrap();
    put(&home, "SKILL.md", "Version 2.\n");
    put(&home, "references/examples.md", "Examples.\n");
    assert_eq!(install(&home, SECOND).unwrap(), UPDATED);
    assert_eq!(install(&home, SECOND).unwrap(), CURRENT);
}

// Only the list was left to write. The next run writes it, so a later version still knows the files.
#[test]
fn a_stale_list_is_written_again() {
    let home = Temp::new("stale-list");
    install(&home, FIRST).unwrap();
    let old_list = read(&home, ".installed.json");
    install(&home, SECOND).unwrap();
    let new_list = read(&home, ".installed.json");
    put(&home, ".installed.json", &old_list);
    assert_eq!(install(&home, SECOND).unwrap(), CURRENT);
    assert_eq!(read(&home, ".installed.json"), new_list);
}

#[test]
fn a_listed_file_that_is_gone_is_written_again() {
    let home = Temp::new("gone");
    install(&home, FIRST).unwrap();
    fs::remove_dir_all(folder(&home).join("references")).unwrap();
    assert_eq!(install(&home, FIRST).unwrap(), UPDATED);
    assert_eq!(read(&home, "references/review.md"), "Read the rules.\n");
}

#[test]
fn a_folder_with_no_list_stops_it() {
    let home = Temp::new("no-list");
    fs::create_dir_all(folder(&home)).unwrap();
    stops(&home, FIRST, ONLY_OURS);
    // Even when what is there is what would be written.
    put(&home, "SKILL.md", "Version 1.\n");
    stops(&home, FIRST, ONLY_OURS);
}

// A first install that was killed leaves some of its files and no list. That is safe to delete,
// and nothing else is called safe (§24).
#[test]
fn a_folder_with_no_list_is_safe_to_delete_only_when_it_holds_nothing_else() {
    let home = Temp::new("stopped-first");
    install(&home, FIRST).unwrap();
    fs::remove_file(folder(&home).join(".installed.json")).unwrap();
    stops(&home, FIRST, ONLY_OURS);

    let review = "references/review.md";
    put(&home, review, "Read them twice.\n");
    stops(&home, FIRST, LOOK_FIRST);
    put(&home, review, "Read the rules.\n");
    stops(&home, FIRST, ONLY_OURS);

    put(&home, "references/mine.md", "Mine.\n");
    stops(&home, FIRST, LOOK_FIRST);
    fs::remove_file(folder(&home).join("references/mine.md")).unwrap();

    // What can't be looked into may hold anything. `stops` reads every folder, so it isn't used.
    let references = folder(&home).join("references");
    let allow = |mode| fs::set_permissions(&references, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    let said = install(&home, FIRST);
    allow(0o755);
    assert_eq!(said, Err(LOOK_FIRST.to_string()));

    // A link isn't followed, even to a file that holds the same text.
    let away = Temp::new("stopped-first-away");
    away.write("review.md", "Read the rules.\n");
    fs::remove_file(folder(&home).join(review)).unwrap();
    symlink(away.path().join("review.md"), folder(&home).join(review)).unwrap();
    stops(&home, FIRST, LOOK_FIRST);
}

// A list that names a path outside the folder is never followed (§24).
#[test]
fn a_list_that_cant_be_used_stops_it_and_deletes_nothing() {
    let home = Temp::new("bad-list");
    install(&home, FIRST).unwrap();
    home.write(".claude/skills/outside.md", "Keep me.\n");
    let hash_of_outside = {
        // The hash the list would need for the file to look unedited.
        let other = Temp::new("bad-list-hash");
        skill::install(other.path(), &[("outside.md", "Keep me.\n")]).unwrap();
        let list: serde_json::Value =
            serde_json::from_str(&read(&other, ".installed.json")).unwrap();
        list["files"]["outside.md"].as_str().unwrap().to_string()
    };
    let absolute = home.path().join(".claude/skills/outside.md");
    for path in [
        "../outside.md",
        "references/../../outside.md",
        absolute.to_str().unwrap(),
        "./SKILL.md",
        "",
        // The list isn't one of the files it lists.
        ".installed.json",
    ] {
        let list = serde_json::json!({ "files": { path: hash_of_outside } });
        put(&home, ".installed.json", &list.to_string());
        stops(&home, THIRD, LOOK_FIRST);
    }
    for broken in ["not json", "{}", "{\"files\": 7}"] {
        put(&home, ".installed.json", broken);
        stops(&home, FIRST, LOOK_FIRST);
    }
    // With a damaged list an edit can't be told from our own text, so nothing is called safe.
    put(&home, "references/review.md", "Read them twice.\n");
    stops(&home, FIRST, LOOK_FIRST);
}

#[test]
fn a_file_where_a_folder_belongs_stops_it() {
    let home = Temp::new("file-for-folder");
    install(&home, FIRST).unwrap();
    fs::remove_dir_all(folder(&home).join("references")).unwrap();
    put(&home, "references", "Mine.\n");
    stops(&home, FIRST, &in_the_way("references"));
}

#[test]
fn a_folder_where_a_file_belongs_stops_it() {
    let home = Temp::new("folder-for-file");
    install(&home, FIRST).unwrap();
    put(&home, "references/examples.md/mine.md", "Mine.\n");
    stops(&home, SECOND, &in_the_way("references/examples.md"));
    // Where a listed file was, it is a change the user made.
    fs::remove_file(folder(&home).join("SKILL.md")).unwrap();
    put(&home, "SKILL.md/mine.md", "Mine.\n");
    stops(&home, FIRST, &edited(&["SKILL.md"]));
}

#[test]
fn a_file_in_place_of_the_skills_folder_stops_it() {
    let home = Temp::new("file-for-skill");
    home.write(".claude/skills/precedent", "Mine.\n");
    stops(
        &home,
        FIRST,
        "~/.claude/skills/precedent isn't part of the installed skill, but this version needs that name. Nothing was changed. Move or delete it, then run precedent skill install again.",
    );
}

/// Makes `at` a link to `target`, then checks that installing stops and writes on neither side.
fn link_stops(home: &Temp, at: &str, target: &Path) {
    let at_path = home.path().join(at);
    fs::create_dir_all(at_path.parent().unwrap()).unwrap();
    symlink(target, &at_path).unwrap();
    let outside = target.parent().unwrap().to_path_buf();
    let before = snapshot(&outside);
    stops(home, SECOND, &linked(&format!("~/{at}"), target));
    assert_eq!(snapshot(&outside), before, "the link's target was changed");
}

#[test]
fn a_linked_skill_folder_stops_it() {
    let home = Temp::new("link-folder");
    let away = Temp::new("link-folder-away");
    away.write("skill/notes.md", "Mine.\n");
    link_stops(
        &home,
        ".claude/skills/precedent",
        &away.path().join("skill"),
    );
}

#[test]
fn a_broken_link_for_the_skill_folder_stops_it() {
    let home = Temp::new("broken-folder");
    let away = Temp::new("broken-folder-away");
    link_stops(
        &home,
        ".claude/skills/precedent",
        &away.path().join("skill"),
    );
}

#[test]
fn a_linked_folder_inside_the_skill_stops_it() {
    let home = Temp::new("link-inside");
    let away = Temp::new("link-inside-away");
    install(&home, FIRST).unwrap();
    away.write("references/review.md", "Read the rules.\n");
    fs::remove_dir_all(folder(&home).join("references")).unwrap();
    link_stops(
        &home,
        ".claude/skills/precedent/references",
        &away.path().join("references"),
    );
}

#[test]
fn a_broken_link_for_a_folder_inside_the_skill_stops_it() {
    let home = Temp::new("broken-inside");
    let away = Temp::new("broken-inside-away");
    install(&home, FIRST).unwrap();
    fs::remove_dir_all(folder(&home).join("references")).unwrap();
    link_stops(
        &home,
        ".claude/skills/precedent/references",
        &away.path().join("references"),
    );
}

#[test]
fn a_linked_file_stops_it() {
    let home = Temp::new("link-file");
    let away = Temp::new("link-file-away");
    install(&home, FIRST).unwrap();
    away.write("review.md", "Read the rules.\n");
    fs::remove_file(folder(&home).join("references/review.md")).unwrap();
    link_stops(
        &home,
        ".claude/skills/precedent/references/review.md",
        &away.path().join("review.md"),
    );
}

#[test]
fn a_broken_link_for_a_file_stops_it() {
    let home = Temp::new("broken-file");
    let away = Temp::new("broken-file-away");
    install(&home, FIRST).unwrap();
    link_stops(
        &home,
        ".claude/skills/precedent/references/examples.md",
        &away.path().join("examples.md"),
    );
}

#[test]
fn a_linked_list_stops_it() {
    let home = Temp::new("link-list");
    let away = Temp::new("link-list-away");
    install(&home, FIRST).unwrap();
    away.write("list.json", read(&home, ".installed.json"));
    fs::remove_file(folder(&home).join(".installed.json")).unwrap();
    link_stops(
        &home,
        ".claude/skills/precedent/.installed.json",
        &away.path().join("list.json"),
    );
    fs::remove_file(folder(&home).join(".installed.json")).unwrap();
    link_stops(
        &home,
        ".claude/skills/precedent/.installed.json",
        &away.path().join("nothing.json"),
    );
}

// Many people link their skills folder from somewhere else, so links above the skill are followed.
#[test]
fn a_linked_folder_above_the_skill_is_followed() {
    for above in [".claude", ".claude/skills"] {
        let home = Temp::new("link-above");
        let away = Temp::new("link-above-away");
        fs::create_dir_all(away.path().join("real")).unwrap();
        fs::create_dir_all(home.path().join(above).parent().unwrap()).unwrap();
        symlink(away.path().join("real"), home.path().join(above)).unwrap();
        assert_eq!(install(&home, FIRST).unwrap(), INSTALLED);
        assert_eq!(read(&home, "SKILL.md"), "Version 1.\n");
        assert_eq!(install(&home, FIRST).unwrap(), CURRENT);
        assert!(
            fs::symlink_metadata(home.path().join(above))
                .unwrap()
                .is_symlink()
        );
    }
}

#[test]
fn a_link_above_that_leads_nowhere_is_named() {
    let home = Temp::new("broken-above");
    let away = Temp::new("broken-above-away");
    fs::create_dir_all(home.path().join(".claude")).unwrap();
    let target = away.path().join("nothing");
    symlink(&target, home.path().join(".claude/skills")).unwrap();
    stops(
        &home,
        FIRST,
        &format!(
            "can't write ~/.claude/skills/precedent: ~/.claude/skills is a link to {}, which doesn't exist. Fix that, then run precedent skill install again.",
            target.display()
        ),
    );
    assert!(!target.exists());
}

// A second file can't be written here, because the first one has its folder's name.
#[test]
fn a_first_install_that_fails_leaves_nothing_behind() {
    let home = Temp::new("first-fails");
    let said = install(&home, &[("a", "one\n"), ("a/b", "two\n")]).unwrap_err();
    assert!(
        said.starts_with("can't write ~/.claude/skills/precedent/a"),
        "{said}"
    );
    assert!(
        said.ends_with("Fix that, then run precedent skill install again."),
        "{said}"
    );
    // Nothing is left, so nothing is said to have changed.
    assert!(!said.contains("already updated"), "{said}");
    assert_eq!(snapshot(home.path()), BTreeMap::new());
}

#[test]
fn a_write_that_fails_says_where_and_leaves_no_temporary_file() {
    let home = Temp::new("cant-write");
    install(&home, FIRST).unwrap();
    let references = folder(&home).join("references");
    let allow = |mode| fs::set_permissions(&references, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let said = install(&home, SECOND).unwrap_err();
    allow(0o700);
    assert!(
        said.starts_with("can't write ~/.claude/skills/precedent/references/"),
        "{said}"
    );
    assert!(
        said.ends_with(". Fix that, then run precedent skill install again."),
        "{said}"
    );
    assert!(!said.contains("already updated"), "{said}");
    let names: Vec<String> = snapshot(&references).into_keys().collect();
    assert_eq!(names, ["review.md"]);
    // The next run finishes the job.
    assert_eq!(install(&home, SECOND).unwrap(), UPDATED);
}

/// Takes away the right to write in a folder of the skill, for one install.
fn install_with_read_only(home: &Temp, folder_name: &str, files: Files) -> String {
    let path = folder(home).join(folder_name);
    let allow = |mode| fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let said = install(home, files);
    allow(0o700);
    said.unwrap_err()
}

/// Two folders, so one file can be written before another fails.
const OLD_SET: Files = &[
    ("SKILL.md", "Version 1.\n"),
    ("more/a.md", "A.\n"),
    ("references/review.md", "Read the rules.\n"),
    ("references/old.md", "Old.\n"),
];
const NEW_SET: Files = &[
    ("SKILL.md", "Version 2.\n"),
    ("more/a.md", "A, rewritten.\n"),
    ("references/review.md", "Read all the rules.\n"),
];

// The version in SKILL.md is how an agent tells the skill is current, so it changes only once the
// other files have (§24). Nothing already updated is taken back, and the message says so.
#[test]
fn a_failed_update_leaves_the_old_version_and_says_what_changed() {
    let home = Temp::new("update-fails");
    install(&home, OLD_SET).unwrap();
    let said = install_with_read_only(&home, "references", NEW_SET);
    assert!(
        said.starts_with("can't write ~/.claude/skills/precedent/references/review.md: "),
        "{said}"
    );
    assert!(
        said.ends_with(
            ". Some files were already updated. Fix that, then run precedent skill install again."
        ),
        "{said}"
    );
    assert_eq!(read(&home, "more/a.md"), "A, rewritten.\n");
    assert_eq!(read(&home, "SKILL.md"), "Version 1.\n");
    // A dropped file goes only after the new ones are in.
    assert_eq!(read(&home, "references/old.md"), "Old.\n");
    assert_eq!(install(&home, NEW_SET).unwrap(), UPDATED);
    assert!(!folder(&home).join("references/old.md").exists());
}

// On a Mac both names are one file, so removing the old name would remove what was just written.
#[test]
fn a_file_renamed_only_by_letter_case_is_kept() {
    let home = Temp::new("case");
    install(&home, &[("references/Rev.md", "Same.\n")]).unwrap();
    let old = folder(&home).join("references/Rev.md");
    let new = folder(&home).join("references/rev.md");
    // A disk that ignores letter case has one file under both names. On any other, such as CI's,
    // a hard link makes it so, or nothing here could fail.
    if !new.exists() {
        fs::hard_link(&old, &new).unwrap();
    }
    let renamed: Files = &[("references/rev.md", "Same.\n")];
    install(&home, renamed).unwrap();
    assert!(old.exists(), "the old name of the one file was removed");
    assert_eq!(read(&home, "references/rev.md"), "Same.\n");
    assert_eq!(install(&home, renamed).unwrap(), CURRENT);
}

// A link that has nothing to do with the skill's files is left alone (§24).
#[test]
fn an_unrelated_link_in_the_folder_is_left_alone() {
    let home = Temp::new("own-link");
    let away = Temp::new("own-link-away");
    away.write("notes.md", "Mine.\n");
    install(&home, FIRST).unwrap();
    let link = folder(&home).join("references/mine");
    symlink(away.path(), &link).unwrap();
    assert_eq!(
        install(&home, SECOND).unwrap(),
        updated_beside("references/mine")
    );
    assert_eq!(fs::read_link(&link).unwrap(), away.path());
    let notes = fs::read_to_string(away.path().join("notes.md")).unwrap();
    assert_eq!(notes, "Mine.\n");
}

// New text is written beside the file and renamed over it, so a file is never half written. A
// read-only file shows which happened: renaming over it works, and writing into it doesn't.
#[test]
fn a_file_is_replaced_and_never_written_into() {
    let home = Temp::new("replaced");
    install(&home, FIRST).unwrap();
    let review = folder(&home).join("references/review.md");
    fs::set_permissions(review, fs::Permissions::from_mode(0o400)).unwrap();
    assert_eq!(install(&home, SECOND).unwrap(), UPDATED);
    assert_eq!(read(&home, "references/review.md"), "Read all the rules.\n");
}

// Opening a named pipe waits for a writer that never comes.
#[test]
fn a_named_pipe_stops_the_install_and_is_never_opened() {
    let home = Temp::new("pipe");
    install(&home, FIRST).unwrap();
    let pipe = folder(&home).join("references/review.md");
    fs::remove_file(&pipe).unwrap();
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let (send, answer) = mpsc::channel();
    let at = home.path().to_path_buf();
    std::thread::spawn(move || send.send(skill::install(&at, FIRST)));
    let said = answer
        .recv_timeout(Duration::from_secs(10))
        .expect("the install opened the pipe and is waiting on it");
    assert_eq!(said, Err(edited(&["references/review.md"])));
    assert!(fs::symlink_metadata(&pipe).unwrap().file_type().is_fifo());
}

// Nor is a pipe opened to see what an unlisted folder holds.
#[test]
fn a_named_pipe_in_a_folder_with_no_list_is_never_opened() {
    let home = Temp::new("pipe-no-list");
    let pipe = folder(&home).join("SKILL.md");
    fs::create_dir_all(folder(&home)).unwrap();
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let (send, answer) = mpsc::channel();
    let at = home.path().to_path_buf();
    std::thread::spawn(move || send.send(skill::install(&at, FIRST)));
    let said = answer
        .recv_timeout(Duration::from_secs(10))
        .expect("the install opened the pipe and is waiting on it");
    assert_eq!(said, Err(LOOK_FIRST.to_string()));
}

// The cause is permission, so it isn't said that the contents are unknown.
#[test]
fn a_list_or_folder_that_cant_be_read_says_so() {
    let home = Temp::new("unreadable");
    install(&home, FIRST).unwrap();
    let list = folder(&home).join(".installed.json");
    for (path, mode) in [(folder(&home), 0o755), (list, 0o644)] {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let said = install(&home, SECOND);
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(
            said,
            Err("can't read ~/.claude/skills/precedent/.installed.json: permission denied. Fix that, then run precedent skill install again.".to_string()),
            "{path:?}"
        );
    }
}

#[test]
fn a_file_in_place_of_a_folder_above_the_skill_is_named() {
    for above in [".claude", ".claude/skills"] {
        let home = Temp::new("file-above");
        home.write(above, "Mine.\n");
        stops(
            &home,
            FIRST,
            &format!(
                "can't write ~/.claude/skills/precedent: ~/{above} isn't a folder. Fix that, then run precedent skill install again."
            ),
        );
    }
}

// The skill goes in the home folder, so it doesn't matter where this is run from.
#[test]
fn a_deleted_current_folder_doesnt_stop_it() {
    let home = Temp::new("deleted-cwd");
    let cwd = home.path().join("gone");
    fs::create_dir(&cwd).unwrap();
    let out = Command::new("sh")
        .args([
            "-c",
            "cd \"$1\" && rmdir \"$1\" && \"$2\" skill install",
            "sh",
        ])
        .arg(&cwd)
        .arg(env!("CARGO_BIN_EXE_precedent"))
        .env("HOME", home.path())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), INSTALLED);
}

// Only the skill's own folder is written to (§24).
#[test]
fn a_neighbouring_skill_is_untouched_after_every_outcome() {
    let home = Temp::new("neighbour");
    home.write(".claude/skills/other/SKILL.md", "Other.\n");
    let other = home.path().join(".claude/skills/other");
    let before = snapshot(&other);
    assert_eq!(install(&home, FIRST).unwrap(), INSTALLED);
    assert_eq!(install(&home, FIRST).unwrap(), CURRENT);
    assert_eq!(install(&home, SECOND).unwrap(), UPDATED);
    put(&home, "SKILL.md", "Mine.\n");
    assert_eq!(install(&home, SECOND).unwrap_err(), edited(&["SKILL.md"]));
    assert_eq!(snapshot(&other), before);
}

// `HOME` is read as written. Nothing asks the system where the home folder is (§24).
#[test]
fn home_must_name_a_folder() {
    let there = Temp::new("home");
    there.write("file", "");
    let value = |p: PathBuf| Some(p.into_os_string());
    assert_eq!(
        skill::home_folder(value(there.path().to_path_buf())),
        Ok(there.path().to_path_buf())
    );
    for bad in [
        None,
        Some(OsString::new()),
        Some(OsString::from("src")),
        Some(OsString::from(".")),
        value(there.path().join("nothing")),
        value(there.path().join("file")),
    ] {
        assert_eq!(
            skill::home_folder(bad.clone()),
            Err("HOME isn't set to a folder, so there is nowhere to install the skill. Set HOME to your home folder, then run this again.".to_string()),
            "{bad:?}"
        );
    }
}

/// Runs `precedent skill install` with `HOME` set to `home`, from the folder `cwd`.
fn command(cwd: &Temp, home: &Path) -> common::Run {
    run_with_home(cwd.path(), &["skill", "install"], home)
}

#[test]
fn the_command_installs_the_bundled_skill() {
    let home = Temp::new("command");
    let first = command(&home, home.path());
    assert_eq!(
        (first.code, first.out.as_str(), first.err.as_str()),
        (0, INSTALLED, "")
    );
    let start = read(&home, "SKILL.md");
    let version = concat!("precedent ", env!("CARGO_PKG_VERSION"));
    assert!(start.contains(version), "{version}");
    let again = command(&home, home.path());
    assert_eq!((again.code, again.out.as_str()), (0, CURRENT));
}

#[test]
fn a_stop_is_said_on_standard_error_and_exits_2() {
    let home = Temp::new("command-stop");
    command(&home, home.path());
    put(&home, "SKILL.md", "Mine.\n");
    let run = command(&home, home.path());
    assert_eq!((run.code, run.out.as_str()), (2, ""));
    assert_eq!(run.err, format!("precedent: {}\n", edited(&["SKILL.md"])));
    assert_eq!(read(&home, "SKILL.md"), "Mine.\n");
}

const NO_HOME: &str = "precedent: HOME isn't set to a folder, so there is nowhere to install the skill. Set HOME to your home folder, then run this again.\n";

#[test]
fn a_home_that_isnt_a_folder_writes_nothing() {
    let cwd = Temp::new("bad-home");
    cwd.write("file", "");
    fs::create_dir(cwd.path().join("here")).unwrap();
    let before = snapshot(cwd.path());
    let file = cwd.path().join("file");
    let missing = cwd.path().join("nothing");
    // A relative `HOME` would write into the folder this was run from.
    for home in [Path::new(""), Path::new("here"), &file, &missing] {
        let run = command(&cwd, home);
        assert_eq!(
            (run.code, run.out.as_str(), run.err.as_str()),
            (2, "", NO_HOME),
            "{home:?}"
        );
        assert_eq!(snapshot(cwd.path()), before, "{home:?}");
    }
}

// Without `HOME` the system would still name the real home folder, so nothing may ask it.
#[test]
fn an_unset_home_writes_nothing() {
    // Checked before the binary runs, so a change to how it finds `HOME` can't reach a real one.
    assert!(
        !include_str!("../src/skill.rs").contains("home_dir("),
        "skill install must read the HOME variable itself"
    );
    let cwd = Temp::new("no-home");
    let out = Command::new(env!("CARGO_BIN_EXE_precedent"))
        .args(["skill", "install"])
        .current_dir(cwd.path())
        .env_remove("HOME")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&out.stderr), NO_HOME);
    assert_eq!(snapshot(cwd.path()), BTreeMap::new());
}

/// What is said about files in the folder that aren't the skill's, after the line about the skill.
fn others(said: &str) -> Vec<&str> {
    said.lines()
        .skip_while(|l| *l != "Not part of the skill, and left alone")
        .skip(1)
        .map(str::trim)
        .collect()
}

#[test]
fn files_that_are_not_part_of_the_skill_are_named_and_left_alone() {
    let home = Temp::new("skill-others");
    install(&home, FIRST).unwrap();
    put(&home, "scripts/setup.sh", "made up\n");
    put(&home, ".DS_Store", "");
    put(&home, "references/.DS_Store", "");
    let elsewhere = Temp::new("skill-elsewhere");
    elsewhere.write("inside.md", "made up\n");
    symlink(elsewhere.path(), folder(&home).join("linked")).unwrap();
    let before = snapshot(home.path());
    let said = install(&home, FIRST).unwrap();
    assert!(said.starts_with(CURRENT), "{said}");
    assert_eq!(
        others(&said),
        [
            "~/.claude/skills/precedent/linked",
            "~/.claude/skills/precedent/scripts/setup.sh",
        ],
        "{said}"
    );
    assert_eq!(snapshot(home.path()), before);

    // The command exits 0 with them there, and says the same.
    let ran = run_with_home(home.path(), &["skill", "install"], home.path());
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
    assert!(ran.out.contains("scripts/setup.sh"), "{}", ran.out);
    assert_eq!(read(&home, "scripts/setup.sh"), "made up\n");
}

#[test]
fn a_long_list_of_other_files_is_shortened_and_shown_as_text() {
    let home = Temp::new("skill-many");
    install(&home, FIRST).unwrap();
    put(&home, "a\u{1b}[31m\n::x", "");
    for n in 10..24 {
        put(&home, &format!("extra{n}.md"), "");
    }
    let said = install(&home, FIRST).unwrap();
    let named = others(&said);
    assert_eq!(named.len(), 11, "{said}");
    assert_eq!(named[10], "and 5 more", "{said}");
    assert!(named[0].ends_with("a\\u{1b}[31m\\u{a}::x"), "{said}");
}

#[test]
fn a_folder_that_cannot_be_read_does_not_fail_the_install() {
    let home = Temp::new("skill-shut");
    install(&home, FIRST).unwrap();
    put(&home, "shut/a.md", "");
    let shut = folder(&home).join("shut");
    let lock = |mode| fs::set_permissions(&shut, fs::Permissions::from_mode(mode)).unwrap();
    lock(0o000);
    let said = install(&home, FIRST);
    lock(0o755);
    let said = said.unwrap();
    assert_eq!(
        others(&said),
        ["~/.claude/skills/precedent/shut/ (can't be read)"],
        "{said}"
    );
}
