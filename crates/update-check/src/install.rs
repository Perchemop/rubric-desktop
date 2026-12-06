//! Portable self-replace install (Linux slice).
//!
//! Contract:
//!
//! * This module only ever consumes a zip that
//!   [`crate::download_and_verify_asset`] already verified (manifest
//!   signature first, then SHA-256); verification stays strictly upstream of
//!   any swap.
//! * [`extract_verified_zip`] unpacks the verified zip into a staging dir,
//!   refusing unsafe entry paths (zip-slip) and preserving unix file modes
//!   where the zip carries them.
//! * [`install_portable`] swaps the staged binary over the running one with
//!   two same-filesystem renames (running binary to `rubric.old`, staged
//!   binary to `rubric`) and fsyncs the result. On any failure after the
//!   first rename the old binary is renamed back (rollback) and an honest
//!   `Err` is returned. The backup is never deleted here:
//!   [`cleanup_stale_backup`] removes it on the next start, once the new
//!   binary has proven itself.
//! * Paths are parameters on purpose: callers resolve the real exe directory
//!   (and tests pass temp dirs), so these functions never call
//!   `std::env::current_exe()` themselves.

use std::fs::File;
use std::io::copy;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

/// File name of the live binary inside the exe dir.
const BINARY_NAME: &str = "rubric";

/// File name the running binary is renamed to during the swap. It is kept
/// until [`cleanup_stale_backup`] runs at the next start.
const BACKUP_NAME: &str = "rubric.old";

/// Resolve a zip entry name into a path inside `staging_dir`, refusing
/// absolute paths, parent traversal and windows-style separators (zip-slip).
fn safe_entry_path(staging_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let rel = Path::new(name);
    let slips = rel.is_absolute()
        || name.contains('\\')
        || rel
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir));
    if slips {
        Err(format!(
            "zip entry {name:?} would land outside the staging dir (zip-slip refused)"
        ))
    } else {
        Ok(staging_dir.join(rel))
    }
}

/// Extract a verified release zip into `staging_dir`, returning the paths of
/// every extracted file. The caller picks the staged `rubric` binary out of
/// the result and hands it to [`install_portable`].
///
/// The archive's contents are trusted (they were verified upstream), but
/// extraction still defends the filesystem: unsafe entry paths are refused
/// and unix file modes are preserved where the zip carries them. The
/// `rubric` binary entry is always chmod 0755 so the swapped-in file stays
/// executable even when the archive omits unix modes.
pub fn extract_verified_zip(zip_path: &Path, staging_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(staging_dir)
        .map_err(|e| format!("could not create staging dir {staging_dir:?}: {e}"))?;
    let file = File::open(zip_path).map_err(|e| format!("could not open {zip_path:?}: {e}"))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("could not read zip archive {zip_path:?}: {e}"))?;
    // Defense in depth: refuse archives whose local file headers disagree
    // with the central directory (the zip-cloaking parser differential,
    // RUSTSEC-2026-0429). The archive was signature-verified upstream; this
    // check still closes the gap between what was verified and what the
    // reader extracts.
    archive
        .validate_header_consistency()
        .map_err(|e| format!("zip archive failed the header-consistency check: {e}"))?;
    let mut extracted = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("could not read zip entry {index}: {e}"))?;
        // Own the name so the borrow of `entry` ends before the copy below.
        let name = entry
            .name()
            .map_err(|e| format!("could not read zip entry {index} name: {e}"))?
            .into_owned();
        let target = safe_entry_path(staging_dir, &name)?;
        if entry.is_dir() {
            std::fs::create_dir_all(&target)
                .map_err(|e| format!("could not create staged dir {target:?}: {e}"))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("could not create staged dir {parent:?}: {e}"))?;
        }
        let mut out = File::create(&target)
            .map_err(|e| format!("could not create staged file {target:?}: {e}"))?;
        copy(&mut entry, &mut out)
            .map_err(|e| format!("could not extract zip entry {name:?}: {e}"))?;
        drop(out);
        let is_binary = Path::new(&name).file_name().and_then(|n| n.to_str()) == Some(BINARY_NAME);
        let mode = if is_binary {
            0o755
        } else {
            entry.unix_mode().unwrap_or(0o644)
        };
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode))
            .map_err(|e| format!("could not set mode {mode:o} on {target:?}: {e}"))?;
        extracted.push(target);
    }
    Ok(extracted)
}

