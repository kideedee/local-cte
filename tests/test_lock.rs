use context_engine::sources::{index_lock_at, list_files, read_text};
use std::time::{Duration, Instant};

#[test]
fn test_lock_held_by_other_holder_then_released() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("home/index.lock");
    let held = index_lock_at(&path, Duration::ZERO).unwrap();
    assert!(held.is_some());
    let start = Instant::now();
    assert!(
        index_lock_at(&path, Duration::from_millis(500))
            .unwrap()
            .is_none()
            && start.elapsed() >= Duration::from_millis(500)
    );
    drop(held); // the OS releases the flock when the holder goes away
    assert!(index_lock_at(&path, Duration::ZERO).unwrap().is_some());
}

#[test]
fn test_read_text_and_list_files() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("a.txt"), "héllo").unwrap();
    std::fs::write(d.join("bin"), b"ab\0cd").unwrap();
    std::os::unix::fs::symlink(d.join("a.txt"), d.join("link")).unwrap();
    let p = |n: &str| d.join(n).to_string_lossy().to_string();
    assert_eq!(read_text(&p("a.txt"), None).as_deref(), Some("héllo"));
    assert_eq!(read_text(&p("a.txt"), Some(3)), None); // too big
    assert_eq!(
        (
            read_text(&p("bin"), None),
            read_text(&p("link"), None),
            read_text(&p("missing"), None),
            read_text(&format!("{}/", d.display()), None)
        ),
        (None, None, None, None)
    );
    assert_eq!(
        list_files("/definitely/not/here").unwrap_err().to_string(),
        "path not found"
    );
    assert_eq!(
        list_files(&d.to_string_lossy()).unwrap_err().to_string(),
        "not a git working tree"
    );
    let git = |a: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(d)
                .args(a)
                .output()
                .unwrap()
                .status
                .success()
        )
    };
    git(&["init", "-q"]);
    std::fs::write(d.join(".gitignore"), "ignored\n").unwrap();
    std::fs::write(d.join("ignored"), "x").unwrap();
    assert_eq!(
        list_files(&d.to_string_lossy()).unwrap(),
        [".gitignore", "a.txt", "bin", "link"]
    );
}
