//! Reading open beads for `impact` (§7, §11, §14, §27), and the isolated `bd` environment shared
//! with `init`.
//!
//! A repo's own `.beads` settings can point `bd` at a server or at another project's store, and a
//! link or named pipe inside `.beads` or its database can lead elsewhere or block forever. So
//! precedent inspects `.beads` with `symlink_metadata` first, refuses links, special files and
//! external settings before `bd` is ever started, and runs `bd` from a temporary `0700` folder
//! holding only a three-key `metadata.json` and a link to the verified `embeddeddolt` folder.
//!
//! What this protects against: a repo whose files are hostile when you get it, not a program that
//! is already running as the user and swaps a file between the look and the run.

use crate::citations::{self, Cited};
use crate::git;
use crate::style::visible;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, symlink};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;
pub(crate) const MAX_STDERR_BYTES: u64 = 1024 * 1024;
const MAX_STDOUT_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_LIMIT: Duration = Duration::from_secs(10);
const STOP_GRACE: Duration = Duration::from_millis(500);
pub(crate) const POLL_STEP: Duration = Duration::from_millis(10);

static COUNTER: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
thread_local! {
    static TEST_LIMIT: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
    static TEST_HARNESS: std::cell::RefCell<Option<(PathBuf, PathBuf)>> = const { std::cell::RefCell::new(None) };
}

fn time_limit() -> Duration {
    #[cfg(test)]
    if let Some(limit) = TEST_LIMIT.with(std::cell::Cell::get) {
        return limit;
    }
    DEFAULT_LIMIT
}

fn base_temp_dir() -> PathBuf {
    #[cfg(test)]
    if let Some(tmp) = TEST_HARNESS.with(|h| h.borrow().as_ref().map(|(_, tmp)| tmp.clone())) {
        return tmp;
    }
    std::env::temp_dir()
}

fn bd_program() -> PathBuf {
    #[cfg(test)]
    if let Some(bin) = TEST_HARNESS.with(|h| h.borrow().as_ref().map(|(bin, _)| bin.clone())) {
        return bin;
    }
    PathBuf::from("bd")
}

/// A temporary `0700` folder removed on drop without ever following a link inside it.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new() -> io::Result<TempDir> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = base_temp_dir().join(format!("precedent-bd-{}-{nanos}-{n}", std::process::id()));
        // Fails if it is there already, so it is empty and nobody else's.
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(TempDir(path))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Builds a `bd` command stripped of user `BD_`, `BEADS_`, `DOLT_` and `GIT_` variables, with
/// precedent's git settings (§7), metrics disabled, and `HOME` and `XDG_*` set to `home`.
pub(crate) fn command(home: &Path) -> Command {
    command_for(&bd_program(), home)
}

pub(crate) fn command_for(program: &Path, home: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    // Any of these could point bd, or the git it calls, at files outside the repo.
    for (name, _) in std::env::vars_os() {
        let name_text = name.to_string_lossy();
        if ["BD_", "BEADS_", "DOLT_", "GIT_"]
            .iter()
            .any(|p| name_text.starts_with(p))
        {
            command.env_remove(&name);
        }
    }
    // The git that bd runs gets the settings precedent's own git gets (§7).
    command.env("GIT_CONFIG_COUNT", git::SETTINGS.len().to_string());
    for (n, (key, value)) in git::SETTINGS.iter().enumerate() {
        command.env(format!("GIT_CONFIG_KEY_{n}"), key);
        command.env(format!("GIT_CONFIG_VALUE_{n}"), value);
    }
    command.envs(git::NO_FETCH);
    command.env("BD_DISABLE_METRICS", "1");
    for name in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
    ] {
        command.env(name, home);
    }
    command
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bead {
    pub id: String,
    pub title: String,
}

#[derive(Default)]
pub(crate) struct OpenWork {
    pub by_decision: BTreeMap<String, Vec<Bead>>,
    pub note: Option<String>,
}

enum Why {
    Missing,
    CannotRun,
    Busy,
    Failed(String),
    NotAList,
    Elsewhere,
    Link,
    Unsafe,
}

impl Why {
    fn note(&self) -> String {
        let reason = match self {
            Why::Missing => "bd isn't installed".to_string(),
            Why::CannotRun => "bd couldn't be run".to_string(),
            Why::Busy => "bd was busy for 10 seconds".to_string(),
            Why::Failed(said) => {
                let shown = visible(said);
                let shown = shown.trim_end_matches('.');
                format!("bd failed: {shown}")
            }
            Why::NotAList => "bd printed something else than a list".to_string(),
            Why::Elsewhere => "the beads are kept somewhere else".to_string(),
            Why::Link => "there is a link in the beads folder".to_string(),
            Why::Unsafe => "the beads folder can't be read safely".to_string(),
        };
        format!("Open work wasn't read: {reason}.")
    }
}

struct Store {
    embeddeddolt: PathBuf,
    database: String,
}

enum Look {
    PassOver,
    Found(Store),
    Refuse(Why),
}

/// Open beads citing any of `decisions`. Does nothing when `decisions` is empty.
pub(crate) fn for_decisions(root: &Path, decisions: &[&str]) -> OpenWork {
    if decisions.is_empty() {
        return OpenWork::default();
    }
    let store = match find_store(root) {
        Look::PassOver => return OpenWork::default(),
        Look::Refuse(why) => {
            return OpenWork {
                by_decision: BTreeMap::new(),
                note: Some(why.note()),
            };
        }
        Look::Found(store) => store,
    };
    let wanted: BTreeSet<&str> = decisions.iter().copied().collect();
    match list_beads(&store, &wanted) {
        Ok(by_decision) => OpenWork {
            by_decision,
            note: None,
        },
        Err(why) => OpenWork {
            by_decision: BTreeMap::new(),
            note: Some(why.note()),
        },
    }
}

