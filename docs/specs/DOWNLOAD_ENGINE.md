# Download Engine Specification

- **Status**: Active
- **Last Updated**: 2027-01-01
- **Scope**: `crates/downloader-core/src/engine/`, `crates/downloader-core/src/queue/`, `crates/downloader-core/yt-dlp-plugins/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [COOKIES_AND_AUTH.md](COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](SIDECAR_BINARIES.md), [FFI_CONTRACT.md](FFI_CONTRACT.md)

---

## 1. Overview & Parity with Legacy Prototype

This specification defines how `downloader-core` validates requests, schedules queued jobs, invokes `yt-dlp` + `ffmpeg` + `deno`, parses structured progress, prevents filename collisions across playlists and repeat downloads, handles clean process cancellation, and enriches errors with actionable hints.

It preserves and upgrades all core behaviors proven in the legacy Python prototype's `universal_downloader/core/downloads.py`, scoped specifically to **YouTube** and **Instagram** for v1.

---

## 2. Supported Targets & Modes (v1)

### 2.1 `DownloadTarget::YouTube`
- **Accepted URLs**: `youtube.com`, `www.youtube.com`, `m.youtube.com`, `music.youtube.com`, `youtu.be` (single videos, Shorts, playlists, watch URLs with `list=` parameter).
- **Modes (`YouTubeMode`)**:
  - `Video { resolution: VideoResolution }`:
    - Allowed resolutions: `P1080` (`"1080"`), `P720` (`"720"`), `P480` (`"480"`). Default: `P1080`.
    - Output container: `mp4`.
    - Target human filename stem: `%(title)s` -> `<title>.mp4` (collision-adjusted if needed).
  - `AudioMp3`:
    - Extracts best audio stream and transcodes via `ffmpeg` to MP3 at `192 kbps`.
    - Target human filename stem: `%(title)s` -> `<title>.mp3` (collision-adjusted if needed).
- **Playlist Handling**:
  - Playlists and multi-video URLs are supported natively. Every entry in a playlist is preserved even if multiple entries share the exact same title (see Section 5).

### 2.2 `DownloadTarget::Instagram`
- **Accepted URLs**: `instagram.com`, `www.instagram.com`, `instagr.am` (Reels `/reel/`, Posts `/p/`, TV `/tv/`, Stories `/stories/` when authenticated with cookies).
- **Saved collections**: `/<user>/saved/<name>/<id>/` and `/<user>/saved/all-posts/` download every post in the collection as one playlist job, including photos and each carousel slide. They need cookies from the account that owns the collection (§3.4.1). The `/<user>/saved/` overview page is not supported.
- **Modes**: Best available media stream(s) (video or photo/carousel entries).
- **Target human filename stem**: `%(uploader)s_%(id)s` -> `<uploader>_<id>.<ext>` (preserving the legacy prototype's naming convention).
- **Authentication**: Anonymous downloads are permitted by default; optional Firefox/browser cookies or `cookies.txt` enable private, age-gated, or login-walled content.

### 2.3 Target Auto-Detection Helper
`downloader-core` exposes `detect_target(url: &str) -> Option<DownloadTarget>` so native UIs can offer automatic tab switching when a user pastes a YouTube link into the Instagram tab (or vice versa). Submission still validates that the URL host matches the active `DownloadTarget` (rejecting empty, non-HTTP(S), or mismatched-host URLs with `CoreError::InvalidUrl`).

---

## 3. `yt-dlp` Command Assembly (`engine/args.rs`)

Subprocesses are **never** invoked through a system shell. `downloader-core` builds an explicit `Vec<OsString>` passed directly to `tokio::process::Command::new(yt_dlp_path)`.

### 3.1 Common Flags (All Jobs)
```text
--newline
--no-color
--no-config
--ffmpeg-location <resolved_ffmpeg_dir>
--retries 10
--fragment-retries 10
--paths home:<staging_dir>
--paths temp:<staging_dir>
--progress-template download:__UD_PROG__%(progress.status)s\t%(progress._percent_str)s\t%(progress._total_bytes_str)s\t%(progress._total_bytes_estimate_str)s\t%(progress._speed_str)s\t%(progress._eta_str)s\t%(info.playlist_index)s\t%(info.n_entries)s
--print after_move:__UD_FILE__%(filepath)s
--progress
--encoding utf-8          # Windows only
```

Key design rationales:
- `--no-config`: Prevents unpredictable user `~/.config/yt-dlp/config` files from overriding app format, output template, or cookie flags.
- `--no-color`: Avoids ANSI escape clutter at the source (we still run ANSI stripping on all stderr/stdout lines defensively).
- `--no-warnings` is intentionally **omitted** so extractor warnings (e.g., JS challenge or cookie notices) surface in the Activity Log just as in the legacy prototype.
- `--progress-template` and `--print after_move:` emit machine-readable records. The bundled binaries send download and file records to stdout and can send postprocessor diagnostics to stderr. The final stream’s `finished` record also signals processing.
- `--progress`: Restores live download output suppressed by the implicit quiet mode of `--print`.
- `--encoding utf-8` (Windows only): `yt-dlp.exe` otherwise writes to pipes in the ANSI code page and drops characters it cannot represent. yt-dlp replaces `:` in file names with the full-width `：`, so the reported `after_move` path would not match the staged file and the job would fail.

For YouTube video and MP3, also request one record before each entry downloads.

```text
--print before_dl:__UD_ITEM__%(playlist_index)s\t%(n_entries,playlist_count)s\t%(requested_formats.:.format_id)j\t%(title)j
```

The format ID list and title use JSON escaping so embedded tabs or newlines cannot split the record.

### 3.2 YouTube Video (`YouTubeMode::Video`)
```text
--js-runtimes deno:<resolved_deno_path>
--remote-components ejs:github
-f bestvideo+bestaudio/best
-S res:<RES>
--merge-output-format mp4
-o %(autonumber)04d__%(title).200B.%(ext)s
```

`-S res:<RES>` picks the largest format at or below `<RES>`, or the smallest above it when there is none. `res` is the smaller dimension, so vertical videos such as Shorts get the chosen resolution (1080p is `1080x1920`). Don't filter on `height`: that picks `608x1080`.

### 3.3 YouTube Audio (`YouTubeMode::AudioMp3`)
```text
--js-runtimes deno:<resolved_deno_path>
--remote-components ejs:github
-f bestaudio/best
-x
--audio-format mp3
--audio-quality 192K
-o %(autonumber)04d__%(title).200B.%(ext)s
```

### 3.4 Instagram (`DownloadTarget::Instagram`)
```text
-o %(autonumber)04d__%(uploader).150B_%(id)s.%(ext)s
```
*(The internal `%(autonumber)04d__` prefix guarantees uniqueness across multi-slide carousels and playlists inside the staging directory before final commit.)*

#### 3.4.1 Instagram Saved Collections (`engine/plugins.rs`)

yt-dlp has no extractor for saved collections, so Dabbler ships one as a yt-dlp plugin, `yt-dlp-plugins/dabbler/yt_dlp_plugins/extractor/instagram_saved.py` ([ADR-0004](../decisions/0004-yt-dlp-plugin-for-instagram-collections.md)). Only these links (`is_instagram_saved` in `args.rs`, kept in sync with the plugin's `_VALID_URL`) add:

```text
--print before_dl:__UD_ITEM__...    # as for YouTube (§3.1)
--plugin-dirs <staging_dir>/yt-dlp-plugins
--sleep-requests 3
```

- The plugin is compiled into the core and written to the staging folder for each job, so it is removed with it and always matches the app version.
- It reads `https://www.instagram.com/api/v1/feed/collection/<id>/posts/` (`feed/saved/posts/` for all posts), 50 posts per page, following `next_max_id` while `more_available`. `--sleep-requests 3` waits 3 seconds between pages so a large collection is less likely to get the account limited.
- The list already contains the media URLs, so no request per post is needed. Carousel slides become separate entries. A slide or post without video is saved as its largest photo.
- **Files already in the output folder are skipped**, so repeating or retrying a collection only fetches what is missing. File names end in `_<id>`, so the core collects the possible IDs from the folder's file names when the job starts and writes them to `dabbler/saved-ids.txt` next to the plugin. Files from earlier versions count, deleted files are downloaded again, and a different output folder starts fresh. Each carousel slide is checked on its own. Other links still save a numbered copy (§5).
- The plugin leaves skipped items out of the list, so progress counts only new ones, and prints `__UD_SKIPPED__<count>` after the last page.
- A saved post that is no longer available is skipped with a warning. A page that announces more posts without saying where they start fails the job, because part of the collection would otherwise pass as all of it.
- yt-dlp's `instagram` extractor internals may change with an update. CI runs `yt-dlp-plugins/test_plugins.py` against the latest yt-dlp.

