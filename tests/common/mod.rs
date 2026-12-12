//! Helpers shared by the ingest / retrieve integration tests: git working trees in a temp dir.
#![allow(dead_code)] // each test binary uses some of them
use std::path::Path;
use std::process::Command;

pub fn git(d: &Path, args: &[&str]) {
    let o = Command::new("git")
        .arg("-C")
        .arg(d)
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

pub fn commit_all(d: &Path) {
    git(d, &["add", "."]);
    git(
        d,
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@b",
            "commit",
            "-q",
            "-m",
            "x",
        ],
    );
}

/// `git init` a fresh working tree `root/name` holding `files` (relative path -> text).
pub fn repo(root: &Path, name: &str, files: &[(&str, String)]) -> std::path::PathBuf {
    let r = root.join(name);
    std::fs::create_dir_all(&r).unwrap();
    git(&r, &["init", "-q"]);
    for (rel, c) in files {
        write(&r, rel, c);
    }
    r
}

pub fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}