/// Looks for `.beads` beside `precedent.toml`, then (asking git only if the first was passed over)
/// at the top of the repo, then at the top of the main checkout for a worktree of a non-bare repo.
fn find_store(root: &Path) -> Look {
    match look_at(&root.join(".beads")) {
        Look::PassOver => {}
        done => return done,
    }
    let mut seen = Vec::new();
    seen.push(fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()));
    for folder in git_places(root) {
        let key = fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        match look_at(&folder.join(".beads")) {
            Look::PassOver => {}
            done => return done,
        }
    }
    Look::PassOver
}

/// Repo top and, when in a linked worktree of a non-bare repo, the main checkout. Empty if git is
/// missing or fails.
fn git_places(root: &Path) -> Vec<PathBuf> {
    let run_git = |cwd: &Path, args: &[&str]| -> Option<Vec<String>> {
        let out = git::command(cwd).args(args).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8(out.stdout).ok()?;
        Some(text.lines().map(str::to_string).collect())
    };
    let Some(folders) = run_git(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--git-common-dir",
            "--git-dir",
        ],
    ) else {
        return Vec::new();
    };
    let [top, common, git_dir] = folders.as_slice() else {
        return Vec::new();
    };
    let top = PathBuf::from(top);
    let real = |p: &Path| fs::canonicalize(p).ok();
    let here = real(root).and_then(|r| {
        r.ancestors()
            .find(|a| fs::symlink_metadata(a.join(".git")).is_ok())
            .map(Path::to_path_buf)
    });
    if here.is_none() || real(&top) != here {
        return Vec::new();
    }
    let mut out = vec![top.clone()];
    if git_dir != common
        && let Some(worktrees) = run_git(&top, &["worktree", "list", "--porcelain"])
    {
        let bare = worktrees
            .iter()
            .take_while(|l| !l.is_empty())
            .any(|l| l == "bare");
        let ours = worktrees
            .iter()
            .filter_map(|l| l.strip_prefix("worktree "))
            .any(|w| real(Path::new(w)) == here);
        if ours
            && !bare
            && let Some(main) = worktrees.iter().find_map(|l| l.strip_prefix("worktree "))
        {
            out.push(PathBuf::from(main));
        }
    }
    out
}

/// Inspects one `.beads` path in the six-step order before `bd` is ever run.
fn look_at(beads_dir: &Path) -> Look {
    // 1. `.beads` itself.
    match fs::symlink_metadata(beads_dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Look::PassOver,
        Err(_) => return Look::Refuse(Why::Unsafe),
        Ok(meta) => {
            let kind = meta.file_type();
            if kind.is_symlink() {
                return Look::Refuse(Why::Link);
            }
            if !kind.is_dir() {
                return Look::Refuse(Why::Unsafe);
            }
        }
    }

    // 2. Settings files and `embeddeddolt`, plus any other link in `.beads`.
    let has_redirect = match check_plain_entry(beads_dir, "redirect") {
        Ok(present) => present,
        Err(why) => return Look::Refuse(why),
    };
    let metadata_text = match read_capped_settings(beads_dir, "metadata.json") {
        Ok(text) => text,
        Err(why) => return Look::Refuse(why),
    };
    let config_text = match read_capped_settings(beads_dir, "config.yaml") {
        Ok(text) => text,
        Err(why) => return Look::Refuse(why),
    };
    let config_local_text = match read_capped_settings(beads_dir, "config.local.yaml") {
        Ok(text) => text,
        Err(why) => return Look::Refuse(why),
    };
    let env_text = match read_capped_settings(beads_dir, ".env") {
        Ok(text) => text,
        Err(why) => return Look::Refuse(why),
    };
    let has_embedded = match check_folder_entry(beads_dir, "embeddeddolt") {
        Ok(present) => present,
        Err(why) => return Look::Refuse(why),
    };
    if let Err(why) = check_no_links_in_beads_dir(beads_dir) {
        return Look::Refuse(why);
    }

    // 3. Settings that say the beads are kept somewhere else.
    if has_redirect {
        return Look::Refuse(Why::Elsewhere);
    }
    for yaml in [&config_text, &config_local_text].into_iter().flatten() {
        if yaml_says_elsewhere(yaml) {
            return Look::Refuse(Why::Elsewhere);
        }
    }
    if let Some(ref env) = env_text
        && env_says_elsewhere(env)
    {
        return Look::Refuse(Why::Elsewhere);
    }
    let metadata_obj = match metadata_text {
        Some(ref text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(map)) => {
                if let Err(why) = metadata_check_elsewhere(&map) {
                    return Look::Refuse(why);
                }
                Some(map)
            }
            _ => return Look::Refuse(Why::Unsafe),
        },
        None => None,
    };

    // 4. No `embeddeddolt`: pass over and look in the next place.
    if !has_embedded {
        return Look::PassOver;
    }

    // 5. `metadata.json` object, valid `dolt_database` (in any key case), and `embeddeddolt/<db>` folder.
    let Some(map) = metadata_obj else {
        return Look::Refuse(Why::Unsafe);
    };
    let mut database: Option<&str> = None;
    for (key, val) in &map {
        if key.eq_ignore_ascii_case("dolt_database") {
            let Value::String(s) = val else {
                return Look::Refuse(Why::Unsafe);
            };
            if !valid_database_name(s) || database.is_some_and(|prev| prev != s) {
                return Look::Refuse(Why::Unsafe);
            }
            database = Some(s.as_str());
        }
    }
    let Some(database) = database else {
        return Look::Refuse(Why::Unsafe);
    };
    let embedded = beads_dir.join("embeddeddolt");
    let db_dir = embedded.join(database);
    match fs::symlink_metadata(&db_dir) {
        Ok(meta) => {
            let kind = meta.file_type();
            if kind.is_symlink() {
                return Look::Refuse(Why::Link);
            }
            if !kind.is_dir() {
                return Look::Refuse(Why::Unsafe);
            }
        }
        Err(_) => return Look::Refuse(Why::Unsafe),
    }

    // 6. Everything inside `embeddeddolt`, at any depth, is a plain file or a folder.
    if let Err(why) = walk_embedded(&embedded, &db_dir) {
        return Look::Refuse(why);
    }

    let embeddeddolt = if embedded.is_absolute() {
        embedded
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(embedded),
            Err(_) => return Look::Refuse(Why::Unsafe),
        }
    };
    Look::Found(Store {
        embeddeddolt,
        database: database.to_string(),
    })
}