### 3.5 Cookie Flags (When `cookie_source` Is Present)
- `CookieSource::Browser { browser, profile: None }` -> `--cookies-from-browser <browser>`
- `CookieSource::Browser { browser, profile: Some(path) }` -> `--cookies-from-browser <browser>:<path>`
- `CookieSource::CookieFile { path }` -> `--cookies <path>`

### 3.6 Final Positional Argument
- `--` followed by `<url>` (the `--` terminator prevents URLs starting with `-` from ever being parsed as CLI flags).

---

## 4. Structured Progress & Log Parsing (`engine/progress.rs`)

`downloader-core` spawns two async tasks reading `stdout` and `stderr` line by line:

0. **Encoding**: Bytes that are not valid UTF-8 are replaced, so an odd line never stops the reader. On Linux yt-dlp runs with `LC_ALL=C.UTF-8`, because under an older locale it would name files and print paths in that locale's encoding.
1. **ANSI Stripping**: Every line is stripped using regex `\x1b\[[0-?]*[ -/]*[@-~]` before parsing or emitting to logs.
2. **Sentinel Routing (stdout)**:
   - `__UD_ITEM__` resets throttling and publishes a Preparing snapshot immediately. Replace the active title and playlist position, clear the previous percent, size, speed and ETA, and preserve committed files. A missing or empty format list means one stream. Terminal snapshots and history retain the first saved stem when available.
   - Lines starting with `__UD_PROG__`: Parsed into `ProgressUpdate` (`percent: Option<f32>`, `total: Option<String>`, `speed: Option<String>`, `eta: Option<String>`, `playlist_index: Option<u32>`, `playlist_count: Option<u32>`).
     - `downloading` enters `JobState::Downloading`. Each requested stream contributes an equal share of the current entry’s percentage. For split video and audio, the first `finished` ends only the video stream. The final `finished` enters `JobState::Processing` immediately, with one of these messages:
       - YouTube Audio MP3 -> `"Done downloading, now converting audio..."`
       - YouTube Video -> `"Done downloading, now merging video/audio..."`
       - Instagram -> `"Done downloading, now processing..."`
     - Formatted human log summary (`Downloading: 50.0% of 10.2MiB at 2.4MiB/s`) is optionally throttled; raw progress callbacks are throttled to `<= 10 Hz` (100ms minimum interval) to keep UI threads idle.
   - Lines starting with `__UD_FILE__`:
     - Triggers the **Collision-Free Atomic Commit** (Section 5) immediately for that completed file!
   - `__UD_SKIPPED__<count>` (saved Instagram collections, §3.4.1) is the number of items already in the output folder. The job then completes with `New files: <n>. Already in this folder: <count>.`, or `Nothing new. Already in this folder: <count>.` without files, instead of `Download completed successfully.`
   - All other non-empty stdout lines: Appended to the job's Activity Log ring buffer (`max 2,000 lines`).
