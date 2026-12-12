//! Local files: read text / TOML, stat, and the cross-process index lock (flock on `config::lock_path()`; the OS drops
//! it when the holder dies, SIGKILL included).
use crate::config;
use anyhow::{Context, Result};
use std::fs::{self, File, TryLockError};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// File text, or None for directories/symlinks/missing/too big/binary/unreadable.
pub fn read_text(path: &str, max_size: Option<u64>) -> Option<String> {
    if path.ends_with('/')
        || fs::symlink_metadata(path).ok()?.is_symlink()
        || !Path::new(path).is_file()
    {
        return None; // nested git repo entries end with '/'; deleted-but-tracked files are missing
    }
    if max_size.is_some_and(|m| fs::metadata(path).map_or(true, |md| md.len() > m)) {
        return None;
    }
    let data = fs::read(path).ok()?;
    if data[..data.len().min(8192)].contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(&data).into_owned())
}

pub fn read_toml(path: &str) -> Result<toml::Table> {
    if !Path::new(path).is_file() {
        return Ok(toml::Table::new());
    }
    fs::read_to_string(path)
        .with_context(|| format!("read {path}"))?
        .parse()
        .with_context(|| format!("parse {path}"))
}

/// (size in bytes, mtime in ns)
pub fn file_stat(path: &str) -> Result<(u64, i64)> {
    let m = fs::metadata(path).with_context(|| format!("stat {path}"))?;
    Ok((m.len(), m.mtime() * 1_000_000_000 + m.mtime_nsec()))
}

/// Size in bytes, 0 for a missing file.
pub fn file_size(path: impl AsRef<Path>) -> Result<u64> {
    match fs::metadata(path) {
        Ok(m) => Ok(m.len()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e.into()),
    }
}

/// `Some(lock)` once the lock is held (waiting up to `wait`), `None` otherwise. Dropping the file releases it.
pub fn index_lock_at(path: &Path, wait: Duration) -> Result<Option<File>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let f = File::options()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let end = Instant::now() + wait;
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Some(f)),
            Err(TryLockError::WouldBlock) if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(200))
            }
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e.into()),
        }
    }
}
pub fn index_lock(wait: Duration) -> Result<Option<File>> {
    index_lock_at(&config::lock_path(), wait)
}

pub fn all_exist<I: IntoIterator<Item = impl AsRef<Path>>>(paths: I) -> bool {
    paths.into_iter().all(|p| p.as_ref().is_file())
}
