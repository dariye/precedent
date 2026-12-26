//! The release setup (§17): what starts a release, what it may do, and when it publishes to
//! crates.io. Nothing here releases or publishes anything.

mod common;

use common::Temp;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn repo_file(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The lines indented under `header`, which is matched as a whole line.
fn block(text: &str, header: &str) -> Vec<String> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut lines = text.lines().skip_while(|l| *l != header);
    let outer = indent(lines.next().unwrap_or_else(|| panic!("no line {header:?}")));
    lines
        .take_while(|l| l.trim().is_empty() || indent(l) > outer)
        .filter(|l| !l.trim().is_empty())
        .map(str::to_string)
        .collect()
}

/// Every workflow in `.github/workflows`, by name, so a new one is checked too. GitHub runs
/// only `.yml` and `.yaml` files there, so other files, such as a Mac's `.DS_Store`, are left.
fn workflows() -> Vec<(String, String)> {
    let folder = ".github/workflows";
    let mut all: Vec<(String, String)> =
        fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| {
                let name = name.to_lowercase();
                name.ends_with(".yml") || name.ends_with(".yaml")
            })
            .map(|name| {
                let text = repo_file(&format!("{folder}/{name}"));
                (name, text)
            })
            .collect();
    all.sort();
    all
}

#[test]
fn no_workflow_publishes_on_its_own() {
    let mut names = Vec::new();
    for (name, text) in workflows() {
        // A comment at the edge of a line would otherwise end the `on:` block early.
        let text: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .map(|l| format!("{l}\n"))
            .collect();
        let on = block(&text, "on:");
        // What comes directly under `on:`. ci.yml and precedent.yml are taken whole, so a tag
        // can't be added to them.
        let events: Vec<&str> = on
            .iter()
            .map(String::as_str)
            .filter(|l| !l.starts_with("   "))
            .collect();
        match name.as_str() {
            "ci.yml" | "precedent.yml" => assert_eq!(
                on,
                ["  pull_request:", "  push:", "    branches: [main]"],
                "{name}"
            ),
            "publish-crates.yml" => assert_eq!(events, ["  workflow_call:"], "{name}"),
            "release.yml" => assert_eq!(events, ["  workflow_dispatch:"], "{name}"),
            _ => panic!("{name} is new: say here what may start it"),
        }
        names.push(name);
    }
    assert_eq!(
        names,
        [
            "ci.yml",
            "precedent.yml",
            "publish-crates.yml",
            "release.yml"
        ]
    );
}

#[test]
fn every_action_is_pinned_to_a_commit() {
    for (name, text) in workflows() {
        for line in text.lines() {
            let line = line.trim().trim_start_matches("- ");
            let Some(action) = line.strip_prefix("uses:") else {
                continue;
            };
            let action = action.trim().trim_matches(['"', '\'']);
            // This repo's own workflows, which run at the same commit.
            if action.starts_with("./") || action.starts_with("$/") {
                continue;
            }
            let pin = action.rsplit('@').next().unwrap();
            assert!(
                pin.len() == 40 && pin.chars().all(|c| c.is_ascii_hexdigit()),
                "{name}: {action}"
            );
        }
    }
}

