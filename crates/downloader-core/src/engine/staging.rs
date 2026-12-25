use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use uuid::Uuid;

use crate::error::CoreError;

pub const STAGING_PARENT_DIR_NAME: &str = ".downloader-tmp";
pub const ORPHAN_STAGING_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Per-output-directory commit lock map so concurrent jobs writing to the same folder
/// never race on filename collision resolution.
#[derive(Default)]
pub struct OutputDirCommitLocks {
    locks: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
}

impl OutputDirCommitLocks {
    pub fn lock_for(&self, output_dir: &Path) -> Arc<Mutex<()>> {
        let key = fs::canonicalize(output_dir).unwrap_or_else(|_| output_dir.to_path_buf());
        let mut guard = self.locks.lock().expect("commit lock map poisoned");
        guard
            .entry(key)
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }
}

/// RAII staging directory guard: removes `<staging_dir>` on drop (success, error, or cancellation)
/// and removes empty `<output_dir>/.downloader-tmp/` so the user's Downloads folder stays spotless.
pub struct StagingGuard {
    staging_dir: PathBuf,
    cleanup_parent_if_empty: Option<PathBuf>,
}

impl StagingGuard {
    /// Create `<output_dir>/.downloader-tmp/<job_id>/`, falling back to `<fallback_root>/<job_id>/`.
    pub fn create(
        output_dir: &Path,
        fallback_root: &Path,
        job_id: &str,
    ) -> Result<Self, CoreError> {
        let primary_parent = output_dir.join(STAGING_PARENT_DIR_NAME);
        let primary = primary_parent.join(job_id);
        if fs::create_dir_all(&primary).is_ok() {
            return Ok(Self {
                staging_dir: primary,
                cleanup_parent_if_empty: Some(primary_parent),
            });
        }

        let fallback = fallback_root.join(job_id);
        fs::create_dir_all(&fallback).map_err(|err| {
            CoreError::InternalIo(format!(
                "Could not create staging directory in {} or {}: {err}",
                primary.display(),
                fallback.display()
            ))
        })?;

        Ok(Self {
            staging_dir: fallback,
            cleanup_parent_if_empty: None,
        })
    }

    pub fn path(&self) -> &Path {
        &self.staging_dir
    }
}

impl Drop for StagingGuard {
    fn drop(&mut self) {
        remove_dir_all_resilient(&self.staging_dir);
        if let Some(parent) = &self.cleanup_parent_if_empty {
            // `remove_dir` only removes the directory if it is completely empty.
            remove_empty_dir_resilient(parent);
        }
    }
}

#[cfg(windows)]
fn remove_dir_all_resilient(path: &Path) {
    if fs::remove_dir_all(path).is_ok() || !path.exists() {
        return;
    }

    // On Windows, a just-terminated child process can briefly hold a handle on its
    // current working directory for a few milliseconds after exit.
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(25));
        if fs::remove_dir_all(path).is_ok() || !path.exists() {
            return;
        }
    }
}

#[cfg(not(windows))]
fn remove_dir_all_resilient(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

#[cfg(windows)]
fn remove_empty_dir_resilient(path: &Path) {
    if fs::remove_dir(path).is_ok() || !path.exists() {
        return;
    }

    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(25));
        if fs::remove_dir(path).is_ok() || !path.exists() {
            return;
        }
    }
}

#[cfg(not(windows))]
fn remove_empty_dir_resilient(path: &Path) {
    let _ = fs::remove_dir(path);
}

/// Sweep orphaned staging subdirectories older than `max_age` (default 24h) left behind by crashes.
pub fn sweep_orphaned_staging_dirs(staging_roots: &[PathBuf], max_age: Duration) {
    let now = SystemTime::now();
    for root in staging_roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if let Ok(age) = now.duration_since(modified) {
                if age >= max_age {
                    let _ = fs::remove_dir_all(&path);
                }
            }
        }
        // Clean empty `.downloader-tmp` parent if completely empty now.
        if root.file_name().and_then(|n| n.to_str()) == Some(STAGING_PARENT_DIR_NAME) {
            let _ = fs::remove_dir(root);
        }
    }
}

/// Strip the internal `%(autonumber)04d__%(id)s__` prefix from a staged filename.
pub fn strip_staged_prefix(file_name: &str) -> &str {
    let Some(first_sep) = file_name.find("__") else {
        return file_name;
    };
    let prefix_num = &file_name[..first_sep];
    if prefix_num.len() < 4 || !prefix_num.bytes().all(|b| b.is_ascii_digit()) {
        return file_name;
    }
    let after_first = &file_name[first_sep + 2..];
    let Some(second_sep) = after_first.find("__") else {
        return file_name;
    };
    let remainder = &after_first[second_sep + 2..];
    if remainder.is_empty() {
        file_name
    } else {
        remainder
    }
}