/// Atomically replace the running `rubric` binary in `exe_dir` with
/// `staged_bin`.
///
/// Steps (all within `exe_dir`, so every rename is same-filesystem and
/// atomic): chmod the staged binary 0755, rename the running binary to
/// `rubric.old`, rename the staged binary to `rubric`, then fsync the new
/// file and the directory. On any failure after the first rename the old
/// binary is renamed back and an `Err` is returned; if even the rollback
/// fails, `rubric.old` is kept and the error names it.
pub fn install_portable(staged_bin: &Path, exe_dir: &Path) -> Result<(), String> {
    install_portable_with(staged_bin, exe_dir, |from, to| {
        std::fs::rename(from, to).map_err(|e| format!("rename {from:?} to {to:?} failed: {e}"))
    })
}

/// [`install_portable`] with an injectable rename operation, so tests can
/// fail the second rename and exercise the rollback path.
pub fn install_portable_with<F>(
    staged_bin: &Path,
    exe_dir: &Path,
    rename_op: F,
) -> Result<(), String>
where
    F: Fn(&Path, &Path) -> Result<(), String>,
{
    if !staged_bin.is_file() {
        return Err(format!("staged binary {staged_bin:?} is missing"));
    }
    // The staged binary must be executable before it takes the live name.
    std::fs::set_permissions(staged_bin, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("could not chmod staged binary {staged_bin:?}: {e}"))?;
    let live = exe_dir.join(BINARY_NAME);
    let backup = exe_dir.join(BACKUP_NAME);

    // First rename: move the running binary aside. Failure here is clean:
    // nothing has been replaced yet, so there is nothing to roll back.
    rename_op(&live, &backup)?;

    // Second rename: move the staged binary into place. Any failure from
    // here on must roll the old binary back; the backup is never deleted
    // before the new binary is fsynced in place.
    if let Err(swap_err) = rename_op(staged_bin, &live) {
        return match rename_op(&backup, &live) {
            Ok(()) => Err(format!(
                "update swap failed ({swap_err}); the previous version was restored"
            )),
            Err(rollback_err) => Err(format!(
                "update swap failed ({swap_err}) and restoring the previous binary failed \
                 too ({rollback_err}); the old binary is preserved as {backup:?} and must \
                 be restored manually"
            )),
        };
    }

    // fsync the new binary and the containing directory so the swap survives
    // a crash or power loss.
    if let Err(sync_err) = fsync_path(&live).and_then(|()| fsync_dir(exe_dir)) {
        // The new binary is in place but not durably written. Try to restore
        // the old one; if even that fails, keep the backup and say so.
        let _ = std::fs::remove_file(&live);
        return match rename_op(&backup, &live) {
            Ok(()) => Err(format!(
                "update was swapped in but could not be synced ({sync_err}); the previous \
                 version was restored"
            )),
            Err(rollback_err) => Err(format!(
                "update was swapped in but could not be synced ({sync_err}); restoring the \
                 previous binary failed too ({rollback_err}); the old binary is preserved \
                 as {backup:?} and must be restored manually"
            )),
        };
    }
    Ok(())
}

/// Remove a leftover `rubric.old` backup from a previous successful install.
/// Called at the next app start, once the new binary has proven itself. A
/// missing backup is success; any other removal problem is an `Err` so the
/// backup is never silently lost.
pub fn cleanup_stale_backup(exe_dir: &Path) -> Result<(), String> {
    let backup = exe_dir.join(BACKUP_NAME);
    match std::fs::remove_file(&backup) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("could not remove stale backup {backup:?}: {e}")),
    }
}

