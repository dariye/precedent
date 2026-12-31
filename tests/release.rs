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

/// Each `run: |` script in a file, without its indent.
fn scripts(text: &str) -> Vec<String> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut found = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() != "run: |" {
            continue;
        }
        let mut script = String::new();
        while let Some(next) = lines.peek() {
            if !next.trim().is_empty() && indent(next) <= indent(line) {
                break;
            }
            let next = lines.next().unwrap();
            script.push_str(next.get(indent(line) + 2..).unwrap_or_default());
            script.push('\n');
        }
        found.push(script);
    }
    found
}

/// Runs one step as GitHub does, with stand-ins that print what a hostile repo could put in the
/// output and exit with `code`. Returns how it ended, what went to the log and to the summary.
fn step(script: &str, code: i32) -> (i32, String, String) {
    let dir = Temp::new("step");
    let stand_in = format!(
        "#!/bin/sh\nprintf '%s\\n' '::error::spoof' '````' '::warning::spoof'\nexit {code}\n"
    );
    for name in ["cargo", "precedent"] {
        dir.write(&format!("bin/{name}"), &stand_in);
        let path = dir.path().join("bin").join(name);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir.write("summary", "");
    let path = format!(
        "{}:{}",
        dir.path().join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let out = Command::new("bash")
        .args(["-e", "-c", script])
        .current_dir(dir.path())
        .env("PATH", path)
        .env("GITHUB_STEP_SUMMARY", dir.path().join("summary"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        fs::read_to_string(dir.path().join("summary")).unwrap(),
    )
}

/// What `check` and `impact` print holds names from the repo, so CI reads no command in it. The
/// workflow here and the one in the docs are the same in this.
#[test]
fn ci_reads_no_command_in_what_precedent_prints() {
    let workflow = repo_file(".github/workflows/precedent.yml");
    let docs = repo_file("docs/setup.md");
    let docs = docs.split("```yaml\nname: precedent\n").nth(1).unwrap();
    let docs = docs.split("\n```\n").next().unwrap();
    for (name, text) in [
        ("precedent.yml", workflow.as_str()),
        ("docs/setup.md", docs),
    ] {
        let steps: Vec<String> = scripts(text)
            .into_iter()
            .filter(|s| s.contains(" impact") || s.contains(" check"))
            .collect();
        assert_eq!(steps.len(), 2, "{name}: {steps:?}");
        for script in &steps {
            let impact = script.contains(" impact");
            for code in [0, 1] {
                let (ended, log, summary) = step(script, code);
                // Listing what to reread never fails the job, and the check still does.
                assert_eq!(ended, if impact { 0 } else { code }, "{name}: {script}");
                let lines: Vec<&str> = log.lines().collect();
                let token = lines[0]
                    .strip_prefix("::stop-commands::")
                    .unwrap_or_else(|| panic!("{name} starts with no stop: {log}"));
                assert!(token.len() >= 32, "{name}: {token}");
                assert_eq!(*lines.last().unwrap(), format!("::{token}::"), "{name}");
                assert!(!summary.contains(token), "{name}: {summary}");
                if impact {
                    assert!(summary.starts_with("`````text\n"), "{name}: {summary}");
                    assert!(summary.ends_with("\n`````\n"), "{name}: {summary}");
                }
            }
        }
    }
}

/// The jobs of a workflow, by name, each with its lines.
fn jobs(text: &str) -> Vec<(String, String)> {
    let under = block(text, "jobs:");
    let names: Vec<&str> = under
        .iter()
        .filter(|l| l.starts_with("  ") && !l.starts_with("   ") && l.ends_with(':'))
        .map(String::as_str)
        .collect();
    names
        .iter()
        .map(|header| {
            let name = header.trim().trim_end_matches(':').to_string();
            (name, block(text, header).join("\n"))
        })
        .collect()
}

/// A token that stands for this repo goes to the job that signs the release's files and the one
/// that publishes the crate. Neither builds anything.
#[test]
fn only_the_jobs_that_sign_and_publish_can_get_an_identity_token() {
    let mut with = Vec::new();
    for (name, text) in workflows() {
        let before_jobs = text.split("\njobs:\n").next().unwrap();
        assert!(!before_jobs.contains("id-token"), "{name}: {before_jobs}");
        for (job, lines) in jobs(&text) {
            if lines.contains("id-token") {
                with.push(format!("{name} {job}"));
            }
        }
    }
    assert_eq!(
        with,
        [
            "publish-crates.yml publish",
            "release.yml host",
            "release.yml custom-publish-crates",
        ]
    );
}

/// The archives and the install script are signed where they are collected, so a person can check
/// that GitHub built what they downloaded.
#[test]
fn a_release_attests_its_files() {
    let workflow = repo_file(".github/workflows/release.yml");
    let host = block(&workflow, "  host:").join("\n");
    assert!(host.contains("uses: actions/attest@"), "{host}");
    assert!(host.contains("\"attestations\": \"write\""), "{host}");
}

// Publishing compiles every dependency unless it is told not to, with the token at hand.
#[test]
fn the_crate_is_built_apart_from_the_token_that_publishes_it() {
    let workflow = repo_file(".github/workflows/publish-crates.yml");
    let verify = block(&workflow, "  verify:").join("\n");
    assert!(verify.contains("cargo package --locked"), "{verify}");
    assert!(!verify.contains("id-token"), "{verify}");
    let publish = block(&workflow, "  publish:").join("\n");
    assert!(publish.contains("needs: verify"), "{publish}");
    assert!(
        publish.contains("cargo publish --locked --no-verify"),
        "{publish}"
    );
}

// Only `publish` runs in the `release` environment, which GitHub limits to `main`, and which
// crates.io checks on the identity token once its trusted publisher names `release` too. `verify`
// compiles dependencies and gets no environment.
#[test]
fn only_the_publish_job_uses_the_release_environment() {
    let workflow = repo_file(".github/workflows/publish-crates.yml");
    let has_env_key = |line: &str| {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            return false;
        }
        let Some((key, _)) = trimmed.split_once(':') else {
            return false;
        };
        key.trim().trim_matches(['"', '\'']) == "environment"
    };
    let before_jobs = workflow.split("\njobs:\n").next().unwrap();
    assert!(
        !before_jobs.lines().any(has_env_key),
        "workflow header must name no environment:\n{before_jobs}"
    );

    let found = jobs(&workflow);
    let names: Vec<&str> = found.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["verify", "publish"]);

    let (_, verify) = &found[0];
    assert!(
        !verify.lines().any(has_env_key),
        "verify must name no environment:\n{verify}"
    );

    let (_, publish) = &found[1];
    let env_lines: Vec<&str> = publish.lines().filter(|l| has_env_key(l)).collect();
    assert_eq!(env_lines, ["    environment: release"], "{publish}");
    let after_env = publish
        .lines()
        .skip_while(|l| *l != "    environment: release")
        .nth(1)
        .unwrap_or("");
    assert!(
        !after_env.starts_with("     "),
        "environment must be a plain name:\n{publish}"
    );
}

// Branch rules tell the two check workflows apart by their job names, and `precedent.yml` uses
// the name `init --ci` writes (§23).
#[test]
fn the_two_check_workflows_have_distinct_job_names() {
    for (file, expected) in [("ci.yml", "ci"), ("precedent.yml", "precedent")] {
        let text = repo_file(&format!(".github/workflows/{file}"));
        let found = jobs(&text);
        let names: Vec<&str> = found.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, [expected], "{file}");
        let (_, body) = &found[0];
        let overrides_name = body.lines().any(|l| {
            l.starts_with("    ")
                && !l.starts_with("     ")
                && !l.trim_start().starts_with('#')
                && l.split_once(':')
                    .is_some_and(|(key, _)| key.trim().trim_matches(['"', '\'']) == "name")
        });
        assert!(!overrides_name, "{file} overrides its job name:\n{body}");
    }
}
