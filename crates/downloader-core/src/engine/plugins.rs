//! yt-dlp extractor plugins shipped inside Dabbler. They run in yt-dlp's own interpreter, so cookies
//! stay within yt-dlp and users need no Python.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const INSTAGRAM_SAVED: &str =
    include_str!("../../yt-dlp-plugins/dabbler/yt_dlp_plugins/extractor/instagram_saved.py");

/// The `--plugin-dirs` folder inside a job's staging folder.
pub(super) fn plugin_dir(staging_dir: &Path) -> PathBuf {
    staging_dir.join("yt-dlp-plugins")
}

/// Write the plugins for one job, with the IDs already in `output_dir` for them to skip. They are removed with its staging folder, so an old copy never
/// outlives an app update.
pub(super) fn write_plugins(staging_dir: &Path, output_dir: &Path) -> io::Result<()> {
    // yt-dlp expects `<plugin dir>/<package>/yt_dlp_plugins/extractor/<module>.py`.
    let package = plugin_dir(staging_dir).join("dabbler");
    let extractors = package.join("yt_dlp_plugins").join("extractor");
    fs::create_dir_all(&extractors)?;
    fs::write(extractors.join("instagram_saved.py"), INSTAGRAM_SAVED)?;
    fs::write(package.join("saved-ids.txt"), saved_ids(output_dir)?)
}

/// Every possible Instagram ID in the names of `output_dir`'s files, one per line. Files are named
/// `<uploader>_<id>` and both parts may contain `_`, so each ending after a `_` is a candidate. The
/// plugin compares whole IDs, so the extra candidates are harmless.
fn saved_ids(output_dir: &Path) -> io::Result<String> {
    let mut ids = String::new();
    for entry in fs::read_dir(output_dir)?.flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let path = entry.path();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        for (index, _) in stem.match_indices('_') {
            let id = &stem[index + 1..];
            if !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                ids.push_str(id);
                ids.push('\n');
            }
        }
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_ids_come_from_file_names_even_with_underscores_in_both_parts() {
        let temp = tempfile::TempDir::new().unwrap();
        for name in [
            "Joe Eats_CmiJBr2LAAB.mp4",
            "a_b__-x_Y.jpg",
            "caf\u{e9}_\u{2605}.mp4",
            "holiday.mp4",
        ] {
            fs::write(temp.path().join(name), b"").unwrap();
        }
        fs::create_dir(temp.path().join("folder_ABC")).unwrap();

        let text = saved_ids(temp.path()).unwrap();
        let mut ids: Vec<&str> = text.lines().collect();
        ids.sort_unstable();
        assert_eq!(ids, ["-x_Y", "CmiJBr2LAAB", "Y", "_-x_Y", "b__-x_Y"]);
    }
}
