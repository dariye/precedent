#![allow(dead_code)]
//! Helpers shared by the test files: temporary folders, copying, running the binary.

pub mod world;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A temporary folder that is removed when it goes out of scope.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new(tag: &str) -> Temp {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("precedent-{}-{tag}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
    pub fn write(&self, rel: &str, content: impl AsRef<[u8]>) {
        let full = self.0.join(rel);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
}

/// Copies a folder, keeping links as links.
pub fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        let kind = entry.file_type().unwrap();
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path()).unwrap(), target).unwrap();
        } else if kind.is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The indented lines under a heading, with each run of spaces as one, so a test states the
/// facts and not the column widths.
pub fn under(out: &str, heading: &str) -> Vec<String> {
    out.lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// What `check` scanned, one row for each path.
pub fn scanned_rows(out: &str) -> Vec<String> {
    under(out, "Scanned")
}

pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// Runs the real binary in `cwd` with a clean home, so the user's own git config can't change a result.
pub fn run(cwd: &Path, args: &[&str]) -> Run {
    run_with_home(cwd, args, &std::env::temp_dir().join("precedent-no-home"))
}

fn find_tool(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} is needed for tests"))
}

/// A pinned `PATH` folder holding only `git` and `sh`, so host `bd` or `brew` is never seen.
fn pinned_tools() -> Temp {
    use std::sync::OnceLock;
    static FOUND: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    let (git, sh) = FOUND.get_or_init(|| (find_tool("git"), find_tool("sh")));
    let tools = Temp::new("tools");
    std::os::unix::fs::symlink(git, tools.path().join("git")).unwrap();
    std::os::unix::fs::symlink(sh, tools.path().join("sh")).unwrap();
    tools
}

pub fn run_with_home(cwd: &Path, args: &[&str], home: &Path) -> Run {
    let tools = pinned_tools();
    let out = Command::new(env!("CARGO_BIN_EXE_precedent"))
        .args(args)
        .current_dir(cwd)
        .env("PATH", tools.path())
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    Run {
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}