fn split_stem_and_ext(file_name: &str) -> (String, String) {
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string());
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    (stem, ext)
}

fn platform_case_insensitive() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
}

fn normalize_stem(stem: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        stem.to_lowercase()
    } else {
        stem.to_string()
    }
}

fn file_name_from(stem: &str, ext: &str) -> String {
    if ext.is_empty() {
        stem.to_string()
    } else {
        format!("{stem}.{ext}")
    }
}

/// Compute a stem for a new `<stem>.<ext>` in `output_dir` that no file there uses, by exact string
/// comparison (never globs). Matches legacy `same`, `same1`, `same2` numbering and OS
/// case-sensitivity semantics.
pub fn resolve_unique_stem(
    output_dir: &Path,
    desired_stem: &str,
    ext: &str,
    taken_stems: &mut HashSet<String>,
) -> Result<String, CoreError> {
    resolve_unique_stem_with_case(
        output_dir,
        desired_stem,
        ext,
        taken_stems,
        platform_case_insensitive(),
    )
}

pub fn resolve_unique_stem_with_case(
    output_dir: &Path,
    desired_stem: &str,
    ext: &str,
    taken_stems: &mut HashSet<String>,
    case_insensitive: bool,
) -> Result<String, CoreError> {
    let mut existing_stems: HashSet<String> = HashSet::new();
    let entries = fs::read_dir(output_dir).map_err(|err| {
        CoreError::InternalIo(format!(
            "Could not read output directory {}: {err}",
            output_dir.display()
        ))
    })?;

    for entry in entries.flatten() {
        let path = entry.path();
        // Skip directories (e.g., `.downloader-tmp`); check files/symlinks for stem collisions.
        // The directory listing already carries each entry's type, so only symlinks (which may point
        // at a directory) need a `stat`. This runs once per committed file, over the whole folder.
        let is_dir = match entry.file_type() {
            Ok(kind) if !kind.is_symlink() => kind.is_dir(),
            _ => path.is_dir(),
        };
        if is_dir {
            continue;
        }
        if let Some(stem) = path.file_stem() {
            let stem_str = stem.to_string_lossy();
            existing_stems.insert(normalize_stem(&stem_str, case_insensitive));
        }
    }

    let mut suffix: usize = 0;
    let mut candidate = desired_stem.to_string();
    loop {
        let key = normalize_stem(&candidate, case_insensitive);
        // Filesystems also treat names as equal that differ here, such as composed and decomposed
        // accents on APFS. Ask before the move, which would silently replace that file.
        let on_disk = || {
            output_dir
                .join(file_name_from(&candidate, ext))
                .symlink_metadata()
                .is_ok()
        };
        if !taken_stems.contains(&key) && !existing_stems.contains(&key) && !on_disk() {
            taken_stems.insert(key);
            return Ok(candidate);
        }
        suffix += 1;
        candidate = format!("{desired_stem}{suffix}");
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedFile {
    pub final_path: PathBuf,
    pub desired_stem: String,
    pub final_stem: String,
    pub renamed: bool,
}

/// Atomically move a completed staged file into `output_dir` with collision-free naming.
pub fn commit_staged_file(
    staged_path: &Path,
    output_dir: &Path,
    taken_stems: &mut HashSet<String>,
    dir_lock: &Mutex<()>,
) -> Result<CommittedFile, CoreError> {
    let file_name = staged_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| {
            CoreError::InternalIo(format!(
                "Staged path has no filename: {}",
                staged_path.display()
            ))
        })?;

    let stripped = strip_staged_prefix(&file_name);
    let (desired_stem, ext) = split_stem_and_ext(stripped);

    let _guard = dir_lock
        .lock()
        .map_err(|_| CoreError::InternalIo("Output directory commit lock poisoned".to_string()))?;

    let final_stem = resolve_unique_stem(output_dir, &desired_stem, &ext, taken_stems)?;
    let final_path = output_dir.join(file_name_from(&final_stem, &ext));

    move_file_with_cross_device_fallback(staged_path, &final_path, output_dir)?;

    let renamed = final_stem != desired_stem;
    Ok(CommittedFile {
        final_path,
        desired_stem,
        final_stem,
        renamed,
    })
}

fn move_file_with_cross_device_fallback(
    src: &Path,
    dst: &Path,
    output_dir: &Path,
) -> Result<(), CoreError> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            if !is_cross_device_error(&rename_err) {
                return Err(CoreError::InternalIo(format!(
                    "Could not move staged file {} to {}: {rename_err}",
                    src.display(),
                    dst.display()
                )));
            }

            // EXDEV fallback: copy to hidden temp inside output_dir -> sync_all -> atomic rename -> unlink src.
            let tmp_dst = output_dir.join(format!(".ud-commit-{}.tmp", Uuid::new_v4()));
            if let Err(copy_err) = fs::copy(src, &tmp_dst) {
                let _ = fs::remove_file(&tmp_dst);
                return Err(CoreError::InternalIo(format!(
                    "Could not copy staged file {} across devices: {copy_err}",
                    src.display()
                )));
            }
            if let Ok(file) = File::open(&tmp_dst) {
                let _ = file.sync_all();
            }
            if let Err(final_rename_err) = fs::rename(&tmp_dst, dst) {
                let _ = fs::remove_file(&tmp_dst);
                return Err(CoreError::InternalIo(format!(
                    "Could not finalize cross-device commit to {}: {final_rename_err}",
                    dst.display()
                )));
            }
            let _ = fs::remove_file(src);
            Ok(())
        }
    }
}

