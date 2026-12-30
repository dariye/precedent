//! `skill install`: puts the bundled skill in the home folder, without writing over anything (§24).

use crate::style::{COMMAND, GOOD, HEADING, paint, visible};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The skill's files, bundled into the binary: each path under the skill's folder, and its text.
/// Every file in `skill/` is here, and a test fails when one isn't.
pub const FILES: &[(&str, &str)] = &[
    ("SKILL.md", include_str!("../skill/SKILL.md")),
    (
        "references/adopt.md",
        include_str!("../skill/references/adopt.md"),
    ),
    (
        "references/continuity.md",
        include_str!("../skill/references/continuity.md"),
    ),
    (
        "references/decide.md",
        include_str!("../skill/references/decide.md"),
    ),
    (
        "references/formats.md",
        include_str!("../skill/references/formats.md"),
    ),
    (
        "references/guide.md",
        include_str!("../skill/references/guide.md"),
    ),
    (
        "references/handoff.md",
        include_str!("../skill/references/handoff.md"),
    ),
    (
        "references/next.md",
        include_str!("../skill/references/next.md"),
    ),
    (
        "references/product.md",
        include_str!("../skill/references/product.md"),
    ),
    (
        "references/refine.md",
        include_str!("../skill/references/refine.md"),
    ),
    (
        "references/review.md",
        include_str!("../skill/references/review.md"),
    ),
    (
        "references/rfc.md",
        include_str!("../skill/references/rfc.md"),
    ),
    (
        "references/setup.md",
        include_str!("../skill/references/setup.md"),
    ),
];

/// Where the skill goes, under the home folder.
const FOLDER: &str = ".claude/skills/precedent";
/// The file an agent reads first. It carries the version.
const START: &str = "SKILL.md";
/// The list of what the last install wrote, in the skill's folder.
const LIST: &str = ".installed.json";
const AGAIN: &str = "then run precedent skill install again.";
/// How many files that aren't the skill's are named before the rest are counted.
const NAMED: usize = 10;

/// Each file the last install wrote, with the SHA-256 of what it wrote.
#[derive(Deserialize, Serialize)]
struct List {
    files: BTreeMap<String, String>,
}

/// What the files are to hold, by path under the skill's folder.
type Wanted = BTreeMap<String, Vec<u8>>;

/// What sits where a file of the skill goes.
enum There {
    Nothing,
    File(Vec<u8>),
    /// A folder or something else where the file goes, or anything but a folder above it.
    Other(PathBuf),
}

