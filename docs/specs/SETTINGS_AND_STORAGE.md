# Settings & Storage Specification

- **Status**: Active
- **Last Updated**: 2026-12-17
- **Scope**: `crates/downloader-core/src/config.rs`, `crates/downloader-core/src/history.rs`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [SIDECAR_BINARIES.md](SIDECAR_BINARIES.md), [FFI_CONTRACT.md](FFI_CONTRACT.md)

---

## 1. Platform Directory Layout

`downloader-core` resolves all standard OS directories using the `directories` crate (`BaseDirs` / `UserDirs`) so no platform UI ever computes config/data/cache paths on its own.

| Purpose | macOS | Windows | Linux |
|---|---|---|---|
| **Config (`settings.json`)** | `~/Library/Application Support/Dabbler/` | `%APPDATA%\Dabbler\` | `$XDG_CONFIG_HOME/dabbler/` (default `~/.config/dabbler/`) |
| **Data (`history.db`, `bin/`)** | `~/Library/Application Support/Dabbler/` | `%LOCALAPPDATA%\Dabbler\` | `$XDG_DATA_HOME/dabbler/` (default `~/.local/share/dabbler/`) |
| **Cache (fallback staging, update temps, `updates/` app self-update downloads, `sidecar-probe-cache.json`)** | `~/Library/Caches/Dabbler/` | `%LOCALAPPDATA%\Dabbler\Cache\` | `$XDG_CACHE_HOME/dabbler/` (default `~/.cache/dabbler/`) |
| **Default Output Folder** | `~/Downloads` (fallback `~`) | `%USERPROFILE%\Downloads` (fallback `%USERPROFILE%`) | `XDG_DOWNLOAD_DIR` / `~/Downloads` (fallback `~`) |

---

## 2. Settings File (`settings.json`)

### 2.1 Schema (`schema_version = 1`)
```json
{
  "schema_version": 1,
  "output_dir": "/Users/you/Downloads",
  "theme": "system",
  "default_youtube_mode": "video",
  "default_youtube_resolution": "1080",
  "default_use_firefox_cookies": false,
  "max_concurrent_downloads": 1,
  "auto_check_yt_dlp_updates": true,
  "auto_detect_url_target": true,
  "allow_system_binaries": false,
  "auto_check_app_updates": true,
  "skipped_app_version": "0.3.0"
}
```

### 2.2 Field Rules & Defaults
- `schema_version`: Integer (`1`). Unknown fields are ignored. A known field with a value of the wrong type or an unknown name falls back to its own default, and the others keep their values. Whenever part of the file can't be read, it is first copied to `settings.json.corrupt`, because the next save replaces it.
- `output_dir`: Non-empty path string. Supports `~` expansion. Spaces around a typed path are dropped, unless a folder with exactly that name exists. Resolved via `resolve_output_dir(override, &settings)`:
  - If missing, blank, or corrupt JSON -> falls back gracefully to OS default Downloads directory (never crashes on startup).
  - Does **not** eagerly create nonexistent directories on read; creates the directory (`create_dir_all`) when the user picks a different directory or starts a download, returning `CoreError::OutputDirectoryUnavailable` if unwritable. Saving other settings doesn't check the directory, so they stay editable while its drive is unplugged.
- `theme`: `"system"` | `"light"` | `"dark"` (default `"system"`).
- `default_youtube_mode`: `"video"` | `"audio"` (default `"video"`).
- `default_youtube_resolution`: `"1080"` | `"720"` | `"480"` (default `"1080"`).
- `default_use_firefox_cookies`: Boolean (default `false`).
- `max_concurrent_downloads`: Clamped to `1..=3` (default `1`).
- `auto_check_yt_dlp_updates`: Boolean (default `true`; updates `yt-dlp` at most once every 24 hours; see [SIDECAR_BINARIES.md §5](SIDECAR_BINARIES.md)).
- `auto_detect_url_target`: Boolean (default `true`; when pasting an Instagram URL on the YouTube tab or vice versa, UI switches tab automatically).
- `allow_system_binaries`: Boolean (`false` by default in release bundles; turned on by Linux debug builds without bundled sidecars).
- `auto_check_app_updates`: Boolean (default `true`). Enables the launch check and the 12-hourly checks for a newer Dabbler release ([APP_UPDATES.md](APP_UPDATES.md)).
- `skipped_app_version`: Optional plain `X.Y.Z` string, omitted when unset. It is written only by `skip_app_update_version` (the banner's "Skip" button). Automatic checks stay silent about this version, but manual checks still show it. It is not part of the FFI `AppSettingsDto`, and `update_settings` preserves it.

### 2.3 Atomic Writes
`save_settings()` writes pretty-printed JSON (`indent = 2`, trailing newline) to `settings.json.tmp.<pid>.<uuid>`, calls `sync_all()`, and atomically renames over `settings.json` so a crash or power failure can never leave a truncated/half-written settings file. The new values take effect only after the save succeeds. A download still starts if its new folder can't be saved as the default, and its Activity Log says so.

---

## 3. Download History Store (`history.db`)

Stored in SQLite (`rusqlite` with `bundled` feature so zero system SQLite version mismatch occurs across macOS/Windows/Linux), configured with `WAL` mode and `PRAGMA user_version` schema migrations.

If SQLite reports the file as corrupt or not a database, it is renamed to `history.db.corrupt` (WAL files too) and a new empty one takes its place, so damaged history can't stop the app from starting. Any other open error is returned and leaves the file alone.

### 3.1 Schema (`user_version = 1`)
```sql
CREATE TABLE IF NOT EXISTS download_history (
    id              TEXT PRIMARY KEY,          -- UUID v4 (matches JobId)
    target          TEXT NOT NULL,             -- 'youtube' | 'instagram'
    url             TEXT NOT NULL,
    title           TEXT,                      -- Primary media/playlist title if known
    format_summary  TEXT NOT NULL,             -- e.g., 'MP4 1080p', 'MP3 192k', 'Instagram Media'
    output_dir      TEXT NOT NULL,
    output_files    TEXT NOT NULL DEFAULT '[]',-- JSON array of committed absolute file paths
    status          TEXT NOT NULL,             -- 'completed' | 'failed' | 'cancelled'
    error_message   TEXT,                      -- Sanitized error if failed
    used_cookies    INTEGER NOT NULL DEFAULT 0,-- 0 or 1 (never stores cookie data!)
    created_at_ms   INTEGER NOT NULL,          -- Unix epoch ms
    finished_at_ms  INTEGER NOT NULL           -- Unix epoch ms
);

CREATE INDEX IF NOT EXISTS idx_history_finished_at
    ON download_history (finished_at_ms DESC);
```

### 3.2 Retention & Privacy
- History stores at most the **500 most recent** entries (older rows pruned automatically on insert).
- Downloads still queued when the app quits are stored as `cancelled`, so their links survive.
- Users can delete individual history rows or click **Clear History** in the UI.
- **Privacy invariant**: Cookie values, browser profile paths, and raw activity logs are **never** written to `history.db` (only a boolean `used_cookies` indicator).
- Each native UI uses `output_files[0]` to power **"Reveal in Finder / Show in Explorer / Open Containing Folder"** (checking file existence on disk first and gracefully falling back to opening `output_dir` if the user moved/deleted the file).

---

## 4. Test Requirements

- `default_output_dir` prefers existing `Downloads` directory and falls back cleanly to `home`.
- `settings.json` round-trip persistence, atomic write recovery, corrupt-JSON fallback, one bad value among good ones, a failed save, and defaults for fields missing from an older `settings.json`.
- `history.db` migration from empty DB, CRUD (insert, list newest-first with limit, delete item, clear all), automatic 500-row cap pruning, and replacing a damaged database.
