//! Reading `precedent.toml` when it is a link or holds a mistake: nothing but a regular file is
//! read, and no line of it is ever printed.

mod common;

use common::{Temp, run};
use std::os::unix::fs::symlink;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_mistake_is_placed_without_printing_the_line() {
    // Built here, so no file of this repo holds anything that looks like a secret.
    let value = ["Zq7", "Rv2", "Lm9"].repeat(3).concat();
    let t = Temp::new("toml-env");
    t.write("app.env", format!("# made up\nDB_PASS={value}/{value}\n"));
    symlink("app.env", t.path().join("precedent.toml")).unwrap();
    let ran = run(t.path(), &["check"]);
    assert_eq!(ran.code, 2, "{}{}", ran.out, ran.err);
    assert!(!ran.err.contains(&value), "{}", ran.err);
    assert!(!ran.out.contains(&value), "{}", ran.out);
    assert!(ran.err.contains("line 2, column "), "{}", ran.err);
}

#[test]
fn a_named_pipe_is_never_opened() {
    let t = Temp::new("toml-pipe");
    let made = Command::new("mkfifo")
        .arg(t.path().join("pipe"))
        .status()
        .unwrap();
    assert!(made.success());
    symlink("pipe", t.path().join("precedent.toml")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_precedent"))
        .arg("check")
        .current_dir(t.path())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(10) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("check was still reading after 10 seconds");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let ran = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(2), "{err}");
    assert!(err.contains("isn't a regular file"), "{err}");
}

#[test]
fn a_wrong_key_or_value_is_still_named() {
    for (tag, toml, named) in [
        ("unknown", "decisions = \"D.md\"\nrulez = \"a\"\n", "rulez"),
        ("one", "decisions = 4242\n", "decisions takes one path"),
        (
            "item",
            "decisions = \"D.md\"\ncode = [4242]\n",
            "code takes a list of paths",
        ),
    ] {
        let t = Temp::new(&format!("toml-{tag}"));
        t.write("precedent.toml", toml);
        let ran = run(t.path(), &["check"]);
        assert_eq!(ran.code, 2, "{}{}", ran.out, ran.err);
        assert!(ran.err.contains(named), "{}", ran.err);
    }
}
