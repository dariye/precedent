//! Reading open beads for `impact` (§7, §11, §14, §27), and the isolated `bd` environment shared
//! with `init --beads`.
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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;
const MAX_STDERR_BYTES: u64 = 1024 * 1024;
const MAX_STDOUT_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_LIMIT: Duration = Duration::from_secs(10);
const STOP_GRACE: Duration = Duration::from_millis(500);
const POLL_STEP: Duration = Duration::from_millis(10);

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
        let _ = remove_no_follow(&self.0);
    }
}

/// Removes `path` without ever entering or following a symbolic link.
fn remove_no_follow(path: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let kind = meta.file_type();
    if kind.is_symlink() || !kind.is_dir() {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    } else {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            remove_no_follow(&entry.path())?;
        }
        match fs::remove_dir(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// Builds a `bd` command stripped of user `BD_`, `BEADS_`, `DOLT_` and `GIT_` variables, with
/// precedent's git settings (§7), metrics disabled, and `HOME` and `XDG_*` set to `home`.
pub(crate) fn command(home: &Path) -> Command {
    let mut command = Command::new(bd_program());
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
    let mut out = vec![top.clone()];
    if git_dir != common
        && let Some(worktrees) = run_git(&top, &["worktree", "list", "--porcelain"])
    {
        let bare = worktrees
            .iter()
            .take_while(|l| !l.is_empty())
            .any(|l| l == "bare");
        if !bare && let Some(main) = worktrees.iter().find_map(|l| l.strip_prefix("worktree ")) {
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

    // 2. `redirect`, `metadata.json`, `config.yaml` and `embeddeddolt`, plus any other link in `.beads`.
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
    if let Some(ref yaml) = config_text
        && yaml_says_elsewhere(yaml)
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

    // 5. `metadata.json` object, valid `dolt_database`, and `embeddeddolt/<db>` folder.
    let Some(map) = metadata_obj else {
        return Look::Refuse(Why::Unsafe);
    };
    let Some(Value::String(database)) = map.get("dolt_database") else {
        return Look::Refuse(Why::Unsafe);
    };
    if !valid_database_name(database) {
        return Look::Refuse(Why::Unsafe);
    }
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
        database: database.clone(),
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

/// Checks `metadata.json` for backend, mode, or server fields that place beads somewhere else.
fn metadata_check_elsewhere(map: &serde_json::Map<String, Value>) -> Result<(), Why> {
    match map.get("backend") {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) if s == "dolt" => {}
        Some(Value::String(_)) => return Err(Why::Elsewhere),
        Some(_) => return Err(Why::Unsafe),
    }
    match map.get("dolt_mode") {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) if s == "embedded" => {}
        Some(Value::String(_)) => return Err(Why::Elsewhere),
        Some(_) => return Err(Why::Unsafe),
    }
    // Every server or external-path field `bd` 1.3.1 reads from `metadata.json`.
    for key in [
        "dolt_server_host",
        "dolt_server_port",
        "dolt_data_dir",
        "dolt_server_socket",
        "dolt_server_user",
        "dolt_server_tls",
        "dolt_team_server",
        "sqlite_path",
        "redirect_to",
        "proxied_dir",
    ] {
        if let Some(value) = map.get(key)
            && !json_value_is_unset(value)
        {
            return Err(Why::Elsewhere);
        }
    }
    Ok(())
}

fn json_value_is_unset(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::String(s) => s.is_empty(),
        Value::Number(n) => {
            n.as_u64() == Some(0) || n.as_i64() == Some(0) || n.as_f64() == Some(0.0)
        }
        _ => false,
    }
}

/// `dolt` server keys read from `config.yaml` by `bd` 1.3.1 (`dolt.<key>` or `<key>` under `dolt:`).
const DOLT_SERVER_KEYS: &[&str] = &[
    "shared-server",
    "shared_server",
    "mode",
    "host",
    "server-host",
    "server_host",
    "port",
    "server-port",
    "server_port",
    "data-dir",
    "data_dir",
    "socket",
    "server-socket",
    "server_socket",
    "user",
    "server-user",
    "server_user",
    "tls",
    "server-tls",
    "server_tls",
    "team-server",
    "team_server",
];

fn yaml_says_elsewhere(text: &str) -> bool {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut in_dolt = false;
    let mut pending: Option<(usize, String)> = None;

    for raw_line in text.lines() {
        let stripped = strip_yaml_comment(raw_line).trim_end();
        let trimmed = stripped.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "---" || trimmed == "..." {
            in_dolt = false;
            pending = None;
            continue;
        }
        let indent = stripped.len() - trimmed.len();
        if let Some((prev_indent, ref key)) = pending {
            if indent > prev_indent {
                if yaml_value_points_elsewhere(key, trimmed) {
                    return true;
                }
                pending = None;
                continue;
            }
            pending = None;
        }

        if indent == 0 {
            in_dolt = false;
            let Some((raw_key, rest)) = split_yaml_key_value(trimmed) else {
                continue;
            };
            let key = unquote_yaml(raw_key);
            let rest = rest.trim();
            if key == "dolt" {
                if rest.is_empty() {
                    in_dolt = true;
                } else if let Some(inner) = rest.strip_prefix('{').and_then(|r| r.strip_suffix('}'))
                    && flow_dolt_says_elsewhere(inner)
                {
                    return true;
                }
            } else if key == "db" {
                if rest.is_empty() {
                    pending = Some((0, "db".to_string()));
                } else if yaml_value_points_elsewhere("db", rest) {
                    return true;
                }
            } else if let Some(subkey) = key.strip_prefix("dolt.")
                && DOLT_SERVER_KEYS.contains(&subkey)
            {
                if rest.is_empty() {
                    pending = Some((0, subkey.to_string()));
                } else if yaml_value_points_elsewhere(subkey, rest) {
                    return true;
                }
            }
        } else if in_dolt && let Some((raw_key, rest)) = split_yaml_key_value(trimmed) {
            let subkey = unquote_yaml(raw_key);
            let rest = rest.trim();
            if DOLT_SERVER_KEYS.contains(&subkey.as_str()) {
                if rest.is_empty() {
                    pending = Some((indent, subkey));
                } else if yaml_value_points_elsewhere(&subkey, rest) {
                    return true;
                }
            }
        }
    }
    false
}

fn flow_dolt_says_elsewhere(inner: &str) -> bool {
    for part in split_flow_entries(inner) {
        let part = part.trim();
        if let Some((raw_key, rest)) = split_yaml_key_value(part) {
            let subkey = unquote_yaml(raw_key);
            if DOLT_SERVER_KEYS.contains(&subkey.as_str())
                && yaml_value_points_elsewhere(&subkey, rest.trim())
            {
                return true;
            }
        }
    }
    false
}

fn split_flow_entries(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, c) in inner.char_indices() {
        if let Some(q) = quote {
            if q == '"' && escaped {
                escaped = false;
            } else if q == '"' && c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == ',' {
            parts.push(&inner[start..i]);
            start = i + 1;
        }
    }
    parts.push(&inner[start..]);
    parts
}

/// Strips a YAML `#` comment when `#` is at the start of the line or preceded by whitespace,
/// outside single or double quotes.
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

/// Splits `key: value` where `:` is outside quotes and followed by end-of-line or whitespace.
fn split_yaml_key_value(line: &str) -> Option<(&str, &str)> {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if let Some(q) = quote {
            if q == '"' && escaped {
                escaped = false;
            } else if q == '"' && c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == ':' {
            let after = &line[i + 1..];
            if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
                return Some((line[..i].trim(), after));
            }
        }
    }
    None
}

fn unquote_yaml(raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        return raw[1..raw.len() - 1].replace("''", "'");
    }
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        return raw[1..raw.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
    }
    raw.to_string()
}