fn check_plain_entry(dir: &Path, name: &str) -> Result<bool, Why> {
    match fs::symlink_metadata(dir.join(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Why::Unsafe),
        Ok(meta) => {
            let kind = meta.file_type();
            if kind.is_symlink() {
                Err(Why::Link)
            } else if kind.is_file() {
                Ok(true)
            } else {
                Err(Why::Unsafe)
            }
        }
    }
}

fn check_folder_entry(dir: &Path, name: &str) -> Result<bool, Why> {
    match fs::symlink_metadata(dir.join(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Why::Unsafe),
        Ok(meta) => {
            let kind = meta.file_type();
            if kind.is_symlink() {
                Err(Why::Link)
            } else if kind.is_dir() {
                Ok(true)
            } else {
                Err(Why::Unsafe)
            }
        }
    }
}

fn read_capped_settings(dir: &Path, name: &str) -> Result<Option<String>, Why> {
    let path = dir.join(name);
    let meta = match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Why::Unsafe),
        Ok(meta) => meta,
    };
    let kind = meta.file_type();
    if kind.is_symlink() {
        return Err(Why::Link);
    }
    if !kind.is_file() || meta.len() > MAX_SETTINGS_BYTES {
        return Err(Why::Unsafe);
    }
    let file = File::open(&path).map_err(|_| Why::Unsafe)?;
    let open_meta = file.metadata().map_err(|_| Why::Unsafe)?;
    if !open_meta.is_file() || open_meta.len() > MAX_SETTINGS_BYTES {
        return Err(Why::Unsafe);
    }
    let mut bytes = Vec::new();
    file.take(MAX_SETTINGS_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Why::Unsafe)?;
    if bytes.len() as u64 > MAX_SETTINGS_BYTES {
        return Err(Why::Unsafe);
    }
    String::from_utf8(bytes).map(Some).map_err(|_| Why::Unsafe)
}

fn check_no_links_in_beads_dir(beads_dir: &Path) -> Result<(), Why> {
    let entries = fs::read_dir(beads_dir).map_err(|_| Why::Unsafe)?;
    for entry in entries {
        let entry = entry.map_err(|_| Why::Unsafe)?;
        match fs::symlink_metadata(entry.path()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return Err(Why::Unsafe),
            Ok(meta) if meta.file_type().is_symlink() => return Err(Why::Link),
            Ok(_) => {}
        }
    }
    Ok(())
}

fn valid_database_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn walk_embedded(embedded: &Path, db_dir: &Path) -> Result<(), Why> {
    let mut stack = vec![(embedded.to_path_buf(), true)];
    while let Some((dir, required)) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if !required && e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return Err(Why::Unsafe),
        };
        for entry in entries {
            let entry = entry.map_err(|_| Why::Unsafe)?;
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                // Another `bd` writing to embedded Dolt may remove a temporary file mid-walk.
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => return Err(Why::Unsafe),
            };
            let kind = meta.file_type();
            if kind.is_symlink() {
                return Err(Why::Link);
            }
            if kind.is_dir() {
                let must_stay = path == db_dir;
                stack.push((path, must_stay));
            } else if !kind.is_file() {
                return Err(Why::Unsafe);
            }
        }
    }
    match fs::symlink_metadata(db_dir) {
        Ok(meta) if meta.file_type().is_dir() => Ok(()),
        Ok(meta) if meta.file_type().is_symlink() => Err(Why::Link),
        _ => Err(Why::Unsafe),
    }
}

/// Checks `metadata.json`, in any key case, for backend or mode settings that place beads
/// somewhere else.
fn metadata_check_elsewhere(map: &serde_json::Map<String, Value>) -> Result<(), Why> {
    for (key, value) in map {
        let ours = match key.to_ascii_lowercase().as_str() {
            "backend" => "dolt",
            "dolt_mode" => "embedded",
            _ => continue,
        };
        match value {
            Value::Null => {}
            Value::String(s) if s.is_empty() || s.eq_ignore_ascii_case(ours) => {}
            Value::String(_) => return Err(Why::Elsewhere),
            _ => return Err(Why::Unsafe),
        }
    }
    Ok(())
}

