//! Durable atomic file writes via temp-file creation, `sync_all`, rename, and directory sync.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
const MAX_TEMP_ATTEMPTS: usize = 64;

struct TempGuard<'a> {
    path: &'a Path,
    armed: bool,
}

impl Drop for TempGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(self.path);
        }
    }
}

/// Flushes directory metadata to durable storage on Unix; no-op on non-Unix targets.
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let handle = fs::File::open(dir)?;
        handle.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Ok(())
    }
}

/// Returns the parent directory of `path`.
///
/// Maps root-only paths (such as `"/"` or `"///"`) to `"/"`, and maps `None`
/// or an empty parent on relative paths to `"."`.
pub(crate) fn normalized_parent(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        None if path.is_absolute() => Path::new("/"),
        _ => Path::new("."),
    }
}

fn has_trailing_separator(path: &Path) -> bool {
    let bytes = path.as_os_str().as_encoded_bytes();
    bytes.ends_with(b"/") || (cfg!(windows) && bytes.ends_with(b"\\"))
}

/// Atomically writes `bytes` to `path` via a unique sibling temp file.
///
/// Allocates `.{file_name}.tmp.{pid}.{seq}.{nanos}` with `create_new(true)` (retrying
/// on [`io::ErrorKind::AlreadyExists`]), unlinks it on drop if any step before rename
/// fails, writes all bytes, calls `sync_all()`, closes the handle, renames over `path`,
/// and calls [`sync_dir`] on the normalized parent directory.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write_inner(path, bytes, true)
}

/// As [`atomic_write`], but skips the parent-directory `sync_all()` so callers
/// writing a batch of files can call [`sync_dir`] once after the group.
pub(crate) fn atomic_write_nodirsync(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write_inner(path, bytes, false)
}

fn atomic_write_inner(path: &Path, bytes: &[u8], dir_sync: bool) -> io::Result<()> {
    if has_trailing_separator(path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "target path must not end with a directory separator",
        ));
    }
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target path has no file name"))?
        .to_string_lossy();
    let parent = normalized_parent(path);
    let pid = std::process::id();

    let (tmp_path, file) = {
        let mut created = None;
        for _ in 0..MAX_TEMP_ATTEMPTS {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let candidate = parent.join(format!(".{file_name}.tmp.{pid}.{seq}.{nanos}"));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(handle) => {
                    created = Some((candidate, handle));
                    break;
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            }
        }
        created.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "failed to allocate unique temporary file",
            )
        })?
    };

    let mut guard = TempGuard {
        path: &tmp_path,
        armed: true,
    };
    // Rebind after `guard` so `file` is dropped (closed) before `TempGuard::drop` unlinks it.
    let mut file = file;

    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp_path, path)?;
    guard.armed = false;
    if dir_sync {
        sync_dir(parent)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn unique_test_dir(label: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "graphlaw-fs-atomic-{label}-{}-{seq}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn atomic_write_overwrites_and_cleans_temp_files() {
        let dir = unique_test_dir("overwrite");
        let target = dir.join("state.bin");

        atomic_write(&target, b"first-version").expect("initial atomic write");
        assert_eq!(fs::read(&target).expect("read first"), b"first-version");

        atomic_write(&target, b"second").expect("overwrite atomic write");
        assert_eq!(fs::read(&target).expect("read second"), b"second");

        let entries: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .map(|e| e.expect("dir entry").file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("state.bin")]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalized_parent_handles_bare_relative_filename() {
        assert_eq!(normalized_parent(Path::new("receipt.json")), Path::new("."));
        assert_eq!(normalized_parent(Path::new("")), Path::new("."));
        assert_eq!(
            normalized_parent(Path::new("sub/receipt.json")),
            Path::new("sub")
        );
        assert_eq!(
            normalized_parent(Path::new("/receipt.json")),
            Path::new("/")
        );
        assert_eq!(normalized_parent(Path::new("/")), Path::new("/"));
        assert_eq!(normalized_parent(Path::new("///")), Path::new("/"));
    }

    #[test]
    fn atomic_write_rejects_invalid_target_paths() {
        let dir = unique_test_dir("invalid");
        let trailing = dir.join("target").to_string_lossy().to_string() + "/";
        let dot = dir.join(".");
        let dotdot = dir.join("..");
        let invalid = [
            Path::new(""),
            Path::new("/"),
            Path::new("."),
            Path::new(".."),
            Path::new("///"),
            Path::new(&trailing),
            dot.as_path(),
            dotdot.as_path(),
        ];

        for path in invalid {
            let err = atomic_write(path, b"data").expect_err("expected InvalidInput");
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "path={path:?}");
            let err = atomic_write_nodirsync(path, b"data").expect_err("expected InvalidInput");
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "path={path:?}");
        }

        let entries: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .map(|e| e.expect("dir entry").file_name())
            .collect();
        assert!(entries.is_empty(), "leftover temp files: {entries:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_nodirsync_writes_and_cleans_temp_files() {
        let dir = unique_test_dir("nodirsync");
        let target = dir.join("batch.bin");

        atomic_write_nodirsync(&target, b"batch-payload").expect("nodirsync write");
        sync_dir(&dir).expect("sync dir");
        assert_eq!(fs::read(&target).expect("read"), b"batch-payload");

        let entries: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .map(|e| e.expect("dir entry").file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("batch.bin")]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn temp_guard_cleans_up_when_rename_fails_on_directory_target() {
        let dir = unique_test_dir("rename-fail");
        let target_dir = dir.join("existing_dir");
        fs::create_dir(&target_dir).expect("create target dir");

        let err = atomic_write(&target_dir, b"cannot-overwrite-dir")
            .expect_err("rename over directory must fail");
        assert_ne!(err.kind(), io::ErrorKind::InvalidInput);

        let entries: Vec<_> = fs::read_dir(&dir)
            .expect("read dir")
            .map(|e| e.expect("dir entry").file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("existing_dir")]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_dir_handles_valid_empty_and_missing_paths() {
        let dir = unique_test_dir("sync-dir");
        sync_dir(&dir).expect("sync existing dir");
        sync_dir(Path::new("")).expect("sync empty path as current dir");
        let err = sync_dir(&dir.join("does-not-exist")).expect_err("sync missing dir");
        assert_eq!(err.kind(), io::ErrorKind::NotFound);

        let _ = fs::remove_dir_all(&dir);
    }
}