3. **stderr Routing**:
   - Warnings (`WARNING: ...`) are logged as `yt-dlp warning: <msg>`.
   - Errors (`ERROR: ...`) are logged as `yt-dlp error: <msg>` and captured as the primary failure reason if the process exits non-zero.
4. **Empty runs**: exit status 0 without a single committed or skipped file (an empty playlist, a channel tab without videos) is `Failed` with `No downloadable media was found at this link.`, not `Completed`.

---

## 5. Collision-Free Playlist & Duplicate Filename Strategy (`engine/staging.rs`)

### 5.1 Problem Statement
In the legacy Python prototype, a custom Python subclass (`CollisionFreeYoutubeDL`) overrode `YoutubeDL.prepare_filename()` because `yt-dlp` skips any video whose destination filename already exists — causing playlists with repeated titles to drop all but the first video, and preventing re-downloads without overwriting existing files.

When orchestrating the standalone `yt-dlp` binary from Rust, we achieve **identical (and safer) collision-free semantics** via **Same-Filesystem Staging + Atomic Commit**.

### 5.2 Algorithm
1. **Create Staging Directory**:
   - Before spawning `yt-dlp`, create `<output_dir>/.downloader-tmp/<job_uuid>/`.
   - If creating a hidden subfolder inside `output_dir` fails (e.g., restricted root mount), fall back to `<app_cache_dir>/staging/<job_uuid>/` (atomic move falls back to copy+sync+unlink on `EXDEV`).