/// Whether a YAML settings file names another place for the beads: `db`, `shared-server`, or
/// `mode: server`, in any case and at any depth.
fn yaml_says_elsewhere(text: &str) -> bool {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<String> = text
        .lines()
        .map(|l| strip_yaml_comment(l).to_lowercase())
        .filter(|l| !l.trim().is_empty())
        .collect();
    let keys = ["db", "shared-server", "mode"];
    lines.iter().enumerate().any(|(n, line)| {
        // A quoted key written with escapes could spell any of these.
        if has_escaped_quoted_key(line) {
            return true;
        }
        keys.iter().any(|key| {
            line.match_indices(key).any(|(at, _)| {
                let word = |c: char| c.is_alphanumeric() || c == '-' || c == '_' || c == '/';
                let before = line[..at].chars().next_back();
                if before.is_some_and(word) {
                    return false;
                }
                if before == Some('.') && (*key == "db" || !line[..at].ends_with("dolt.")) {
                    return false;
                }
                let after_key = line[at + key.len()..]
                    .trim_start_matches(['"', '\''])
                    .trim_start();
                let explicit_key = line.trim_start().starts_with('?')
                    || line[..at]
                        .trim_end_matches("dolt.")
                        .trim_end_matches(['"', '\''])
                        .trim_end()
                        .ends_with('?');
                let rest = if let Some(rest) = after_key.strip_prefix(':') {
                    rest
                } else if after_key.is_empty()
                    && explicit_key
                    && let Some(next) = lines.get(n + 1)
                    && let Some(rest) = next.trim_start().strip_prefix(':')
                {
                    rest
                } else {
                    return false;
                };
                let mut raw =
                    strip_yaml_decorators(rest.split([',', '}']).next().unwrap_or("").trim());
                if raw.is_empty()
                    && let Some(next) = lines.get(n + 1)
                {
                    let next_trim =
                        strip_yaml_decorators(next.trim().trim_end_matches([',', '}']).trim());
                    let next_is_key = next_trim.ends_with(':')
                        || next_trim.contains(": ")
                        || next_trim.contains(":\t")
                        || next_trim.starts_with('?');
                    let next_is_end = matches!(next_trim, "" | "---" | "...");
                    if !next_is_key && !next_is_end {
                        raw = next_trim;
                    }
                }
                let quoted = (raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"'))
                    || (raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\''));
                let value = raw.trim_matches(['"', '\'']);
                if value.is_empty() || (!quoted && matches!(value, "~" | "null")) {
                    return false;
                }
                if !quoted && value.starts_with('*') {
                    return true;
                }
                match *key {
                    "mode" => value == "server",
                    "db" => true,
                    _ => !matches!(value, "false" | "no" | "off" | "0"),
                }
            })
        })
    })
}

fn strip_yaml_decorators(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if s.starts_with('&') || s.starts_with('!') {
            match s.find([' ', '\t']) {
                Some(at) => s = &s[at..],
                None => return "",
            }
        } else {
            return s;
        }
    }
}

fn has_escaped_quoted_key(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else if bytes[i] == b'"' {
            let start = i;
            i += 1;
            let mut has_backslash = false;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    has_backslash = true;
                    i = (i + 2).min(bytes.len());
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            if has_backslash {
                let before = line[..start].trim_end();
                let after = line[i..].trim_start();
                if after.starts_with(':')
                    || before.ends_with('?')
                    || (after.is_empty() && line[..start].trim_start().starts_with('?'))
                {
                    return true;
                }
            }
        } else {
            i += 1;
        }
    }
    false
}

/// Whether `.beads/.env`, which `bd` also reads, sends it elsewhere.
fn env_says_elsewhere(text: &str) -> bool {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    text.lines().any(|raw_line| {
        let line = strip_yaml_comment(raw_line).trim();
        let line = line
            .strip_prefix("export")
            .filter(|rest| rest.starts_with([' ', '\t']))
            .unwrap_or(line)
            .trim_start();
        let Some((name, value)) = line.split_once('=') else {
            return false;
        };
        let value = value.trim().trim_matches(['"', '\'']);
        matches!(
            name.trim(),
            "BEADS_DIR" | "BEADS_DOLT_SERVER_MODE" | "BEADS_DOLT_SHARED_SERVER"
        ) && !(matches!(value, "" | "0") || value.eq_ignore_ascii_case("false"))
    })
}

/// Strips a `#` comment when `#` is at the start of the line or preceded by whitespace, outside
/// single or double quotes.
fn strip_yaml_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut prev_space = true;
    for (i, c) in line.char_indices() {
        if let Some(q) = quote {
            if q == '"' && escaped {
                escaped = false;
            } else if q == '"' && c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            prev_space = false;
        } else if c == '"' || c == '\'' {
            quote = Some(c);
            prev_space = false;
        } else if c == '#' && prev_space {
            return &line[..i];
        } else {
            prev_space = c == ' ' || c == '\t';
        }
    }
    line
}

