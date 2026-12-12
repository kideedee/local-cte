//! Git calls: list a repo's tracked + untracked-not-ignored files, check that a path is a git working tree.
use anyhow::{Result, bail};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Tracked + untracked-not-ignored paths, sorted. Errors if `root` is not a git working tree.
pub fn list_files(root: &str) -> Result<Vec<String>> {
    let r = Command::new("git")
        .args(["-C", root, "ls-files", "-co", "--exclude-standard", "-z"])
        .output()?;
    if !r.status.success() {
        bail!(
            "{}",
            if Path::new(root).is_dir() {
                "not a git working tree"
            } else {
                "path not found"
            }
        );
    }
    let all: BTreeSet<_> = String::from_utf8_lossy(&r.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    Ok(all.into_iter().collect())
}

pub fn is_git_tree(path: &str) -> bool {
    Command::new("git")
        .args(["-C", path, "rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|r| r.status.success() && String::from_utf8_lossy(&r.stdout).trim() == "true")
}