/// What this run made, so a first install that fails can take it away again.
#[derive(Default)]
struct Made {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Made {
    /// Creates `folder` and each folder above it that is missing.
    fn folders(&mut self, folder: &Path) -> io::Result<()> {
        let missing: Vec<&Path> = folder
            .ancestors()
            .take_while(|path| {
                matches!(fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
            })
            .collect();
        for path in missing.into_iter().rev() {
            match fs::create_dir(path) {
                Ok(()) => self.folders.push(path.to_path_buf()),
                Err(e)
                    if e.kind() == io::ErrorKind::AlreadyExists
                        && fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn undo(&self) {
        for file in &self.files {
            let _ = fs::remove_file(file);
        }
        for folder in self.folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    }
}

/// Writes under a new name beside `path`, then renames, so the file is never half written.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temporary = path.with_file_name(format!(
        ".{name}.{}-{}.new",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::File::create_new(&temporary)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// True when both paths are one file on this disk.
fn same_file(a: &Path, b: &Path) -> bool {
    let of = |path: &Path| fs::symlink_metadata(path).map(|meta| (meta.dev(), meta.ino()));
    matches!((of(a), of(b)), (Ok(a), Ok(b)) if a == b)
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// True when `path` names a file under the folder it is listed in, and is written the plain way.
fn inside(path: &str) -> bool {
    let parts: Option<Vec<&str>> = Path::new(path)
        .components()
        .map(|part| match part {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    parts.is_some_and(|parts| !parts.is_empty() && parts.join("/") == path)
}

struct Target<'a> {
    home: &'a Path,
    folder: PathBuf,
}

impl Target<'_> {
    /// A path as it is shown, from the home folder.
    fn shown(&self, path: &Path) -> String {
        match path.strip_prefix(self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }

    fn cant(&self, verb: &str, path: &Path, why: &str) -> String {
        self.cant_after(verb, path, why, false)
    }

    /// As `cant`, saying so when the install stopped with part of the update done.
    fn cant_after(&self, verb: &str, path: &Path, why: &str, updated: bool) -> String {
        let updated = if updated {
            " Some files were already updated."
        } else {
            ""
        };
        format!(
            "can't {verb} {}: {why}.{updated} Fix that, {AGAIN}",
            self.shown(path)
        )
    }

    fn link(&self, path: &Path) -> String {
        let target = fs::read_link(path).unwrap_or_default();
        format!(
            "{} is a link to {}, so nothing was changed. Remove the link, {AGAIN} The files it points to stay as they are. If you installed it with npx skills add, run that again instead.",
            self.shown(path),
            target.display()
        )
    }

    fn in_the_way(&self, path: &Path) -> String {
        format!(
            "{} isn't part of the installed skill, but this version needs that name. Nothing was changed. Move or delete it, {AGAIN}",
            self.shown(path)
        )
    }

    /// Why a folder with no list to go by stops the install. It is called safe to delete only when
    /// it holds nothing that could be someone's edit, such as after a first install that was killed.
    fn no_list(&self, wanted: &Wanted) -> String {
        let folder = self.shown(&self.folder);
        if self.only_ours(&self.folder, wanted) {
            format!(
                "{folder} is already there without a list of what was installed. Nothing was changed. It holds nothing but this version's own files, so it is safe to delete. Delete it, {AGAIN}"
            )
        } else {
            format!(
                "{folder} is already there, and precedent can't tell what is in it. Nothing was changed. It may hold edits of yours, so look in it first. Then move or delete that folder and run precedent skill install again."
            )
        }
    }

    /// True when everything under `folder` is a folder, or a file that holds what this version
    /// writes there. Links aren't followed, and only ordinary files are opened.
    fn only_ours(&self, folder: &Path, wanted: &Wanted) -> bool {
        let Ok(mut entries) = fs::read_dir(folder) else {
            return false;
        };
        entries.all(|entry| {
            let Ok(entry) = entry else {
                return false;
            };
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => self.only_ours(&path, wanted),
                Ok(kind) if kind.is_file() => path
                    .strip_prefix(&self.folder)
                    .ok()
                    .and_then(|file| wanted.get(file.to_str()?))
                    .is_some_and(|bytes| fs::read(&path).is_ok_and(|now| now == *bytes)),
                _ => false,
            }
        })
    }

    /// What is under `folder` that isn't a file of the skill. Links aren't followed, and a folder
    /// that can't be read is named rather than stopping anything.
    fn others(&self, folder: &Path, wanted: &Wanted, found: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(folder) else {
            found.push(format!("{}/ (can't be read)", self.shown(folder)));
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                self.others(&path, wanted, found);
                continue;
            }
            // On a Mac a name that differs only by letter case is the skill's own file.
            let ours = wanted.keys().any(|file| {
                let kept = self.folder.join(file);
                path == kept || same_file(&path, &kept)
            });
            if !ours && entry.file_name() != ".DS_Store" && path != self.folder.join(LIST) {
                found.push(self.shown(&path));
            }
        }
    }

    /// Names what is in the skill's folder and isn't part of the skill, or nothing. It is left as
    /// it is, and an agent may still read it, so the user should know it is there.
    fn left_alone(&self, wanted: &Wanted) -> String {
        let mut found = Vec::new();
        self.others(&self.folder, wanted, &mut found);
        if found.is_empty() {
            return String::new();
        }
        found.sort();
        let more = found.len().saturating_sub(NAMED);
        found.truncate(NAMED);
        let mut lines: Vec<String> = found.iter().map(|path| visible(path)).collect();
        if more > 0 {
            lines.push(format!("and {more} more"));
        }
        format!(
            "\n{}\n  {}\n",
            paint(HEADING, "Not part of the skill, and left alone"),
            lines.join("\n  ")
        )
    }

    /// What is in the way above the skill: a file where a folder belongs, or a link to nothing.
    fn blocked_above(&self) -> Option<String> {
        self.folder.ancestors().skip(1).find_map(|path| {
            if path.exists() {
                let file = !path.is_dir();
                return file.then(|| format!("{} isn't a folder", self.shown(path)));
            }
            let target = fs::read_link(path).ok()?;
            Some(format!(
                "{} is a link to {}, which doesn't exist",
                self.shown(path),
                target.display()
            ))
        })
    }

    /// Why the skill's folder can't be made or looked at.
    fn cant_reach(&self, verb: &str, error: &io::Error) -> String {
        match self.blocked_above() {
            Some(why) => self.cant("write", &self.folder, &why),
            None => self.cant(verb, &self.folder, &error.kind().to_string()),
        }
    }

    /// The list from the last install. Without one that can be used, nothing here is touched.
    fn list(&self, wanted: &Wanted) -> Result<BTreeMap<String, String>, String> {
        let path = self.folder.join(LIST);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => Err(self.link(&path)),
            Ok(meta) if meta.is_file() => {
                let bytes =
                    fs::read(&path).map_err(|e| self.cant("read", &path, &e.kind().to_string()))?;
                serde_json::from_slice::<List>(&bytes)
                    .ok()
                    .filter(|list| list.files.keys().all(|p| inside(p) && p != LIST))
                    .map(|list| list.files)
                    .ok_or_else(|| self.no_list(wanted))
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Err(self.cant("read", &path, &e.kind().to_string()))
            }
            _ => Err(self.no_list(wanted)),
        }
    }

    /// Looks at each step from the skill's folder down to `file`. A link at any of them stops.
    fn look(&self, file: &str) -> Result<There, String> {
        let mut at = self.folder.clone();
        let mut parts = file.split('/').peekable();
        while let Some(part) = parts.next() {
            at.push(part);
            let meta = match fs::symlink_metadata(&at) {
                Ok(meta) => meta,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(There::Nothing),
                Err(e) => return Err(self.cant("read", &at, &e.kind().to_string())),
            };
            if meta.is_symlink() {
                return Err(self.link(&at));
            }
            let fits = if parts.peek().is_some() {
                meta.is_dir()
            } else {
                meta.is_file()
            };
            if !fits {
                return Ok(There::Other(at));
            }
        }
        fs::read(&at)
            .map(There::File)
            .map_err(|e| self.cant("read", &at, &e.kind().to_string()))
    }

    /// Stops when writing would lose something: a file that was edited, or one that isn't ours.
    ///
    /// A version that turns a file into a folder, a folder into a file, or changes only the letter
    /// case of a name (with new text, on a Mac) stops here and calls the old file the user's own.
    /// Nothing is lost, but don't rename a bundled file that way without changing this first.
    fn compare(&self, listed: &BTreeMap<String, String>, wanted: &Wanted) -> Result<(), String> {
        let mut edited = Vec::new();
        let mut in_the_way = None;
        let paths: BTreeSet<&String> = listed.keys().chain(wanted.keys()).collect();
        for path in paths {
            let was = listed.get(path);
            match self.look(path)? {
                There::Nothing => {}
                There::File(now) => {
                    // What this version writes is no edit, such as after an install that stopped halfway.
                    let kept = wanted.get(path) == Some(&now) || was == Some(&hash(&now));
                    if kept {
                        continue;
                    }
                    let full = self.folder.join(path);
                    if was.is_some() {
                        edited.push(full);
                    } else {
                        in_the_way.get_or_insert(full);
                    }
                }
                There::Other(at) => {
                    if was.is_some() && at == self.folder.join(path) {
                        edited.push(at);
                    } else {
                        in_the_way.get_or_insert(at);
                    }
                }
            }
        }
        if !edited.is_empty() {
            let edited: Vec<String> = edited.iter().map(|p| self.shown(p)).collect();
            return Err(format!(
                "These files were edited, so nothing was changed:\n{}\nTo keep your changes, move the files somewhere else. If you don't need them, delete them. Then run precedent skill install again.",
                edited.join("\n")
            ));
        }
        match in_the_way {
            Some(path) => Err(self.in_the_way(&path)),
            None => Ok(()),
        }
    }

    /// Writes one file, unless it holds this already. True when it wrote.
    fn put(&self, full: &Path, bytes: &[u8], made: &mut Made) -> io::Result<bool> {
        if fs::read(full).is_ok_and(|now| now == bytes) {
            return Ok(false);
        }
        made.folders(full.parent().unwrap_or(&self.folder))?;
        replace(full, bytes)?;
        made.files.push(full.to_path_buf());
        Ok(true)
    }

    /// Writes what differs, then removes what this version dropped, then writes the list.
    /// `SKILL.md` is written after the other files, because the version in it is how an agent
    /// tells that the skill is current (§24). True when a file of the skill changed.
    fn write(
        &self,
        listed: &BTreeMap<String, String>,
        wanted: &Wanted,
        made: &mut Made,
        first: bool,
    ) -> Result<bool, String> {
        let mut changed = false;
        // A first install that fails takes back what it wrote, so only an update says this.
        let cant = |verb, full: &Path, e: io::Error, changed: bool| {
            let why = e.kind().to_string();
            self.cant_after(verb, full, &why, changed && !first)
        };
        let others = wanted.iter().filter(|(path, _)| *path != START);
        for (path, bytes) in others.chain(wanted.get_key_value(START)) {
            let full = self.folder.join(path);
            match self.put(&full, bytes, made) {
                Ok(wrote) => changed |= wrote,
                Err(e) => return Err(cant("write", &full, e, changed)),
            }
        }
        for path in listed.keys().filter(|path| !wanted.contains_key(*path)) {
            let full = self.folder.join(path);
            // On a Mac a name that differs only by letter case is a file that was just written.
            if wanted
                .keys()
                .any(|kept| same_file(&full, &self.folder.join(kept)))
            {
                continue;
            }
            match fs::remove_file(&full) {
                Ok(()) => changed = true,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(cant("delete", &full, e, changed)),
            }
            // Folders this left empty go too. One that holds anything can't be removed.
            for above in full.ancestors().skip(1) {
                if above == self.folder || fs::remove_dir(above).is_err() {
                    break;
                }
            }
        }
        let list = List {
            files: wanted
                .iter()
                .map(|(path, bytes)| (path.clone(), hash(bytes)))
                .collect(),
        };
        let mut list = serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?;
        list.push(b'\n');
        let full = self.folder.join(LIST);
        match self.put(&full, &list, made) {
            Ok(_) => Ok(changed),
            Err(e) => Err(cant("write", &full, e, changed)),
        }
    }

    fn install(&self, wanted: &Wanted) -> Result<String, String> {
        let (listed, first) = match fs::symlink_metadata(&self.folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (BTreeMap::new(), true),
            Err(e) => return Err(self.cant_reach("read", &e)),
            Ok(meta) if meta.is_symlink() => return Err(self.link(&self.folder)),
            Ok(meta) if !meta.is_dir() => return Err(self.in_the_way(&self.folder)),
            Ok(_) => (self.list(wanted)?, false),
        };
        if !first {
            self.compare(&listed, wanted)?;
        }
        let mut made = Made::default();
        let done = made
            .folders(&self.folder)
            .map_err(|e| self.cant_reach("write", &e))
            .and_then(|()| self.write(&listed, wanted, &mut made, first));
        let folder = self.shown(&self.folder);
        match done {
            Err(why) => {
                if first {
                    made.undo();
                }
                Err(why)
            }
            Ok(_) if first => Ok(format!(
                "{} Installed the precedent skill in {folder}.\n\n{}\n  Claude Code looks there, so type {} to start.\n  For another agent, run {}.\n",
                paint(GOOD, "✓"),
                paint(HEADING, "Next"),
                paint(COMMAND, "/precedent"),
                paint(COMMAND, "npx skills add dariye/precedent")
            )),
            Ok(true) => Ok(format!(
                "{} Updated the precedent skill in {folder}.\n{}",
                paint(GOOD, "✓"),
                self.left_alone(wanted)
            )),
            Ok(false) => Ok(format!(
                "{} The precedent skill is already installed and up to date.\n{}",
                paint(GOOD, "✓"),
                self.left_alone(wanted)
            )),
        }
    }
}

/// The home folder, from what the `HOME` variable holds. Nothing else is asked, because the system
/// still names a home folder when `HOME` is unset (§24).
pub fn home_folder(value: Option<OsString>) -> Result<PathBuf, String> {
    value
        .map(PathBuf::from)
        // A relative path would write into whatever folder this was run from.
        .filter(|home| home.is_absolute() && home.is_dir())
        .ok_or_else(|| "HOME isn't set to a folder, so there is nowhere to install the skill. Set HOME to your home folder, then run this again.".to_string())
}

/// Installs `files`, each a path under the skill's folder and its text, under `home`.
/// An `Err` says why nothing was installed, or why the install stopped partway.
pub fn install(home: &Path, files: &[(&str, &str)]) -> Result<String, String> {
    let wanted: Wanted = files
        .iter()
        .map(|(path, text)| (path.to_string(), text.as_bytes().to_vec()))
        .collect();
    let target = Target {
        home,
        folder: home.join(FOLDER),
    };
    target.install(&wanted)
}

/// What is in `~/.claude/skills/precedent` without writing anything (§24).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// No valid `HOME` or no `~/.claude` folder.
    NoClaude,
    /// `~/.claude` is a folder and nothing sits at `~/.claude/skills/precedent`.
    NothingThere,
    /// Something is already at `~/.claude/skills/precedent` (links included), or blocks `skills`.
    SomethingThere,
}

/// Checks whether `~/.claude` is present and free for a first install, without writing anything.
pub fn look(home: Option<&OsStr>) -> Look {
    let Some(home) = home.and_then(|v| home_folder(Some(v.to_os_string())).ok()) else {
        return Look::NoClaude;
    };
    let claude = home.join(".claude");
    if !fs::metadata(&claude).is_ok_and(|m| m.is_dir()) {
        return Look::NoClaude;
    }
    let skills = claude.join("skills");
    match fs::symlink_metadata(&skills) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Look::NothingThere,
        Err(_) => return Look::SomethingThere,
        Ok(_) if !fs::metadata(&skills).is_ok_and(|m| m.is_dir()) => return Look::SomethingThere,
        Ok(_) => {}
    }
    match fs::symlink_metadata(home.join(FOLDER)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Look::NothingThere,
        Ok(_) | Err(_) => Look::SomethingThere,
    }
}

/// `precedent skill install`: the bundled skill, into the home folder of whoever runs it.
pub fn install_bundled() -> Result<String, String> {
    let home = home_folder(std::env::var_os("HOME"))?;
    install(&home, FILES)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The rename is the step that can fail once the temporary file exists.
    #[test]
    fn a_rename_that_fails_leaves_no_temporary_file() {
        let folder = std::env::temp_dir().join(format!("precedent-rename-{}", std::process::id()));
        fs::create_dir_all(folder.join("taken")).unwrap();
        let written = replace(&folder.join("taken"), b"text");
        let names: Vec<OsString> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        fs::remove_dir_all(&folder).unwrap();
        assert!(written.is_err());
        assert_eq!(names, ["taken"]);
    }
}