/// Runs `bd` once from an isolated temporary `0700` folder, redirects stdout and stderr to files
/// there, enforces the time limit and byte limits, and matches citations on the four fields.
fn list_beads(store: &Store, wanted: &BTreeSet<&str>) -> Result<BTreeMap<String, Vec<Bead>>, Why> {
    let sig_guard = SignalGuard::install();
    let home = TempDir::new().map_err(|_| Why::CannotRun)?;
    let work = TempDir::new().map_err(|_| Why::CannotRun)?;
    let temp_beads = work.path().join(".beads");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&temp_beads)
        .map_err(|_| Why::CannotRun)?;

    let metadata = serde_json::json!({
        "backend": "dolt",
        "dolt_mode": "embedded",
        "dolt_database": store.database,
    });
    fs::write(temp_beads.join("metadata.json"), metadata.to_string())
        .map_err(|_| Why::CannotRun)?;
    symlink(&store.embeddeddolt, temp_beads.join("embeddeddolt")).map_err(|_| Why::CannotRun)?;

    let out_path = work.path().join("stdout");
    let err_path = work.path().join("stderr");
    let out_file = File::create(&out_path).map_err(|_| Why::CannotRun)?;
    let err_file = File::create(&err_path).map_err(|_| Why::CannotRun)?;

    let mut cmd = command(home.path());
    cmd.args(["list", "--limit", "0", "--json", "--readonly"])
        .current_dir(work.path())
        .env("BEADS_DIR", &temp_beads)
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file));
    if let Some(ceiling) = work.path().parent() {
        cmd.env("GIT_CEILING_DIRECTORIES", ceiling);
    }

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            Why::Missing
        } else {
            Why::CannotRun
        }
    })?;

    let limit = time_limit();
    let started = Instant::now();
    let status = loop {
        let sig = sig_guard.caught();
        if sig != 0 {
            stop_child(&mut child);
            drop(home);
            drop(work);
            sig_guard.restore_and_raise(sig);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= limit {
                    stop_child(&mut child);
                    return Err(Why::Busy);
                }
                thread::sleep(POLL_STEP);
            }
            Err(_) => {
                stop_child(&mut child);
                return Err(Why::CannotRun);
            }
        }
    };
    let sig = sig_guard.caught();
    if sig != 0 {
        drop(home);
        drop(work);
        sig_guard.restore_and_raise(sig);
    }

    if !status.success() {
        let err_bytes = read_up_to(&err_path, MAX_STDERR_BYTES).unwrap_or_default();
        let out_bytes = read_up_to(&out_path, MAX_STDERR_BYTES).unwrap_or_default();
        return Err(Why::Failed(what_bd_said(&err_bytes, &out_bytes, status)));
    }

    let out_bytes = read_strict_max(&out_path, MAX_STDOUT_BYTES)?;
    parse_and_match(&out_bytes, wanted)
}

static CAUGHT_SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn record_signal(sig: libc::c_int) {
    CAUGHT_SIGNAL.store(sig, Ordering::Relaxed);
}

struct SignalSlot {
    sig: libc::c_int,
    installed: bool,
    previous: libc::sigaction,
}

struct SignalState {
    depth: usize,
    slots: [SignalSlot; 3],
}

static SIGNAL_STATE: Mutex<Option<SignalState>> = Mutex::new(None);

/// Catches `SIGINT`, `SIGTERM` and `SIGHUP` while `bd` runs so temporary `precedent-bd-*` folders
/// can be deleted before the signal ends the process.
pub(crate) struct SignalGuard {
    active: bool,
}

impl SignalGuard {
    pub(crate) fn install() -> Self {
        let mut guard = SIGNAL_STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = guard.get_or_insert_with(|| SignalState {
            depth: 0,
            slots: [libc::SIGINT, libc::SIGTERM, libc::SIGHUP].map(|sig| SignalSlot {
                sig,
                installed: false,
                // SAFETY: `sigaction` is a plain C struct safe to zero-initialise before `sigaction()`.
                previous: unsafe { std::mem::zeroed() },
            }),
        });
        if state.depth == 0 {
            CAUGHT_SIGNAL.store(0, Ordering::Relaxed);
            for slot in &mut state.slots {
                // SAFETY: querying the current signal disposition with a null new action is safe.
                let ok =
                    unsafe { libc::sigaction(slot.sig, std::ptr::null(), &mut slot.previous) == 0 };
                if ok && slot.previous.sa_sigaction != libc::SIG_IGN {
                    // SAFETY: zero-initialised `sigaction` populated with `sigemptyset` and a
                    // `extern "C"` handler function pointer that only writes to `AtomicI32`.
                    unsafe {
                        let mut act: libc::sigaction = std::mem::zeroed();
                        libc::sigemptyset(&mut act.sa_mask);
                        act.sa_sigaction = record_signal as *const () as libc::sighandler_t;
                        act.sa_flags = 0;
                        slot.installed = libc::sigaction(slot.sig, &act, &mut slot.previous) == 0;
                    }
                } else {
                    slot.installed = false;
                }
            }
        }
        state.depth += 1;
        Self { active: true }
    }

    pub(crate) fn caught(&self) -> libc::c_int {
        CAUGHT_SIGNAL.load(Ordering::Relaxed)
    }

    fn restore_all() -> bool {
        let mut guard = SIGNAL_STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(state) = guard.as_mut()
            && state.depth > 0
        {
            state.depth -= 1;
            if state.depth == 0 {
                for slot in &mut state.slots {
                    if slot.installed {
                        // SAFETY: restoring the previously saved `sigaction`.
                        unsafe {
                            libc::sigaction(slot.sig, &slot.previous, std::ptr::null_mut());
                        }
                        slot.installed = false;
                    }
                }
                return true;
            }
        }
        false
    }

    fn raise_default(sig: libc::c_int) -> ! {
        // SAFETY: setting `sig` to `SIG_DFL`, unblocking it and raising it terminates the process
        // with the original signal status.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, sig);
            libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
            libc::raise(sig);
        }
        std::process::exit(128i32.saturating_add(sig))
    }

    /// Restores signal dispositions and re-raises `sig` after the caller has dropped its temp
    /// folders.
    pub(crate) fn restore_and_raise(mut self, sig: libc::c_int) -> ! {
        self.active = false;
        {
            let mut guard = SIGNAL_STATE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(state) = guard.as_mut() {
                state.depth = 0;
                for slot in &mut state.slots {
                    if slot.installed {
                        // SAFETY: restoring the previously saved `sigaction`.
                        unsafe {
                            libc::sigaction(slot.sig, &slot.previous, std::ptr::null_mut());
                        }
                        slot.installed = false;
                    }
                }
            }
        }
        Self::raise_default(sig)
    }
}