fn is_cross_device_error(err: &io::Error) -> bool {
    #[cfg(unix)]
    {
        err.raw_os_error() == Some(libc::EXDEV)
    }
    #[cfg(windows)]
    {
        // ERROR_NOT_SAME_DEVICE = 17
        err.raw_os_error() == Some(17)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = err;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn strips_staged_prefix_correctly() {
        assert_eq!(strip_staged_prefix("0001__abc123__same.mp4"), "same.mp4");
        assert_eq!(
            strip_staged_prefix("0012__vid_id__same [v2].mp4"),
            "same [v2].mp4"
        );
        assert_eq!(strip_staged_prefix("plain_name.mp4"), "plain_name.mp4");
    }

    #[test]
    fn playlist_duplicate_titles_produce_same_same1_same2() {
        let temp = TempDir::new().unwrap();
        let output_dir = temp.path().join("out");
        let fallback_dir = temp.path().join("fallback");
        fs::create_dir_all(&output_dir).unwrap();

        let guard = StagingGuard::create(&output_dir, &fallback_dir, "job-1").unwrap();
        let lock = Mutex::new(());
        let mut taken = HashSet::new();

        let mut committed = Vec::new();
        for (idx, id) in [("0001", "a"), ("0002", "b"), ("0003", "c")] {
            let staged = guard.path().join(format!("{idx}__{id}__same.mp4"));
            fs::write(&staged, format!("video-{id}")).unwrap();
            let result = commit_staged_file(&staged, &output_dir, &mut taken, &lock).unwrap();
            committed.push(result);
        }

        let names: Vec<String> = committed
            .iter()
            .map(|c| {
                c.final_path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, vec!["same.mp4", "same1.mp4", "same2.mp4"]);
        assert!(!committed[0].renamed);
        assert!(committed[1].renamed);
        assert!(committed[2].renamed);

        drop(guard);
        assert!(!output_dir.join(STAGING_PARENT_DIR_NAME).exists());
    }

    #[test]
    fn preexisting_file_is_preserved_and_glob_chars_handled_safely() {
        let temp = TempDir::new().unwrap();
        let output_dir = temp.path().join("out");
        let fallback_dir = temp.path().join("fallback");
        fs::create_dir_all(&output_dir).unwrap();

        fs::write(output_dir.join("same.mp4"), b"old-bytes").unwrap();
        fs::write(output_dir.join("same [v2].mp4"), b"old-v2").unwrap();
        fs::write(output_dir.join("clip {1,2}.mp4"), b"old-braces").unwrap();
        // `*` and `?` are illegal filename characters on Windows NTFS (and yt-dlp sanitizes them
        // before creating staged files on Windows), so test them on Unix filesystems.
        #[cfg(unix)]
        {
            fs::write(output_dir.join("track *1*.mp3"), b"old-star").unwrap();
            fs::write(output_dir.join("what?.mp4"), b"old-q").unwrap();
        }

        let guard = StagingGuard::create(&output_dir, &fallback_dir, "job-2").unwrap();
        let lock = Mutex::new(());
        let mut taken = HashSet::new();

        let cases: &[(&str, &str)] = &[
            ("0001__a__same.mp4", "same1.mp4"),
            ("0002__b__same [v2].mp4", "same [v2]1.mp4"),
            ("0003__c__clip {1,2}.mp4", "clip {1,2}1.mp4"),
            ("0004__d__unique.mp4", "unique.mp4"),
            #[cfg(unix)]
            ("0005__e__track *1*.mp3", "track *1*1.mp3"),
            #[cfg(unix)]
            ("0006__f__what?.mp4", "what?1.mp4"),
        ];

        for &(staged_name, expected_name) in cases {
            let staged = guard.path().join(staged_name);
            fs::write(&staged, b"new-bytes").unwrap();
            let committed = commit_staged_file(&staged, &output_dir, &mut taken, &lock).unwrap();
            assert_eq!(
                committed.final_path.file_name().unwrap().to_string_lossy(),
                expected_name
            );
        }

        assert_eq!(fs::read(output_dir.join("same.mp4")).unwrap(), b"old-bytes");
    }

    /// Pairs some filesystems (such as default APFS) store as one name and others keep apart.
    /// Either way both files must survive.
    #[test]
    fn names_only_the_filesystem_treats_as_equal_are_not_overwritten() {
        let pairs = [
            ("Cafe\u{301}", "Caf\u{e9}"),
            ("Stra\u{df}e", "Strasse"),
            (
                "\u{3bb}\u{3cc}\u{3b3}\u{3bf}\u{3c2}",
                "\u{3bb}\u{3cc}\u{3b3}\u{3bf}\u{3c3}",
            ),
        ];
        for (existing, new) in pairs {
            let temp = TempDir::new().unwrap();
            let output_dir = temp.path().join("out");
            fs::create_dir_all(&output_dir).unwrap();
            fs::write(output_dir.join(format!("{existing}.mp4")), "old").unwrap();
            let staged = temp.path().join(format!("0001__a__{new}.mp4"));
            fs::write(&staged, "new").unwrap();

            let lock = Mutex::new(());
            let committed =
                commit_staged_file(&staged, &output_dir, &mut HashSet::new(), &lock).unwrap();

            let old = fs::read_to_string(output_dir.join(format!("{existing}.mp4"))).unwrap();
            assert_eq!(old, "old", "{existing} was overwritten by {new}");
            assert_eq!(fs::read_to_string(committed.final_path).unwrap(), "new");
        }
    }

    #[test]
    fn case_sensitivity_rules_work_for_both_modes() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("MyVideo.mp4"), b"existing").unwrap();

        let mut taken_ci = HashSet::new();
        let ci = resolve_unique_stem_with_case(temp.path(), "myvideo", "mkv", &mut taken_ci, true)
            .unwrap();
        assert_eq!(ci, "myvideo1");

        let mut taken_cs = HashSet::new();
        let cs = resolve_unique_stem_with_case(temp.path(), "myvideo", "mkv", &mut taken_cs, false)
            .unwrap();
        assert_eq!(cs, "myvideo");
    }

    #[test]
    fn directories_do_not_reserve_stems() {
        let temp = TempDir::new().unwrap();
        fs::create_dir(temp.path().join("clip")).unwrap();

        let stem = resolve_unique_stem(temp.path(), "clip", "mp4", &mut HashSet::new()).unwrap();
        assert_eq!(stem, "clip");
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_reserve_stems_unless_they_point_at_a_directory() {
        use std::os::unix::fs::symlink;

        let temp = TempDir::new().unwrap();
        let elsewhere = TempDir::new().unwrap();
        fs::write(elsewhere.path().join("real.mp4"), b"x").unwrap();
        symlink(elsewhere.path(), temp.path().join("dir")).unwrap();
        symlink(
            elsewhere.path().join("real.mp4"),
            temp.path().join("file.mp4"),
        )
        .unwrap();
        symlink(
            elsewhere.path().join("missing.mp4"),
            temp.path().join("dangling.mp4"),
        )
        .unwrap();

        let resolve = |stem: &str| {
            resolve_unique_stem(temp.path(), stem, "mp4", &mut HashSet::new()).unwrap()
        };
        assert_eq!(resolve("dir"), "dir");
        assert_eq!(resolve("file"), "file1");
        assert_eq!(resolve("dangling"), "dangling1");
    }

    #[test]
    fn sweep_removes_old_orphans_and_keeps_fresh_staging() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join(STAGING_PARENT_DIR_NAME);
        let fresh = root.join("fresh-job");
        fs::create_dir_all(&fresh).unwrap();

        // With zero max_age everything is treated as old; with 24h fresh is preserved.
        sweep_orphaned_staging_dirs(std::slice::from_ref(&root), ORPHAN_STAGING_MAX_AGE);
        assert!(fresh.exists());

        sweep_orphaned_staging_dirs(std::slice::from_ref(&root), Duration::ZERO);
        assert!(!fresh.exists());
        assert!(!root.exists());
    }
}