fn yaml_value_points_elsewhere(key: &str, raw: &str) -> bool {
    let raw = raw.trim();
    let is_quoted = (raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"'))
        || (raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\''));
    if !is_quoted && (raw.is_empty() || raw == "~" || raw.eq_ignore_ascii_case("null")) {
        return false;
    }
    let val = unquote_yaml(raw);
    if val.is_empty() {
        return false;
    }
    if key == "db" {
        return true;
    }
    if key == "mode" {
        return val != "embedded";
    }
    !(val.eq_ignore_ascii_case("false") || val == "0")
}

/// Runs `bd` once from an isolated temporary `0700` folder, redirects stdout and stderr to files
/// there, enforces the time limit and byte limits, and matches citations on the four fields.
fn list_beads(store: &Store, wanted: &BTreeSet<&str>) -> Result<BTreeMap<String, Vec<Bead>>, Why> {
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

    if !status.success() {
        let err_bytes = read_up_to(&err_path, MAX_STDERR_BYTES).unwrap_or_default();
        let out_bytes = read_up_to(&out_path, MAX_STDERR_BYTES).unwrap_or_default();
        return Err(Why::Failed(what_bd_said(&err_bytes, &out_bytes, status)));
    }

    let out_bytes = read_strict_max(&out_path, MAX_STDOUT_BYTES)?;
    parse_and_match(&out_bytes, wanted)
}

/// Asks `child` to stop via `/bin/kill -TERM`, and after half a second forces it to stop and reaps
/// it. Signals only `child.id()` while `child` is still held unreaped.
fn stop_child(child: &mut Child) {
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

fn read_up_to(path: &Path, max: u64) -> io::Result<Vec<u8>> {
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
            crate::impact(&self.dir.join("repo"), Some("2")).unwrap()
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
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn bd_that_never_ends_is_stopped_with_term_and_cleans_up() {
        let env = TestEnv::new("hang");
        let bd = env.write_bd("exec /bin/sleep 30");
        let started = Instant::now();
        let out = env.run_impact(bd, Duration::from_millis(120));
        assert!(started.elapsed() < Duration::from_secs(5));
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
        // Ignore SIGTERM in the shell itself without forking a separate sleep child.
        let bd = env.write_bd("trap '' TERM\nwhile :; do :; done");
        let started = Instant::now();
        let out = env.run_impact(bd, Duration::from_millis(100));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(
            out.contains("Open work wasn't read: bd was busy for 10 seconds.\n"),
            "{out}"
        );
        env.assert_cleaned_and_intact();
    }

    #[test]
    fn bd_leaving_a_child_holding_output_does_not_keep_impact_waiting() {
        let env = TestEnv::new("grandchild");
        let pid_file = env.dir.join("grandchild.pid");
        let bd = env.write_bd(&format!(
            "/bin/sleep 30 &\necho $! > '{}'\nexec /bin/sleep 30",
            pid_file.display()
        ));
        let started = Instant::now();
        let out = env.run_impact(bd, Duration::from_millis(120));
        let elapsed = started.elapsed();
        if let Ok(pid) = fs::read_to_string(&pid_file) {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", pid.trim()])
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