impl Drop for SignalGuard {
    fn drop(&mut self) {
        if self.active && Self::restore_all() {
            let sig = CAUGHT_SIGNAL.swap(0, Ordering::Relaxed);
            if sig != 0 {
                Self::raise_default(sig);
            }
        }
    }
}

/// Asks `child` to stop via `/bin/kill -TERM`, and after half a second forces it to stop and reaps
/// it. Signals only `child.id()` while `child` is still held unreaped.
pub(crate) fn stop_child(child: &mut Child) {
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }
    let pid = child.id().to_string();
    let sent_term = Command::new("/bin/kill")
        .args(["-TERM", &pid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok();
    if sent_term {
        let grace = Instant::now();
        while grace.elapsed() < STOP_GRACE {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            thread::sleep(POLL_STEP);
        }
    }
    if let Ok(None) = child.try_wait() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub(crate) fn read_up_to(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)?.take(max).read_to_end(&mut buf)?;
    Ok(buf)
}

fn read_strict_max(path: &Path, max: u64) -> Result<Vec<u8>, Why> {
    let file = File::open(path).map_err(|_| Why::NotAList)?;
    if file.metadata().map_err(|_| Why::NotAList)?.len() > max {
        return Err(Why::NotAList);
    }
    let mut buf = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut buf)
        .map_err(|_| Why::NotAList)?;
    if buf.len() as u64 > max {
        return Err(Why::NotAList);
    }
    Ok(buf)
}

/// First line starting with `Error:`, `fatal error:` or `panic:`, else first line that isn't a
/// warning (including indented warning continuation lines), else `exit code <n>`.
fn what_bd_said(stderr: &[u8], stdout: &[u8], status: ExitStatus) -> String {
    let err_text = String::from_utf8_lossy(stderr);
    let out_text = String::from_utf8_lossy(stdout);

    for stream in [err_text.as_ref(), out_text.as_ref()] {
        for line in stream.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("Error:")
                || trimmed.starts_with("fatal error:")
                || trimmed.starts_with("panic:")
            {
                return trimmed.to_string();
            }
        }
    }

    for stream in [err_text.as_ref(), out_text.as_ref()] {
        let mut in_warning = false;
        for line in stream.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                in_warning = false;
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with("warning:") || lower.starts_with("deprecationwarning:") {
                in_warning = true;
                continue;
            }
            let indented = line.starts_with(' ') || line.starts_with('\t');
            if in_warning && indented {
                continue;
            }
            return trimmed.to_string();
        }
    }

    match status.code() {
        Some(code) => format!("exit code {code}"),
        None => match status.signal() {
            Some(sig) => format!("signal {sig}"),
            None => "exit code 1".to_string(),
        },
    }
}