2. **Staged Filenames**:
   - Inside `<staging_dir>`, `yt-dlp` writes files using prefix `%(autonumber)04d__<desired_name>.%(ext)s`.
   - Because `autonumber` increments per item (`0001`, `0002`, ...), `yt-dlp` **never** sees a filename collision inside the staging directory, even for a 50-video playlist where every title is `"same"`.
   - Because `yt-dlp` itself generated `<desired_name>`, all OS-illegal characters (`:`, `*`, `?`, `"`, `<`, `>`, `|`, `/`, `\`, reserved Windows names `CON`/`NUL`) are already sanitized accurately for the host OS. It does not limit the length, so the templates do: 200 bytes of title (150 of uploader), because Linux filesystems reject names over 255 bytes.
3. **Atomic Commit on `__UD_FILE__<staged_path>`**:
   - Strip the leading `<4-digit-autonumber>__` prefix from the staged filename to obtain `(desired_stem, ext)`. The prefix holds only digits: video IDs and titles can contain `__` themselves, so neither may come before the separator.
   - Acquire the `OutputDirCommitLock` (per-directory mutex shared across active workers).
   - Compute `unique_stem = resolve_unique_stem(output_dir, desired_stem, ext, &mut taken_stems)`:
     - Start with `candidate = desired_stem`, `suffix = 0`.
     - Check whether `candidate` is in `taken_stems` **OR** any existing file in `output_dir` has stem equal to `candidate` (using **exact string stem comparison**, NOT glob patterns — completely avoiding `[v2]` bracket bugs!). Directories don't count. Entry types come from the directory listing, so only symlinks cost a `stat`.
     - Comparison is **case-insensitive** on macOS and Windows (`candidate.to_lowercase()`) and **case-sensitive** on Linux.
     - A candidate is also taken when `<output_dir>/<candidate>.<ext>` exists on disk. Filesystems treat more names as equal than the comparison above does (on default APFS: composed and decomposed accents, `ß` and `ss`), and the move would silently replace that file.
     - While occupied: `suffix += 1`, `candidate = format!("{desired_stem}{suffix}")` (yielding `same.mp4`, `same1.mp4`, `same2.mp4` — exact parity with the legacy prototype).
   - Record `unique_stem` in `taken_stems`.
   - If `unique_stem != desired_stem`, emit log line:
     `A file named "<desired_stem>" already exists; saving as "<unique_stem>" instead.`
   - Atomically move `staged_path` -> `<output_dir>/<unique_stem>.<ext>` via `std::fs::rename` (with copy-to-temp-then-rename fallback on cross-device error `EXDEV`).
   - Append the final path to `job.output_files` and emit `DownloaderEvent::FileCommitted`.
4. **Staging Cleanup**:
   - In a RAII drop guard (runs on success, failure, and cancellation), remove `<staging_dir>` recursively (retrying briefly on Windows in case a just-terminated child process momentarily holds its working-directory handle).
   - If `<output_dir>/.downloader-tmp/` is empty after removal, remove `.downloader-tmp/` as well so the user's Downloads folder stays spotless.
   - On app startup, sweep any orphaned `<staging_dir>` older than 24 hours left behind by a hard power loss or SIGKILL.

---

## 6. Queue Management & Cancellation (`queue/mod.rs`, `engine/process.rs`)

### 6.1 Queue Semantics
- Users can enqueue downloads while another job is running (upgrading from the single-job `409 Conflict` limit of the legacy prototype).
- Default concurrency is **`1` active job at a time** (configurable `1..=3` in settings).
- Supported operations:
  - `enqueue_download(request) -> Result<JobSnapshot, CoreError>`
  - `cancel_job(job_id) -> Result<(), CoreError>` (cancels immediately if `Queued`; terminates process tree if `Preparing`/`Downloading`/`Processing`)
  - `retry_job(job_id) -> Result<JobSnapshot, CoreError>` (clones request for a `Failed` or `Cancelled` job and re-queues it)
  - `retry_job_with_cookies(job_id, cookies) -> Result<JobSnapshot, CoreError>` (queues the job's link again as a new job with other cookies, in the job's format and folder; the default folder in the settings doesn't change)
  - `remove_job(job_id) -> Result<(), CoreError>` (removes a terminal job and its history entry, so its row disappears in one step)
  - `clear_finished_jobs()` (clears terminal jobs from the session; their history entries stay)

### 6.2 Clean Process-Tree Termination
Cancelling a job or shutting down the app MUST kill both `yt-dlp` and any child `ffmpeg` or `deno` subprocesses:
- **macOS & Linux**: Spawn `yt-dlp` in its own process group (`process_group(0)` / `setpgid`). On cancel, send `SIGTERM` to `-pgid`, wait up to `1,500 ms`, then send `SIGKILL` to `-pgid`.
- **Windows**: Create a Win32 Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, assign the spawned `yt-dlp.exe` process to the job object, and close/terminate the job handle on cancel (`TerminateJobObject`).

---

## 7. Actionable Error Enrichment (`engine/hints.rs`)

Before surfacing a `Failed` job to the UI, `hints.rs` inspects the cleaned `yt-dlp` error string and request context to attach actionable guidance:

| Pattern (case-insensitive) | Context | Enriched User Hint |
|---|---|---|
| Firefox profile missing or inaccessible, including `could not find firefox cookies database` | macOS with Firefox cookies selected | The worker checks metadata before spawning. Use `Firefox cookies are unavailable.` with guidance for a missing database or blocked access. Normalize matching sidecar errors before logging or saving history. |
| `could not copy chrome cookie database` | Any Chromium browser cookie source | `"Close <browser> completely, wait a few seconds, then retry. Alternatively, switch to Firefox cookies or export a Netscape cookies.txt file in Advanced Cookies."` |
| `failed to decrypt with dpapi` | Windows + browser cookies | `"Windows could not decrypt <browser> cookies (modern Chromium uses App-Bound Encryption). Enable Firefox cookies instead, or import a Netscape cookies.txt file in Advanced Cookies."` |
| `operation not permitted` / `cookies.binarycookies` | macOS + Safari cookies | `"macOS blocked access to Safari cookies. Grant Full Disk Access to Dabbler in System Settings > Privacy & Security, or use Firefox cookies instead."` |
| `login required` / `rate-limit reached` / `instagram sent an empty media response` | Instagram without cookies | `"Instagram requires an authenticated session for this link. Enable 'Firefox cookies' (while logged into Instagram in Firefox) and retry."` |
| Saved collection without a usable session, or not found | Instagram `/saved/` link | The plugin's own error says what to do: sign in again (or wait, when already signed in), or check that the cookies belong to the collection's owner. `Login required` in it also triggers the row above when no cookies are selected. |
| `sign in to confirm you're not a bot` / `confirm your age` / `age-restricted` | YouTube without cookies | `"YouTube requested authentication for this video. Enable 'Firefox cookies' and retry."` |
| `Requested format is not available`, after a warning with `n challenge solving failed` or `No supported JavaScript runtime could be found` | YouTube | `"YouTube challenge solver failed. Open Settings > Tools to verify Deno and update yt-dlp."` |
| `ffmpeg` together with `not found`, `not installed`, `postprocessing`, `merge` or `ffprobe` | Any video/MP3 | `"FFmpeg is missing or unreadable. Open Settings > Tools to repair bundled media tools."` |

---

## 8. Unit & Integration Test Requirements

Every implementation of `engine/` and `queue/` must include automated Rust tests covering:
- Exact `yt-dlp` argv generation for YouTube MP4 (1080/720/480), YouTube MP3 (192K), Instagram anonymous, Instagram with Firefox cookies, browser profile path cookies, and `cookies.txt`.
- Saved collection links add the plugin flags, other Instagram links don't, and the plugin is gone after the job. `yt-dlp-plugins/test_plugins.py` covers paging, skipping, photos, carousel slides and failures offline.
- Structured progress parsing (`__UD_ITEM__`, `__UD_PROG__`, `__UD_FILE__`) and ANSI escape stripping.
- Collision-free staging & commit:
  - 3 playlist videos all titled `"same"` -> `same.mp4`, `same1.mp4`, `same2.mp4`.
  - Pre-existing `"same.mp4"` on disk preserved intact while new download saves as `"same1.mp4"`.
  - Titles containing glob metacharacters (`"same [v2]"`, `"clip {1,2}"`, plus `"track *1*"` and `"what?"` on Unix filesystems where `*` and `?` are legal filename characters) renamed without glob breakage.
  - Unique titles left completely untouched.
  - Staging directory removed on success, failure, and cancellation.
- Queue FIFO ordering, cancellation of queued & running fake processes, and retry transitions.
- Every error-hint pattern in Section 7.
