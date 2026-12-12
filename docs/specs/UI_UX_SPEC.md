# Shared UI & UX Specification

- **Status**: Active
- **Last Updated**: 2026-12-12
- **Scope**: `apps/macos/`, `apps/windows/`, `apps/linux/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](FFI_CONTRACT.md), [MACOS.md](../platforms/MACOS.md), [WINDOWS.md](../platforms/WINDOWS.md), [LINUX.md](../platforms/LINUX.md)

---

## 1. Design Philosophy

Universal Downloader preserves the **calm, focused, minimalist utility aesthetic** of `/Users/mohammad/coding/tools` while letting each operating system shine natively:

- **Shared Information Architecture**: Same workflow, mental model, labels, states, and capabilities across macOS, Windows, and Linux.
- **Native Look & Feel**: Never mimic HTML/CSS widgets clumsily. Use native SwiftUI controls on macOS, WinUI 3 Fluent/Mica controls on Windows, and Libadwaita/GTK4 widgets on Linux, honoring each platform's Human Interface Guidelines (HIG), system fonts, native scrollbars, keyboard shortcuts, and light/dark system appearance.
- **Zero-Friction Core Loop**: Paste URL -> (optional Format/Resolution/Firefox cookies) -> press Enter / click Download -> live tabular-nums progress -> Reveal saved file in one click.

---

## 2. Main Window Layout

Single focused window (`min width 540pt`, default `760 x 720pt`, comfortable centered content column up to `820pt` max width):

```text
+-----------------------------------------------------------------------+
| [Icon] Universal Downloader           [Tools: Ready ●] [Theme] [Gear] |
+-----------------------------------------------------------------------+
|  [  YouTube  |  Instagram  ]                                          |
|                                                                       |
|  PASTE A YOUTUBE LINK                                                 |
|  [ https://youtube.com/watch?v=...                     ] [Paste]      |
|                                                                       |
|  FORMAT                 RESOLUTION            COOKIES                 |
|  [ Video | Audio MP3 ]  [ 1080p v ]           [x] Firefox cookies     |
|                                                                       |
|  > Advanced Cookies (Browser / cookies.txt)                           |
|                                                                       |
|  [Folder Icon] ~/Downloads           [Browse...]   [  Download  ]     |
|  (inline validation error, if any)                                    |
+-----------------------------------------------------------------------+
|  Status                                            [ Downloading ]    |
|  Downloading video (Item 1 of 3)                   [   Cancel    ]    |
|  64.2%                                                                |
|  [==========================>----------------]                        |
|  42.8 MiB · 3.4 MiB/s · ETA 00:12                                     |
+-----------------------------------------------------------------------+
|  Queue & Recent (2)                                     [Clear Done]  |
|  • My Playlist Track 2      [Queued]                   [Cancel]       |
|  • reel_uploader_abc.mp4    [Completed]       [Reveal] [Copy URL]     |
+-----------------------------------------------------------------------+
|  > Activity Log                                        show output    |
|    (collapsible monospace ANSI-cleaned log + [Copy Log] button)       |
+-----------------------------------------------------------------------+
```

---

## 3. Section-by-Section Behavior

### 3.1 Header / Toolbar
- **Brand**: App download icon badge + `"Universal Downloader"` + subtle subtitle `"YouTube & Instagram"`.
- **Tool Readiness Chip**:
  - Replaces the old `"Server Online / Offline"` chip from `/Users/mohammad/coding/tools`.
  - States:
    - `Checking` (neutral dot)
    - `Ready` (green dot) — `yt-dlp`, `ffmpeg`, `deno` verified
    - `Updating` (blue/accent spinner) — `yt-dlp` self-update running
    - `Tools Issue` (amber/red dot) — clickable, opens **Settings > Tools** sheet/window.
- **Theme Switcher**: Cycles or selects `System` / `Light` / `Dark` (persisted via `settings.theme`).
- **Settings Button**: Opens native Settings window/sheet (`Cmd+,` on macOS, `Ctrl+,` on Windows/Linux).

### 3.2 Hero Download Card
- **Source Switcher (2 tabs)**:
  1. **YouTube** (`DownloadTarget::YouTube`)
  2. **Instagram** (`DownloadTarget::Instagram`)
  - If `settings.auto_detect_url_target` is enabled and the user pastes an Instagram URL while on the YouTube tab (or vice versa), automatically switch tabs and show a subtle non-intrusive hint/toast (`Switched to Instagram`).
- **URL Input**:
  - Prominent single-line text input with clear label (`"Paste a YouTube link"` / `"Paste an Instagram link"`) and placeholder (`"https://youtube.com/watch?v=..."` / `"https://instagram.com/reel/..."`).
  - Trailing **Paste** button (or clear button when populated) for effortless mouse usage.
  - Pressing `Enter` submits the download immediately.
- **YouTube Options**:
  - **Format**: Segmented control: `Video` (MP4) | `Audio MP3`.
  - **Resolution**: Dropdown (`1080p`, `720p`, `480p`). Automatically **hidden** (or collapsed smoothly) when `Audio MP3` is selected.
  - **Cookies**: `Firefox cookies` checkbox (primary zero-friction toggle).
- **Instagram Options**:
  - **Cookies**: `Firefox cookies` checkbox.
- **Advanced Cookies Disclosure** (collapsed by default on both tabs):
  - Radio / selector allowing:
    - `None`
    - `Other Browser`: dropdown populated from `supported_browsers()` (shows detected badge next to installed browsers; Safari shown on macOS only).
    - `Netscape cookies.txt`: read-only path display + native file picker (`*.txt`).
  - Checking the top-level `Firefox cookies` box resets Advanced selection to `FirefoxDefault`, and choosing an Advanced source unchecks `Firefox cookies` — guaranteeing the mutual-exclusivity rule visually so users rarely hit validation errors.
- **Save Folder Strip**:
  - Folder icon + editable path text field + native **`Browse...`** button invoking the OS folder picker (`NSOpenPanel` / `FolderPicker` / `GtkFileDialog`).
  - Selecting a folder via `Browse...` or committing edits persists `output_dir` immediately via `set_output_dir()`.
- **Primary Action Button**:
  - Label adapts dynamically:
    - Idle & YouTube Video -> `"Download"`
    - Idle & YouTube Audio MP3 -> `"Download MP3"`
    - Idle & Instagram -> `"Download"`
    - Another job is actively running -> `"Add to Queue"` (still enabled — never locked out while downloading!).
- **Inline Form Error**:
  - Displays validation messages (`"URL is required."`, `"Enter a valid YouTube link."`, etc.) directly above the footer in semantic danger color without opening disruptive modal dialogs.

### 3.3 Active Status & Progress Panel
- Displays the currently running job (or the most recently completed/failed job if queue is idle).
- **Status Header**: Title (`"Status"`), phase label (`"Ready when you are."`, `"Preparing..."`, `"Downloading"`, `"Merging video & audio..."`, `"Converting to MP3..."`, `"Completed"`, `"Cancelled"`, or concise error summary), and semantic **State Pill** (`Idle`, `Queued`, `Running`, `Done`, `Error`, `Cancelled`).
- **Hero Percentage**: Large tabular-numeral readout (`44pt` active, `32pt` idle: `—` when idle, `…` when indeterminate, `64.2%` when downloading, `100%` when done).
- **Progress Bar**: Smooth linear bar (indeterminate pulse during `Preparing` and `Processing`; determinate `0..100` during `Downloading`).
- **Meta Line**:
  - While downloading: `"42.8 MiB · 3.4 MiB/s · ETA 00:12"` (plus `" · Item 2 of 8"` for playlists).
  - When idle/completed: `"Saving to /Users/you/Downloads"`.
- **Actionable Error Callout** (shown when `state == Failed` and `error_hint` is present):
  - Displays the enriched hint (e.g., `"Enable Firefox cookies and retry"` or `"Close Chrome completely..."`) plus quick buttons (`Retry`, and if macOS Safari FDA error, `Open Privacy Settings`).
- **Quick Actions**: `Cancel` button while active; `Reveal File` button upon completion.

### 3.4 Queue & Recent Downloads Panel
- Shows active queued items and recent history (collapsible or tabbed `Queue` / `History` if more than a few rows):
  - Each row shows: source icon, title or URL, format badge (`MP4 1080p` / `MP3 192k` / `Instagram`), status pill, and contextual actions:
    - `Queued`: `Cancel`
    - `Completed`: `Reveal in Finder / Explorer / Files`, `Copy URL`
    - `Failed` / `Cancelled`: `Retry`, `Remove`

### 3.5 Collapsible Activity Log
- Collapsed by default (`"Activity Log"` + `"Show output"` / `"Hide output"`).
- Expands into a dark-surface monospace viewer (`max height ~280pt`, auto-scrolling to bottom when pinned) displaying ANSI-stripped `yt-dlp` and staging rename logs.
- Includes a **`Copy Log`** button for easy troubleshooting.

### 3.6 Settings Sheet / Window
Two clean sections:
1. **General**:
   - Default output folder + `Browse...`
   - Appearance (`System`, `Light`, `Dark`)
   - Default YouTube format & resolution
   - Default `Firefox cookies` preference
   - Auto-switch tab on pasted URL (`on` / `off`)
   - Max concurrent downloads (`1` recommended, up to `3`)
2. **Tools (Sidecars)**:
   - Displays version & path for `yt-dlp`, `ffmpeg`, and `deno`.
   - **`Check for yt-dlp Updates`** button (triggers `trigger_yt_dlp_update()` with inline progress spinner).
   - Toggle: `"Check for yt-dlp updates automatically"`.

---

## 4. Visual Tokens Reference (Adapted from `/Users/mohammad/coding/tools`)

Platform apps should map these semantic tokens onto their native system equivalents first, using these hex values as reference accents and dark/light parity checks:

| Semantic Token | Light Reference | Dark Reference | Native Mapping Guidance |
|---|---|---|---|
| Accent / Primary CTA | `#2563EB` | `#60A5FA` | macOS: `.accentColor` / system blue; Windows: `AccentFillColorDefaultBrush`; Linux: Adwaita `.suggested-action` |
| Success | `#15803D` / bg `#F0FDF4` | `#4ADE80` / bg `rgba(74,222,128,0.10)` | Semantic green status badge & online dot |
| Danger / Error | `#B91C1C` / bg `#FEF2F2` | `#F87171` / bg `rgba(248,113,113,0.10)` | Semantic red error callout & pill |
| Log Surface | `#0F0F12` text `#E4E4E7` | `#07070A` text `#D4D4D8` | High-contrast terminal monospace container |
| Numeric Progress | Tabular numerals (`tnum`) | Tabular numerals (`tnum`) | SwiftUI `.monospacedDigit()`, WinUI `Typography.NumeralAlignment="Tabular"`, GTK `font-variant-numeric: tabular-nums` |

---

## 5. Keyboard Shortcuts & Accessibility

| Action | macOS | Windows & Linux |
|---|---|---|
| Focus URL Input | `Cmd + L` | `Ctrl + L` |
| Paste & Focus URL | `Cmd + Shift + V` | `Ctrl + Shift + V` |
| Start Download | `Return` | `Enter` |
| Switch to YouTube / Instagram | `Cmd + 1` / `Cmd + 2` | `Ctrl + 1` / `Ctrl + 2` |
| Choose Output Folder | `Cmd + O` | `Ctrl + O` |
| Toggle Activity Log | `Cmd + Shift + L` | `Ctrl + Shift + L` |
| Open Settings | `Cmd + ,` | `Ctrl + ,` |
| Cancel Active Download | `Cmd + .` | `Esc` (when confirmed/focused) or `Ctrl + .` |

### Accessibility Baseline
- Full keyboard-only navigation across every control with visible native focus rings.
- Screen reader announcements (`VoiceOver`, `Narrator`, `Orca`) for form validation errors, download completion, and failure states.
- Respect OS reduced-motion preferences (disable shimmer/pulse animations when reduced motion is active).
- Respect dynamic font scaling / high-contrast system themes.