/// fsync a single file.
fn fsync_path(path: &Path) -> Result<(), String> {
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(|e| format!("could not fsync {path:?}: {e}"))
}

/// fsync a directory so a rename inside it is durable.
fn fsync_dir(dir: &Path) -> Result<(), String> {
    File::open(dir)
        .and_then(|file| file.sync_all())
        .map_err(|e| format!("could not fsync directory {dir:?}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Build a zip in memory with the zip crate and return the bytes, so the
    /// extraction tests exercise real archives without network or on-disk
    /// fixtures.
    fn fixture_zip(entries: &[(&str, u32, &[u8])]) -> Vec<u8> {
        let cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(cursor);
        for (name, mode, content) in entries {
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .unix_permissions(*mode);
            writer.start_file(*name, options).expect("start zip entry");
            writer.write_all(content).expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    /// Unique temp dir per test (tests run in parallel; std::process::id
    /// plus the tag keeps them apart).
    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rubric_install_test_{}_{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn safe_entry_path_refuses_traversal_and_absolute_names() {
        let staging = Path::new("/tmp/staging");
        assert!(safe_entry_path(staging, "../evil.sh").is_err());
        assert!(safe_entry_path(staging, "/etc/passwd").is_err());
        assert!(safe_entry_path(staging, "sub/../../evil").is_err());
        assert!(safe_entry_path(staging, "a\\b.exe").is_err());
        assert_eq!(
            safe_entry_path(staging, "rubric").ok().as_deref(),
            Some(staging.join("rubric").as_path())
        );
        assert!(safe_entry_path(staging, "docs/readme.txt").is_ok());
    }

    #[test]
    fn extract_verified_zip_extracts_fixture_entries() {
        let staging = temp_dir("extract");
        let zip_path = staging.parent().unwrap().join("fixture.zip");
        std::fs::write(
            &zip_path,
            fixture_zip(&[
                ("rubric", 0o755, b"#!/bin/sh\necho new\n".as_slice()),
                ("docs/readme.txt", 0o644, b"hello\n".as_slice()),
            ]),
        )
        .expect("write fixture zip");
        let extracted = extract_verified_zip(&zip_path, &staging).expect("extract");
        assert_eq!(extracted.len(), 2, "both file entries are reported");
        assert!(
            extracted
                .iter()
                .any(|p| p.file_name().and_then(|n| n.to_str()) == Some("rubric")),
            "the staged binary path is in the result: {extracted:?}"
        );
        assert_eq!(
            std::fs::read(staging.join("rubric")).expect("read staged binary"),
            b"#!/bin/sh\necho new\n"
        );
        assert_eq!(
            std::fs::read(staging.join("docs/readme.txt")).expect("read nested entry"),
            b"hello\n"
        );
    }

    #[test]
    fn extract_preserves_modes_and_chmods_binary_0755() {
        let staging = temp_dir("modes");
        let zip_path = staging.parent().unwrap().join("modes.zip");
        std::fs::write(
            &zip_path,
            fixture_zip(&[
                ("rubric", 0o700, b"bin".as_slice()),
                ("data.txt", 0o600, b"data".as_slice()),
            ]),
        )
        .expect("write fixture zip");
        extract_verified_zip(&zip_path, &staging).expect("extract");
        let bin_mode = std::fs::metadata(staging.join("rubric"))
            .expect("staged binary exists")
            .permissions()
            .mode();
        assert_eq!(
            bin_mode & 0o777,
            0o755,
            "the binary entry is chmod 0755 even when the zip says 0700"
        );
        let data_mode = std::fs::metadata(staging.join("data.txt"))
            .expect("staged data file exists")
            .permissions()
            .mode();
        assert_eq!(
            data_mode & 0o777,
            0o600,
            "non-binary entries keep the mode stored in the zip"
        );
    }

    #[test]
    fn install_portable_swaps_binary_and_keeps_backup_until_cleanup() {
        let dir = temp_dir("swap");
        let live = dir.join("rubric");
        std::fs::write(&live, b"old binary").expect("write old binary");
        let staging = temp_dir("swap_staging");
        let staged = staging.join("rubric");
        std::fs::write(&staged, b"new binary").expect("write staged binary");

        install_portable(&staged, &dir).expect("install succeeds");

        assert_eq!(
            std::fs::read(&live).expect("read live binary"),
            b"new binary",
            "the staged binary now holds the live name"
        );
        let mode = std::fs::metadata(&live)
            .expect("live binary exists")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755, "the swapped-in binary is 0755");
        let backup = dir.join("rubric.old");
        assert_eq!(
            std::fs::read(&backup).expect("read backup"),
            b"old binary",
            "the backup is kept until the next start"
        );
        cleanup_stale_backup(&dir).expect("cleanup removes the backup");
        assert!(!backup.exists(), "backup is gone after cleanup");
    }

    #[test]
    fn install_portable_rolls_back_when_second_rename_fails() {
        let dir = temp_dir("rollback");
        let live = dir.join("rubric");
        std::fs::write(&live, b"old binary").expect("write old binary");
        let staged = dir.join("staged-rubric");
        std::fs::write(&staged, b"new binary").expect("write staged binary");

        // Fail exactly the second rename (the one from the staged binary).
        let staged_path = staged.clone();
        let fail_second = move |from: &Path, to: &Path| {
            if from == staged_path {
                return Err("injected second-rename failure".to_string());
            }
            std::fs::rename(from, to).map_err(|e| e.to_string())
        };
        let err = install_portable_with(&staged, &dir, fail_second).expect_err("must fail");
        assert!(
            err.contains("restored"),
            "honest rollback message, got: {err}"
        );
        assert_eq!(
            std::fs::read(&live).expect("read live binary"),
            b"old binary",
            "the previous binary is back in place"
        );
        assert!(
            !dir.join("rubric.old").exists(),
            "the backup moved back into the live name"
        );
    }

    #[test]
    fn install_portable_keeps_backup_and_names_it_when_rollback_fails() {
        let dir = temp_dir("rollback_fail");
        let live = dir.join("rubric");
        std::fs::write(&live, b"old binary").expect("write old binary");
        let staged = dir.join("staged-rubric");
        std::fs::write(&staged, b"new binary").expect("write staged binary");

        // Let only the first rename (live -> backup) through; the second
        // rename and the rollback both fail.
        let live_path = live.clone();
        let fail_all_but_first = move |from: &Path, to: &Path| {
            if from == live_path {
                return std::fs::rename(from, to).map_err(|e| e.to_string());
            }
            Err(format!("injected rename failure for {from:?}"))
        };
        let err = install_portable_with(&staged, &dir, fail_all_but_first).expect_err("must fail");
        assert!(
            err.contains("rubric.old"),
            "the error must name the preserved backup, got: {err}"
        );
        assert!(
            !live.exists(),
            "the live name is empty after the double failure"
        );
        assert_eq!(
            std::fs::read(dir.join("rubric.old")).expect("backup kept"),
            b"old binary",
            "the backup survives a failed rollback"
        );
    }

    #[test]
    fn cleanup_stale_backup_removes_backup_and_tolerates_absence() {
        let dir = temp_dir("cleanup");
        let backup = dir.join("rubric.old");
        std::fs::write(&backup, b"stale").expect("write stale backup");
        cleanup_stale_backup(&dir).expect("cleanup removes the backup");
        assert!(!backup.exists());
        // An already-absent backup is a success, not an error.
        cleanup_stale_backup(&dir).expect("cleanup is idempotent");
    }
}
