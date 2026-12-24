//! The only two ways `init` writes a file: a new one, and a hook with the block added.
//! Both write beside the file first, so a crash can't leave half of one in place.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A file in the same folder, under a name nobody uses, holding `content`.
/// It is removed again unless it is renamed away.
struct Aside(PathBuf);

impl Aside {
    fn new(path: &Path, content: &[u8], mode: u32) -> io::Result<Aside> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let aside = path.with_file_name(format!(".{name}.{}.{nanos}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&aside)?;
        let aside = Aside(aside);
        file.write_all(content)?;
        file.sync_all()?;
        Ok(aside)
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Writes a new file with `mode`, less what the umask takes away.
/// One that is already there is never replaced, even if it appeared just now.
pub fn create(path: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    let aside = Aside::new(path, content, mode)?;
    match fs::hard_link(&aside.0, path) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => create_in_place(path, content, mode),
        linked => linked,
    }
}

/// For file systems that have no hard links. This still refuses to replace.
fn create_in_place(path: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    let written = file.write_all(content);
    if written.is_err() {
        let _ = fs::remove_file(path);
    }
    written
}

/// Puts `after` where `before` is, keeping the mode. Stops if the file is no longer `before`.
///
/// The result is a new file. Extra file attributes are not carried over, and a second name the old
/// file had elsewhere (a hard link) keeps the old text. That is safer than writing into a file
/// that may be shared.
pub fn replace(path: &Path, before: &[u8], after: &[u8]) -> io::Result<()> {
    let mode = fs::metadata(path)?.permissions();
    let aside = Aside::new(path, after, 0o600)?;
    fs::set_permissions(&aside.0, mode)?;
    let linked = fs::symlink_metadata(path)?.is_symlink();
    if linked || fs::read(path)? != before {
        return Err(io::Error::other(
            "it changed while precedent was working, so it was left alone",
        ));
    }
    fs::rename(&aside.0, path)
}

#[cfg(test)]
mod tests {
    use super::{create, create_in_place, replace};
    use std::fs;

    fn folder(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("precedent-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    // What stands between planning a write and making it is only this.
    #[test]
    fn a_file_that_appeared_in_between_is_not_replaced() {
        let dir = folder("create");
        let path = dir.join("precedent.toml");
        fs::write(&path, "theirs\n").unwrap();
        let result = create(&path, b"ours\n", 0o666);
        let kept = fs::read_to_string(&path).unwrap();
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(result.is_err());
        assert_eq!(kept, "theirs\n");
        assert_eq!(count, 1, "nothing is left beside it");
    }

    #[test]
    fn without_hard_links_a_file_is_still_never_replaced() {
        let dir = folder("inplace");
        let path = dir.join("precedent.toml");
        fs::write(&path, "theirs\n").unwrap();
        let refused = create_in_place(&path, b"ours\n", 0o666);
        let kept = fs::read_to_string(&path).unwrap();
        let new = dir.join("DECISIONS.md");
        let made = create_in_place(&new, b"ours\n", 0o666);
        let written = fs::read_to_string(&new).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert!(refused.is_err());
        assert_eq!(kept, "theirs\n");
        assert!(made.is_ok());
        assert_eq!(written, "ours\n");
    }

    #[test]
    fn a_hook_that_changed_in_between_is_left_as_it_is_now() {
        let dir = folder("replace");
        let path = dir.join("pre-commit");
        fs::write(&path, "newer\n").unwrap();
        let result = replace(&path, b"older\n", b"ours\n");
        let kept = fs::read_to_string(&path).unwrap();
        let count = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(result.is_err());
        assert_eq!(kept, "newer\n");
        assert_eq!(count, 1, "nothing is left beside it");
    }
}
