//! A closed world for `init` tests: its own repo, home folder and `PATH`, and no git settings or
//! tools from the machine it runs on. The only `bd` in it is a stand-in.

use super::Temp;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct World {
    _temp: Temp,
    /// The temporary folder, with links resolved, so paths compare equal to what git prints.
    pub root: PathBuf,
}

pub struct Ran {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Ran {
    pub fn both(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

/// Where a tool is on this machine, looked up once per world and linked into its own `PATH`.
fn find(tool: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(tool))
        .find(|p| p.is_file())
}

impl World {
    pub fn new(tag: &str) -> World {
        let temp = Temp::new(tag);
        let root = fs::canonicalize(temp.path()).unwrap();
        for dir in ["home", "tmp", "repo", "tools", "bin", "stub"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("home/.gitconfig"), "").unwrap();
        // The last three are shells a machine may not have.
        let needed = [
            "git", "sh", "env", "mkdir", "mkfifo", "bash", "awk", "sed", "cat", "tail", "dirname",
            "readlink",
        ];
        for tool in needed.into_iter().chain(["dash", "ksh", "zsh"]) {
            match find(tool) {
                Some(found) => symlink(found, root.join("tools").join(tool)).unwrap(),
                None => assert!(!needed.contains(&tool), "{tool} is needed for these tests"),
            }
        }
        symlink(env!("CARGO_BIN_EXE_precedent"), root.join("bin/precedent")).unwrap();
        World { _temp: temp, root }
    }

    pub fn repo(&self) -> PathBuf {
        self.root.join("repo")
    }

    /// A command that sees only this world.
    pub fn command(&self, program: &str, cwd: &Path) -> Command {
        let path = std::env::join_paths(["stub", "bin", "tools"].map(|d| self.root.join(d)));
        let home = self.root.join("home");
        let mut command = Command::new(program);
        command
            .current_dir(cwd)
            .env_clear()
            .env("PATH", path.unwrap())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("TMPDIR", self.root.join("tmp"))
            .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CEILING_DIRECTORIES", &self.root)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester");
        command
    }

    pub fn finish(mut command: Command) -> Ran {
        let out = command.output().unwrap();
        Ran {
            code: out.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&out.stdout).into_owned(),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    pub fn run_in(&self, cwd: &Path, program: &str, args: &[&str]) -> Ran {
        let mut command = self.command(program, cwd);
        command.args(args);
        World::finish(command)
    }

    pub fn git_in(&self, cwd: &Path, args: &[&str]) -> Ran {
        let ran = self.run_in(cwd, "git", args);
        assert_eq!(ran.code, 0, "git {args:?}: {}", ran.both());
        ran
    }

    /// git in the repo, which must work.
    pub fn git(&self, args: &[&str]) -> Ran {
        self.git_in(&self.repo(), args)
    }

    pub fn git_init(&self) {
        self.git(&["init", "-q", "-b", "trunk"]);
        self.keep_still(&self.repo());
    }

    /// Git would otherwise tidy a repo after a commit, while a test compares or copies `.git`.
    pub fn keep_still(&self, repo: &Path) {
        self.git_in(repo, &["config", "maintenance.auto", "false"]);
        self.git_in(repo, &["config", "gc.auto", "0"]);
    }

    pub fn precedent_in(&self, cwd: &Path, args: &[&str]) -> Ran {
        self.run_in(cwd, "precedent", args)
    }

    pub fn init(&self) -> Ran {
        self.precedent_in(&self.repo(), &["init"])
    }

    pub fn write(&self, rel: &str, content: impl AsRef<[u8]>) {
        let full = self.repo().join(rel);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }

    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.repo().join(rel)).unwrap()
    }

    pub fn has(&self, rel: &str) -> bool {
        fs::symlink_metadata(self.repo().join(rel)).is_ok()
    }

    /// Every file, link and folder in the world's repo and home, with its mode and contents.
    pub fn snapshot(&self) -> BTreeMap<PathBuf, (u32, Vec<u8>)> {
        let mut found = BTreeMap::new();
        add(&self.repo(), &mut found);
        add(&self.root.join("home"), &mut found);
        found
    }
}

fn add(path: &Path, found: &mut BTreeMap<PathBuf, (u32, Vec<u8>)>) {
    let meta = fs::symlink_metadata(path).unwrap();
    let content = if meta.is_symlink() {
        fs::read_link(path)
            .unwrap()
            .into_os_string()
            .into_encoded_bytes()
    } else if meta.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            add(&entry.unwrap().path(), found);
        }
        Vec::new()
    } else {
        fs::read(path).unwrap()
    };
    found.insert(path.to_path_buf(), (meta.permissions().mode(), content));
}