/// The four builds the README promises. A lost target fails nothing else: release.yml doesn't
/// name them.
#[test]
fn a_release_builds_for_mac_and_linux_on_both_chips() {
    let config: toml::Table = repo_file("dist-workspace.toml").parse().unwrap();
    let mut targets: Vec<&str> = config["dist"]["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    targets.sort();
    assert_eq!(
        targets,
        [
            "aarch64-apple-darwin",
            "aarch64-unknown-linux-musl",
            "x86_64-apple-darwin",
            "x86_64-unknown-linux-musl",
        ]
    );
}

/// What the README says about building it is what Cargo and the compiler hold people to.
#[test]
fn the_readme_names_the_oldest_rust_and_the_systems() {
    let manifest: toml::Table = repo_file("Cargo.toml").parse().unwrap();
    let oldest = manifest["package"]["rust-version"].as_str().unwrap();
    let readme = repo_file("README.md");
    assert!(
        readme.contains(&format!("Rust {oldest} or newer")),
        "{oldest}"
    );
    assert!(readme.contains("Mac and Linux only"));
    let lib = repo_file("src/lib.rs");
    assert!(lib.contains("#[cfg(not(any(target_os = \"macos\", target_os = \"linux\")))]"));
    assert!(lib.contains("compile_error!(\"precedent runs on Mac and Linux only for now.\");"));
}

/// The user wants Cargo first. The others are for people without Rust.
#[test]
fn the_install_part_leads_with_cargo() {
    let readme = repo_file("README.md");
    let install = readme.split("\n## Install\n").nth(1).unwrap();
    let install = install.split("\n## ").next().unwrap();
    let at = |what: &str| install.find(what).unwrap_or_else(|| panic!("no {what}"));
    let cargo = at("cargo install precedent --locked");
    for other in ["precedent-installer.sh", "brew install", "mise use"] {
        assert!(cargo < at(other), "{other} comes before cargo install");
    }
}

/// With this setting, `dist generate --check` passes on an edited release.yml.
#[test]
fn dist_checks_the_release_workflow() {
    let config: toml::Table = repo_file("dist-workspace.toml").parse().unwrap();
    assert!(config["dist"].get("allow-dirty").is_none());
    let manifest: toml::Table = repo_file("Cargo.toml").parse().unwrap();
    // Cargo.toml needs no dist table, but one could hold the setting too.
    let metadata = manifest["package"]
        .get("metadata")
        .and_then(|m| m.get("dist"));
    assert!(metadata.and_then(|d| d.get("allow-dirty")).is_none());
}

#[test]
fn the_crates_io_job_gets_only_what_it_needs() {
    let workflow = repo_file(".github/workflows/release.yml");
    let job = block(&workflow, "  custom-publish-crates:").join("\n");
    let mut permissions = block(&job, "    permissions:");
    permissions.sort();
    assert_eq!(
        permissions,
        [
            "      \"contents\": \"read\"",
            "      \"id-token\": \"write\""
        ]
    );
}

#[test]
fn the_package_holds_the_skill_and_the_licences() {
    let manifest: toml::Table = repo_file("Cargo.toml").parse().unwrap();
    let include: Vec<&str> = manifest["package"]["include"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for wanted in ["/src/**", "/skill/**", "/README.md", "/LICENSE-*"] {
        assert!(include.contains(&wanted), "{wanted} is not in {include:?}");
    }
    assert_eq!(
        manifest["package"]["license"].as_str(),
        Some("MIT OR Apache-2.0")
    );
    for licence in ["LICENSE-MIT", "LICENSE-APACHE"] {
        assert!(!repo_file(licence).is_empty());
    }
}

/// Runs the step that decides whether to publish, with a stand-in for `curl` that answers
/// with `status` and `index`. Returns whether it passed, what it set, and what it said.
fn decide(publish: &str, status: &str, index: &str) -> (bool, bool, String) {
    let workflow = repo_file(".github/workflows/publish-crates.yml");
    let lines = block(&workflow, "        run: |");
    let script: String = lines
        .iter()
        .map(|l| format!("{}\n", l.strip_prefix("          ").unwrap()))
        .collect();

    let dir = Temp::new("decide");
    dir.write(
        "Cargo.toml",
        format!("[package]\nname = \"precedent\"\nversion = \"0.2.0\"\n{publish}"),
    );
    dir.write("src/main.rs", "fn main() {}\n");
    dir.write("index.json", index);
    dir.write(
        "bin/curl",
        format!(
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = -o ]; then cat index.json > \"$2\"; shift; fi\n  shift\ndone\nprintf '%s' '{status}'\n"
        ),
    );
    let curl = dir.path().join("bin/curl");
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir(dir.path().join("temp")).unwrap();
    dir.write("output", "");

    let path = format!(
        "{}:{}",
        dir.path().join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    // `bash -e` is how GitHub runs a step that names no shell.
    let out = Command::new("bash")
        .args(["-e", "-c", &script])
        .current_dir(dir.path())
        .env("PATH", path)
        .env("RUNNER_TEMP", dir.path().join("temp"))
        .env("GITHUB_OUTPUT", dir.path().join("output"))
        .output()
        .unwrap();
    let set = fs::read_to_string(dir.path().join("output")).unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    (out.status.success(), set == "publish=yes\n", said)
}

#[test]
fn crates_io_is_left_alone_while_publish_is_false() {
    let (passed, publishes, said) = decide("publish = false\n", "200", "");
    assert!(passed && !publishes, "{said}");
    assert!(said.contains("publish = false"), "{said}");
}

#[test]
fn the_first_version_is_published_by_hand() {
    let (passed, publishes, said) = decide("", "404", "");
    assert!(passed && !publishes, "{said}");
    assert!(said.contains("docs/releasing.md"), "{said}");
}

#[test]
fn a_version_already_on_crates_io_is_not_published_again() {
    let (passed, publishes, said) = decide("", "200", "{\"vers\":\"0.2.0\"}\n");
    assert!(passed && !publishes, "{said}");
    assert!(said.contains("already"), "{said}");
}

#[test]
fn a_new_version_is_published() {
    let (passed, publishes, said) = decide("", "200", "{\"vers\":\"0.1.0\"}\n");
    assert!(passed && publishes, "{said}");
}

#[test]
fn an_unclear_answer_from_crates_io_stops_the_release_job() {
    let (passed, publishes, said) = decide("", "503", "");
    assert!(!passed && !publishes, "{said}");
    assert!(said.contains("503"), "{said}");
}