fn parse_and_match(
    bytes: &[u8],
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, Vec<Bead>>, Why> {
    let Value::Array(items) = serde_json::from_slice::<Value>(bytes).map_err(|_| Why::NotAList)?
    else {
        return Err(Why::NotAList);
    };
    let mut matched: BTreeMap<String, Vec<Bead>> = BTreeMap::new();
    for item in items {
        let Value::Object(obj) = item else {
            return Err(Why::NotAList);
        };
        let Some(Value::String(id)) = obj.get("id") else {
            return Err(Why::NotAList);
        };
        if id.is_empty() {
            return Err(Why::NotAList);
        }
        let Some(Value::String(title)) = obj.get("title") else {
            return Err(Why::NotAList);
        };
        let field = |name: &str| obj.get(name).and_then(Value::as_str).unwrap_or("");
        let description = field("description");
        let design = field("design");
        let acceptance = field("acceptance_criteria");

        let mut decisions = BTreeSet::new();
        for text in [title.as_str(), description, design, acceptance] {
            for found in citations::find(text) {
                if let Cited::Decision(number) = found.cited
                    && wanted.contains(number.as_str())
                {
                    decisions.insert(number);
                }
            }
        }
        for number in decisions {
            matched.entry(number).or_default().push(Bead {
                id: id.clone(),
                title: title.clone(),
            });
        }
    }
    for list in matched.values_mut() {
        list.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.title.cmp(&b.title)));
    }
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Barrier};

    struct TestEnv {
        dir: PathBuf,
    }

    impl TestEnv {
        fn new(tag: &str) -> TestEnv {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "precedent-beads-unit-{}-{tag}-{n}",
                std::process::id()
            ));
            fs::create_dir_all(dir.join("bin")).unwrap();
            fs::create_dir_all(dir.join("tmp")).unwrap();
            fs::create_dir_all(dir.join("repo/.beads/embeddeddolt/lib/.dolt/noms")).unwrap();
            fs::write(
                dir.join("repo/.beads/embeddeddolt/lib/.dolt/noms/keep"),
                "intact\n",
            )
            .unwrap();
            fs::write(
                dir.join("repo/.beads/metadata.json"),
                "{\"backend\":\"dolt\",\"dolt_mode\":\"embedded\",\"dolt_database\":\"lib\"}\n",
            )
            .unwrap();
            fs::write(
                dir.join("repo/precedent.toml"),
                "decisions = \"DECISIONS.md\"\n",
            )
            .unwrap();
            fs::write(
                dir.join("repo/DECISIONS.md"),
                "# Decisions\n\n## 2. Fees: **none**\n\nDecided 2025-01-15.\n",
            )
            .unwrap();
            TestEnv { dir }
        }

        fn write_bd(&self, script: &str) -> PathBuf {
            let bd = self.dir.join("bin/bd");
            fs::write(&bd, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&bd, fs::Permissions::from_mode(0o755)).unwrap();
            bd
        }

        fn run_impact(&self, bd: PathBuf, limit: Duration) -> String {
            struct Reset;
            impl Drop for Reset {
                fn drop(&mut self) {
                    TEST_LIMIT.with(|c| c.set(None));
                    TEST_HARNESS.with(|h| *h.borrow_mut() = None);
                }
            }
            let _reset = Reset;
            TEST_LIMIT.with(|c| c.set(Some(limit)));
            TEST_HARNESS.with(|h| *h.borrow_mut() = Some((bd, self.dir.join("tmp"))));
            let raw = crate::impact(&self.dir.join("repo"), Some("2")).unwrap();
            anstream::adapter::strip_str(&raw).to_string()
        }

        fn assert_cleaned_and_intact(&self) {
            assert_eq!(
                fs::read_dir(self.dir.join("tmp")).unwrap().count(),
                0,
                "temp folder left behind"
            );
            assert_eq!(
                fs::read_to_string(
                    self.dir
                        .join("repo/.beads/embeddeddolt/lib/.dolt/noms/keep")
                )
                .unwrap(),
                "intact\n"
            );
        }
        fn assert_pid_stopped(&self, pid_file: &Path) {
            let pid = fs::read_to_string(pid_file)
                .unwrap_or_else(|e| panic!("stand-in never wrote {}: {e}", pid_file.display()));
            let pid = pid.trim();
            assert!(!pid.is_empty());
            let alive = Command::new("/bin/kill")
                .args(["-0", pid])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success();
            assert!(!alive, "stand-in pid {pid} is still running");
        }
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
            if let Ok(entries) = fs::read_dir(&self.dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|e| e == "pid")
                        && let Ok(pid) = fs::read_to_string(&path)
                    {
                        let pid = pid.trim();
                        if !pid.is_empty() {
                            let _ = Command::new("/bin/kill")
                                .args(["-KILL", pid])
                                .stdin(Stdio::null())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .status();
                        }
                    }
                }
            }
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn bd_that_never_ends_is_stopped_with_term_and_cleans_up() {
        let env = TestEnv::new("hang");
        let pid_file = env.dir.join("bd.pid");
        let term_file = env.dir.join("term-seen");
        let bd = env.write_bd(&format!(
            "echo $$ > '{}'\ntrap 'echo stopped > \"{}\"; exit 0' TERM\ni=0\nwhile [ \"$i\" -lt 60 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone",
            pid_file.display(),
            term_file.display()
        ));
        let started = Instant::now();
        let out = env.run_impact(bd, Duration::from_millis(1500));
        assert!(started.elapsed() < Duration::from_secs(6));
        env.assert_pid_stopped(&pid_file);
        assert!(
            term_file.is_file(),
            "bd was not asked to stop with SIGTERM first"
        );
        assert!(
            out.contains("\u{a7}2: Fees") && out.contains("  Nothing cites it yet.\n"),
            "{out}"
        );
        assert!(
            out.contains("Open work wasn't read: bd was busy for 10 seconds.\n"),
            "{out}"
        );
        env.assert_cleaned_and_intact();
    }

    #[test]
    fn bd_that_ignores_term_is_forced_to_stop_and_cleans_up() {
        let env = TestEnv::new("ignore-term");
        let pid_file = env.dir.join("bd.pid");
        let ready_file = env.dir.join("ready");
        let bd = env.write_bd(&format!(
            "echo $$ > '{}'\ntrap '' TERM\necho ready > '{}'\ni=0\nwhile [ \"$i\" -lt 60 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone",
            pid_file.display(),
            ready_file.display()
        ));
        let started = Instant::now();
        let out = env.run_impact(bd, Duration::from_millis(1500));
        assert!(started.elapsed() < Duration::from_secs(6));
        assert!(ready_file.is_file(), "stand-in never reached trap setup");
        env.assert_pid_stopped(&pid_file);
        assert!(
            out.contains("Open work wasn't read: bd was busy for 10 seconds.\n"),
            "{out}"
        );
        env.assert_cleaned_and_intact();
    }

    #[test]
    fn bd_leaving_a_child_holding_output_does_not_keep_impact_waiting() {
        let env = TestEnv::new("grandchild");
        let bd_pid = env.dir.join("bd.pid");
        let child_pid = env.dir.join("grandchild.pid");
        let bd = env.write_bd(&format!(
            "echo $$ > '{}'\n/bin/sleep 8 &\necho $! > '{}'\ni=0\nwhile [ \"$i\" -lt 60 ]; do\n  /bin/sleep 0.1\n  i=$((i + 1))\ndone",
            bd_pid.display(),
            child_pid.display()
        ));
        let started = Instant::now();
        let out = env.run_impact(bd, Duration::from_millis(1500));
        let elapsed = started.elapsed();
        env.assert_pid_stopped(&bd_pid);
        if let Ok(pid) = fs::read_to_string(&child_pid) {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", pid.trim()])
                .stderr(Stdio::null())
                .status();
        }
        assert!(
            elapsed < Duration::from_secs(5),
            "waited for grandchild: {elapsed:?}"
        );
        assert!(
            out.contains("Open work wasn't read: bd was busy for 10 seconds.\n"),
            "{out}"
        );
        env.assert_cleaned_and_intact();
    }

    #[test]
    fn temp_folders_and_beads_dir_are_created_with_mode_0700() {
        let env = TestEnv::new("modes");
        let ready = env.dir.join("ready");
        let go = env.dir.join("go");
        let bd = env.write_bd(&format!(
            "echo ok > '{}'\ni=0\nwhile [ ! -f '{}' ] && [ \"$i\" -lt 50 ]; do\n  /bin/sleep 0.05\n  i=$((i + 1))\ndone\nprintf '[]\\n'",
            ready.display(),
            go.display()
        ));
        let env_arc = Arc::new(env);
        let worker = Arc::clone(&env_arc);
        let handle = thread::spawn(move || worker.run_impact(bd, Duration::from_secs(5)));

        while !ready.is_file() {
            thread::sleep(Duration::from_millis(10));
        }
        let mut temp_count = 0;
        let mut beads_count = 0;
        for entry in fs::read_dir(env_arc.dir.join("tmp")).unwrap() {
            let path = entry.unwrap().path();
            temp_count += 1;
            let mode = fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "{}: {:o}", path.display(), mode);
            let inner = path.join(".beads");
            if let Ok(meta) = fs::symlink_metadata(&inner) {
                beads_count += 1;
                assert_eq!(meta.permissions().mode() & 0o777, 0o700);
            }
        }
        assert_eq!(temp_count, 2);
        assert_eq!(beads_count, 1);
        fs::write(&go, "go\n").unwrap();
        let _ = handle.join().unwrap();
        env_arc.assert_cleaned_and_intact();
    }

    #[test]
    fn two_concurrent_impact_runs_with_one_slow_bd_do_not_clash() {
        let slow_env = Arc::new(TestEnv::new("two-slow"));
        let fast_env = Arc::new(TestEnv::new("two-fast"));
        let slow_bd = slow_env.write_bd("exec /bin/sleep 30");
        let fast_bd =
            fast_env.write_bd("printf '[{\"id\":\"lib-1\",\"title\":\"Cite \\u00a72\"}]\\n'");
        let barrier = Arc::new(Barrier::new(2));

        let b1 = Arc::clone(&barrier);
        let e1 = Arc::clone(&slow_env);
        let t1 = thread::spawn(move || {
            b1.wait();
            e1.run_impact(slow_bd, Duration::from_millis(200))
        });

        let b2 = Arc::clone(&barrier);
        let e2 = Arc::clone(&fast_env);
        let t2 = thread::spawn(move || {
            b2.wait();
            e2.run_impact(fast_bd, Duration::from_secs(5))
        });

        let slow_out = t1.join().unwrap();
        let fast_out = t2.join().unwrap();
        assert!(
            slow_out.contains("Open work wasn't read: bd was busy for 10 seconds.\n"),
            "{slow_out}"
        );
        assert!(fast_out.contains("    lib-1  Cite \u{a7}2\n"), "{fast_out}");
        slow_env.assert_cleaned_and_intact();
        fast_env.assert_cleaned_and_intact();
    }

    #[test]
    fn transient_disappearing_files_during_embedded_walk_do_not_refuse() {
        let env = TestEnv::new("churn");
        let churn_dir = env
            .dir
            .join("repo/.beads/embeddeddolt/lib/.dolt/temptf_churn");
        fs::create_dir_all(&churn_dir).unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let worker_dir = churn_dir.clone();
        let writer = thread::spawn(move || {
            let mut i = 0usize;
            while !stop_bg.load(Ordering::Relaxed) {
                let p = worker_dir.join(format!("tmp-{i}"));
                let _ = fs::write(&p, "x");
                let _ = fs::remove_file(&p);
                i = i.wrapping_add(1);
            }
        });
        for _ in 0..80 {
            assert!(
                matches!(look_at(&env.dir.join("repo/.beads")), Look::Found(_)),
                "concurrent file churn caused a refusal"
            );
        }
        stop.store(true, Ordering::Relaxed);
        writer.join().unwrap();
    }

    #[test]
    fn output_over_64_mib_is_refused() {
        let env = TestEnv::new("over-64m");
        let huge = env.dir.join("huge.json");
        let f = File::create(&huge).unwrap();
        f.set_len(MAX_STDOUT_BYTES + 1).unwrap();
        assert!(matches!(
            read_strict_max(&huge, MAX_STDOUT_BYTES),
            Err(Why::NotAList)
        ));
    }

    #[test]
    fn temp_dir_counter_keeps_concurrent_runs_separate_and_preserves_linked_target() {
        let env = TestEnv::new("concurrent");
        let real = env.dir.join("repo/.beads/embeddeddolt");
        let barrier = Arc::new(Barrier::new(4));
        let mut handles = Vec::new();
        for _ in 0..4 {
            let b = Arc::clone(&barrier);
            let target = real.clone();
            handles.push(thread::spawn(move || {
                b.wait();
                for _ in 0..10 {
                    let temp = TempDir::new().unwrap();
                    let inner = temp.path().join(".beads");
                    fs::DirBuilder::new().mode(0o700).create(&inner).unwrap();
                    symlink(&target, inner.join("embeddeddolt")).unwrap();
                    let p = temp.path().to_path_buf();
                    drop(temp);
                    assert!(!p.exists());
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(
            fs::read_to_string(real.join("lib/.dolt/noms/keep")).unwrap(),
            "intact\n"
        );
    }
}
