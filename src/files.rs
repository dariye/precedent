//! Which files in the listed folders are read.

use ignore::WalkBuilder;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// A path as written in `precedent.toml`, without `./` parts or a trailing slash.
pub fn normal(path: &str) -> PathBuf {
    Path::new(path)
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect()
}

/// Every file under the `listed` paths, as paths from `root`, except `.git`, the `ignore` paths,
/// and (when `use_gitignore` is set) what the repo's own `.gitignore` files name.
///
/// The walk is set up by name because the crate's defaults differ from the rules: hidden files are read,
/// and nothing outside the repo (a parent folder's ignore file, the user's global one, `.git/info/exclude`)
/// or not named in the rules (`.ignore`) may change the result.
pub fn walk(
    root: &Path,
    listed: &[PathBuf],
    ignored: &[PathBuf],
    use_gitignore: bool,
) -> Vec<Result<PathBuf, Unreadable>> {
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .parents(false)
        .require_git(false)
        .ignore(false)
        .git_global(false)
        .git_exclude(false)
        .git_ignore(use_gitignore)
        .follow_links(false)
        .filter_entry({
            let root = root.to_path_buf();
            let (listed, ignored) = (listed.to_vec(), ignored.to_vec());
            move |entry| {
                let rel = entry.path().strip_prefix(&root).unwrap_or(entry.path());
                entry.file_name() != ".git"
                    && listed
                        .iter()
                        .any(|l| rel.starts_with(l) || l.starts_with(rel))
                    && !ignored.iter().any(|i| rel.starts_with(i))
            }
        })
        .build();
    let mut out = Vec::new();
    for entry in walker {
        match entry {
            Ok(e) if !e.file_type().is_some_and(|t| t.is_dir()) => {
                out.push(Ok(e
                    .path()
                    .strip_prefix(root)
                    .unwrap_or(e.path())
                    .to_path_buf()));
            }
            Ok(_) => {}
            Err(e) => out.push(Err(unreadable(root, &e))),
        }
    }
    out
}

/// A folder the walk couldn't enter: its path from the root, and why, with no machine path in it.
pub struct Unreadable {
    pub path: PathBuf,
    pub why: String,
}

fn unreadable(root: &Path, error: &ignore::Error) -> Unreadable {
    fn path_of(e: &ignore::Error) -> Option<&Path> {
        match e {
            ignore::Error::WithPath { path, .. } => Some(path),
            ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
                path_of(err)
            }
            ignore::Error::Partial(errors) => errors.iter().find_map(path_of),
            _ => None,
        }
    }
    let path = path_of(error).map_or(PathBuf::new(), |p| {
        p.strip_prefix(root).unwrap_or(p).to_path_buf()
    });
    let why = error
        .io_error()
        .map_or("unknown error".to_string(), |e| e.kind().to_string());
    Unreadable { path, why }
}

/// The files that are read, and how many the repo's `.gitignore` files left out.
pub struct Scan {
    pub files: BTreeSet<PathBuf>,
    pub errors: Vec<Unreadable>,
    pub left_out: usize,
}

pub fn scan(root: &Path, listed: &[PathBuf], ignored: &[PathBuf]) -> Scan {
    let mut files = BTreeSet::new();
    let mut errors = Vec::new();
    for entry in walk(root, listed, ignored, true) {
        match entry {
            Ok(path) => {
                files.insert(path);
            }
            Err(e) => errors.push(e),
        }
    }
    let all = walk(root, listed, ignored, false)
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>();
    Scan {
        left_out: all.difference(&files).count(),
        files,
        errors,
    }
}
