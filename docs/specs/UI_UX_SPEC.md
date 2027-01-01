# Shared UI & UX Specification

- **Status**: Active
- **Last Updated**: 2027-01-01
- **Scope**: `apps/macos/`, `apps/windows/`, `apps/linux/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](FFI_CONTRACT.md), [DOWNLOAD_ENGINE.md](DOWNLOAD_ENGINE.md), [COOKIES_AND_AUTH.md](COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](SIDECAR_BINARIES.md), [SETTINGS_AND_STORAGE.md](SETTINGS_AND_STORAGE.md), [MACOS.md](../platforms/MACOS.md), [WINDOWS.md](../platforms/WINDOWS.md), [LINUX.md](../platforms/LINUX.md)

---

## 1. Design Philosophy — The Quiet Workbench

Dabbler is a calm, minimal, native desktop media utility inspired by the restraint of **Things 3**, **Linear**, **Apple Notes**, and **Transmit**. Every platform (macOS SwiftUI + AppKit, Windows WinUI 3 + Fluent 2, Linux pure GTK4 DE-adaptive) shares one disciplined visual language built on typography, generous whitespace, and native craft.

### Non-Negotiable Visual Rules
1. **Zero Gradients, Zero Glows, Zero Ambient Washes**: Never use decorative background radial/linear washes, gradient progress bars, gradient CTA buttons, colored drop shadows, or window-wide pink/red source tinting.
2. **Flat Luminance Stepping & Collapsible Sidebar, Not Cards-in-Cards**: Replace floating rounded cards with a calm, focused main capture surface paired with a **collapsible right `Downloads` sidebar** (`All | Active | History`) that starts **closed by default** and opens natively on demand (inline on wide windows `>= 820`, overlay on narrow windows `< 820`). Organize content inside each surface with generous whitespace and subtle `1px` hairlines.
3. **Zero Pill & Border Soup**:
   - Never wrap static metadata (`MP4 1080p`, `42.8 MiB`, `3.4 MiB/s`, `ETA 00:12`, `3 lines`) in bordered pills or badges. Render metadata as clean, well-spaced typographic text.
   - Never nest bordered buttons inside bordered input boxes (`Paste`, `Clear`, `Browse…` inside inputs are quiet and borderless).
   - Never render a boxed multi-step pipeline stepper, dashed drop-zone box, or `32×32` colored icon boxes in list rows.
   - Never sprinkle colored status dots across every row or pill; reserve a tiny `6pt` dot strictly for failures or actionable tool issues (`Tools Issue` / `Failed`).
4. **One Matte Primary CTA + One Calm Accent**:
   - Primary CTA uses crisp **matte monochrome ink** (`#18181B` with `#FFFFFF` label in Light; `#F4F4F5` with `#111214` label in Dark) — zero glow, zero gradient, unmistakable focal hierarchy.
   - Interactive focus rings, flat `4pt` progress fills, and active download highlights use **one calm solid blue accent** (`#2563EB` Light / `#60A5FA` Dark).
   - YouTube and Instagram are distinguished cleanly via minimal monochrome icons and labels — never by recoloring the whole window.
5. **Strict Architectural Invariant**: 100% of domain logic stays in `crates/downloader-core`. Zero breaking changes to `crates/downloader-ffi` or core DTOs.

---

## 2. Focused Layout & Toggleable Downloads Sidebar

### 2.1 Window Dimensions & Breakpoint

| Metric | Value | Notes |
|---|---|---|
| **Default Window Size** | `700–720 × 600` (macOS `700 × 600`, Windows/Linux `720 × 600`) | Launches focused and uncluttered with the `Downloads` sidebar collapsed |
| **Minimum Window Size** | `540 × 560` | Clean split-screen tiling with zero clipped controls |
| **Main Pane Comfortable Max Width** | `660` (centered in the pane, sidebar open or closed) | Prevents inputs from stretching awkwardly on wide windows. Every platform tests the centering: `UiLayoutAuditor` (Windows), `MainColumnCenteringTests` (macOS), `gtk_smoke.rs` (Linux) |
| **Downloads Sidebar Width** | `280–360pt` *(ideal `320–330pt`)* | Starts **collapsed (`false`)** by default; toggled via header icon or `Cmd+Shift+D` / `Ctrl+Shift+D` |
| **Sidebar Presentation Breakpoint** | **`>= 820`** Inline trailing pane · **`< 820`** Native overlay drawer | Smoothly overlays on narrow windows without cramping capture controls |

### 2.2 Default View (Downloads Sidebar Collapsed)

```text
+-----------------------------------------------------------------------+
| Dabbler                                      [Theme]  [Gear]  [◧ 1]   |
+-----------------------------------------------------------------------+
|                                                                       |
|    [ YouTube | Instagram ]                                            |
|                                                                       |
|    +-------------------------------------------------------------+    |
|    | https://youtube.com/watch?v=...                     × Paste |    |
|    +-------------------------------------------------------------+    |
|                                                                       |
|    [ Video | Audio MP3 ]   [ 1080p | 720p | 480p ]                    |
|                                                                       |
|    [✓] Firefox cookies       Advanced cookies ▸                       |
|                                                                       |
|    📁 ~/Downloads  Change…                           [ Download ]     |
|                                                                       |
|    ---------------------------------------------------------------    |
|                                                                       |
|    Synthwave Architecture (4K)                             Cancel     |
|    64.2%   Downloading video · Item 1 of 3                            |
|    ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━──────────────────────────────────    |
|    42.8 MiB · 3.4 MiB/s · ETA 00:12                                   |
|                                                                       |
|    ---------------------------------------------------------------    |
|    ▸ Activity Log (12)                                       Copy     |
+-----------------------------------------------------------------------+
```

### 2.3 Expanded View (Downloads Sidebar Toggled Open, `width >= 820` Inline / `< 820` Overlay)

```text
+---------------------------------------------------------------------------------------------+
| Dabbler                                                            [Theme]  [Gear]  [◧]     |
+---------------------------------------------------------------------------------------------+
|                                                    |                                        |
|  [ YouTube | Instagram ]                           |  Downloads                      Clear  |
|                                                    |  All 5   Active 2   History 3          |
|  +----------------------------------------------+  |  ------------------------------------  |
|  | https://youtube.com/watch?v=...      × Paste |  |  ▶  Synthwave Architecture (4K)    ×   |
|  +----------------------------------------------+  |     MP4 1080p · Downloading 64%        |
|                                                    |     ━━━━━━━━━━━━──────                 |
|  [ Video | Audio MP3 ]   [ 1080p | 720p | 480p ]   |  ------------------------------------  |
|                                                    |  ◉  Industrial Design Desk Tour    ×   |
|  [✓] Firefox cookies       Advanced cookies ▸      |     Instagram · Queued                 |
|                                                    |  ------------------------------------  |
|  📁 ~/Downloads  Change…            [ Download ]   |  ◉  Kyoto Morning Coffee Reel   📁 🔗 🗑|
|                                                    |     Instagram · Completed              |
|  ------------------------------------------------  |  ------------------------------------  |
|                                                    |  ▶  Lo-Fi Study Beats           📁 🔗 🗑|
|  Synthwave Architecture (4K)              Cancel   |     MP3 192k · Completed               |
|  64.2%   Downloading video · Item 1 of 3           |  ------------------------------------  |
|  ━━━━━━━━━━━━━━━━━━━━━━━━━━━─────────────────────  |  ▶  Members-Only Clip           ↻ 🔗 🗑|
|  42.8 MiB · 3.4 MiB/s · ETA 00:12                  |     MP4 720p · ● Failed                |
|                                                    |                                        |
|  ------------------------------------------------  |                                        |
|  ▸ Activity Log (12)                        Copy   |                                        |
+---------------------------------------------------------------------------------------------+
```

---

## 3. Section-by-Section Specification

### 3.1 Minimal Logo-Free Header / Toolbar (`44–48pt` height)
Pinned at the top of the window — never scrolls away:

- **Leading / Window Title**: Plain, crisp **`"Dabbler"`** text only (`14pt` Semibold or native OS window title). **Do NOT render the app icon logo inside the window header/titlebar** (keep the app icon exclusively for OS Dock, Finder, Taskbar, and Application Launcher integration) and **no `"YouTube & Instagram"` subtitle**.
- **Trailing**:
  1. **Conditional Tool Status Indicator** (clickable → opens **Settings > Tools**):
     - **Hidden completely** when `health` is `Ready` or initial `Checking` — so the resting top-right header remains calm and uncluttered.
     - Shown **only** when attention or active update feedback is needed:
       - `Updating` → quiet mini spinner + `"Updating…"` (borderless muted text)
       - `Degraded` / `Missing` → `"Tools Issue"` with small `6pt` dot in semantic warning/danger color (subtle flat tint allowed only on this issue state)
     - Tooltip shows `sidecarStatus.summaryMessage`.
     - *(Compatibility note: Presenter models and `Settings > Tools` retain full status strings like `"Tools: Ready"` for detailed diagnostics and existing unit tests.)*
  2. **Theme Switcher**: Borderless icon button (persisted via `settings.theme`).
     - **Linux**: one-click **Light ↔ Dark toggle** that always flips the *visible* appearance (`AppearanceMonitor::state().is_dark`): a `System` preference resolves to the opposite of the current OS appearance, so there is never a "no visible change" click. Icon shows the visible appearance (sun = light, moon = dark); tooltip `"Switch to Light Theme"` / `"Switch to Dark Theme"`. "Follow system" stays available in Preferences > Appearance.
     - **macOS / Windows**: still cycle `System` → `Light` → `Dark` → `System` (tooltip announces current mode); align with the Linux toggle when those apps are next touched.
  3. **Settings Trigger**: Borderless gear icon button opening native Settings (`Cmd+,` on macOS, `Ctrl+,` on Windows/Linux).
  4. **Downloads Sidebar Toggle**: Borderless right-sidebar icon button (`sidebar.right` on macOS, Fluent right-pane icon on Windows, `sidebar-show-right-symbolic` on Linux; tooltip `"Toggle Downloads Sidebar (⌘⇧D)"` / `"Toggle Downloads Sidebar (Ctrl+Shift+D)"`). When the sidebar is **collapsed** and `activeAndQueuedCount > 0`, displays a quiet tabular count right beside the icon so active background queue work remains glanceable.

### 3.2 Capture Area (Top of Left Main Pane — Open Surface, `28pt` Horizontal / `24pt` Vertical Padding)
Sits directly on the flat primary canvas (`surface.primary`) with **no outer card border**:

1. **Minimal Segmented Source Tabs & Authentic Source Vector Glyphs**:
   - **`YouTube`** (`DownloadTarget::YouTube`) | **`Instagram`** (`DownloadTarget::Instagram`) paired with minimal `14–16pt` monochrome vector glyphs:
     - **YouTube glyph**: clean rounded-rectangle outline/silhouette with a centered play triangle.
     - **Instagram glyph**: authentic minimal **Instagram rounded-square camera vector** — rounded outer square outline + centered circular lens + small top-right flash dot, matching stroke weight and optical size with the YouTube glyph. **Never** substitute a camera shutter aperture (`camera.aperture`) or generic DSLR camera icon.
   - Quiet neutral recessed track (`surface.control`, `8pt` radius, `3pt` padding); active segment uses flat `surface.controlActive` + crisp `text.primary` label — **zero colored borders or glows**.
   - Auto-detect target switching (`settings.auto_detect_url_target`): switches tabs seamlessly when pasting a link from the other source and shows a quiet transient toast (`"Switched to Instagram"` / `"Switched to YouTube"`). **No persistent detected-link pill.**

2. **Calm Command-Bar URL Input (`44pt` height)**:
   - Single-line text field (`14pt` body, `10pt` radius, `surface.input`, `1px` `border.control` at rest, crisp `1.5px` solid `accent.primary` focus ring when focused — no outer glow shadow).
   - Contextual placeholder: `"Paste a YouTube link..."` / `"Paste an Instagram link..."` (accessible label names the active target clearly; no screaming uppercase `PASTE A YOUTUBE LINK` visual heading).
   - **Inline Borderless Trailing Actions**:
     - When populated: subtle `×` icon (`Clear`, refocuses input).
     - Quiet borderless `Paste` text button (`text.secondary` → `text.primary` on hover; tooltip shows `⌘⇧V` / `Ctrl+Shift+V`).
   - Pressing `Enter` / `Return` immediately submits the download.
   - Dropping a URL or text anywhere on the window populates the URL input, runs auto-detect if enabled, and highlights the URL input border cleanly in `accent.primary` while dragging.

3. **Quiet Inline Options (Zero Uppercase Headings)**:
   - **Row 1 — YouTube Format & Resolution** (visible only when `selectedTarget == YouTube`):
     - Compact flat segmented **`Video`** | **`Audio MP3`** (`32pt` height, neutral `surface.control` track).
     - Adjacent compact flat segmented **`1080p`** | **`720p`** | **`480p`** (`32pt` height, smoothly hidden/collapsed when `Audio MP3` is selected or on Instagram).
   - **Row 2 — Cookies** (visible on both YouTube & Instagram):
     - Clean native **`Firefox cookies`** checkbox/toggle.
     - Adjacent quiet borderless text disclosure: **`Advanced cookies ▸`** (rotates to `▾` when open; appends quiet muted text like `· Chrome` or `· cookies.txt` if an alternate source is active — no bordered badge).
   - **Inline Advanced Cookies Disclosure** (collapsed by default):
     - Indented cleanly beneath Row 2 with a subtle `2px` left vertical hairline (not a boxed card):
       - Flat segmented mode selector: `None` | `Other Browser` | `cookies.txt`.
       - `Other Browser`: native browser picker from `supported_browsers()` (marking installed browsers with `Detected`; Safari on macOS only) + calm 1-line OS note (macOS Safari `Open Privacy Settings` link & Keychain note; Windows DPAPI/lock note).
       - `cookies.txt`: muted truncated path + quiet `Choose…` and `Clear` actions.
     - Enforces strict visual mutual exclusivity (`Firefox cookies` on resets Advanced to `None`; selecting an Advanced source unchecks `Firefox cookies`).

4. **Inline Validation Error** (hidden unless error active):
   - Clean flat `semantic.dangerBg` strip (`8pt` radius, `10pt 12pt` padding, no harsh outline) with subtle error icon, selectable error text in `semantic.danger`, and assertive screen-reader announcement.

5. **Clean Action Footer**:
   - **Left — Quiet Destination Selector**: Small muted folder icon + clean editable/middle-truncated path (`~/Downloads`, commits on `Enter`/blur via `set_output_dir()`; on Linux, switching to another window keeps a half-typed path as a draft) + subtle borderless **`Change…`** (or `Browse…`) button (`Cmd+O` / `Ctrl+O`). Not enclosed in a heavy bordered capsule.
   - **Right — Single Matte Primary CTA Button**:
     - `38–40pt` height, `9pt` radius, `18pt` horizontal padding, solid `cta.bg` fill with `cta.fg` semibold label (**no gradient, no glow shadow**).
     - Exact dynamic labels preserved:
       - Idle & YouTube Video → **`"Download"`**
       - Idle & YouTube Audio MP3 → **`"Download MP3"`**
       - Idle & Instagram → **`"Download"`**
       - Another job actively running → **`"Add to Queue"`** (always enabled).

### 3.3 Minimal Transfer Status Section (Middle of Left Main Pane)
Separated from the capture controls above by a single `1px` `border.hairline` — **no surrounding card box, no 4-step pipeline stepper, no bordered telemetry chips**:

#### Idle State (`focalJob == nil`)
- Renders one calm, uncrowded block (zero dashed drop-zone box, zero empty `0%` progress bar, zero giant `—`):
  - Primary quiet line: `"Ready · Drop a link or press ⌘⇧V to paste"` (Windows/Linux: `"Ready · Drop a link or press Ctrl+Shift+V to paste"`).
  - Subtle secondary line: `"Saving to <output_dir>"`.
- *(Compatibility note: Presenter models retain `HeroPercentText = "—"` and `StatusPhaseLabel = "Ready when you are."` so existing unit tests stay green.)*

#### Active / Completed / Failed / Cancelled State (`focalJob != nil`)
1. **Header Line**:
   - Left: Job title (`13.5–14pt` Medium, `text.primary`, 1-line truncated).
   - Right: Single quiet contextual action button (`Cancel` while queued/active, `Reveal in Finder / Explorer / Files` when completed, `Retry` when failed/cancelled) — clean borderless or subtle native button, never a loud bordered icon-box.
2. **Progress Readout Line**:
   - Refined tabular-numeral readout (`28–32pt` Semibold, `tnum`: `64.2%`, `100%`, `…` when indeterminate, `—` when unknown) beside concise muted phase text (`"Downloading video · Item 1 of 3"`, `"Preparing…"`, `"Merging video & audio…"`, `"Converting to MP3…"`, `"Completed"`, `"Cancelled"`, or concise error summary).
3. **Flat `4pt` Progress Bar**:
   - Crisp `4pt`-tall rounded track (`cornerRadius: 2`, `border.hairline` background, **flat solid fill — zero gradient**):
     - Active (`Preparing`, `Downloading`, `Processing`) → `accent.primary` (smooth indeterminate pulse during `Preparing`/`Processing` or unknown percent, respecting Reduced Motion)
     - `Completed` → `semantic.success` (`100%`)
     - `Failed` → `semantic.danger`
     - `Cancelled` / `Queued` → `text.tertiary`
4. **Single Typographic Metadata Line**:
   - One clean `12pt` tabular-nums line in `text.secondary` (zero bordered chips):
     - Downloading: `42.8 MiB · 3.4 MiB/s · ETA 00:12` (for playlists the item number leads the phase line instead)
     - Completed: `Saved <filename> to <output_dir>` (or `Saved N files to <output_dir>`)
       - The phase text is the core's message. For a saved Instagram collection with files already in the folder: `New files: 5. Already in this folder: 195.` or `Nothing new. Already in this folder: 200.`
     - Otherwise: `Saving to <output_dir>`
5. **Actionable Error Notice** (shown only when `state == Failed`):
   - Flat `semantic.dangerBg` inset block (`8pt` radius, `12pt` padding, no heavy border) displaying selectable `job.error` headline, `job.error_hint` body, and clean recovery actions:
     - **`Retry`** in the header. On macOS, omit the duplicate retry in the notice. For an unavailable Firefox database the header and sidebar specify the current cookie selection. Offer **Retry Without Cookies** for a public link and **Open Privacy Settings** when macOS reports blocked access. Do not suggest switching back to Firefox for the same error.
     - **`Use Firefox Cookies & Retry`** (shown whenever the failed job's hint recommends Firefox, whatever the form's Firefox checkbox says, excluding unavailable Firefox profiles on macOS)
     - **`Open Privacy Settings`** (macOS only, for Safari Full Disk Access or a blocked Firefox profile).

#### Playlist progress

The main status area and active Downloads row show the current title as soon as the entry is prepared. The phase line leads with `Item 2 of 4`. If the title is missing, use the item label before falling back to a previous filename. Show transfer size, speed and ETA only on the metadata line.

For a known multi-item playlist, the readout, main bar, sidebar, macOS Dock and Windows taskbar button use the same overall percentage. Each item has equal weight. At 40% of item 2 of 4 the overall value is 35%. Hold at 50% while processing that item and preparing item 3. Cap the active playlist at 99.9% until completion. With an unknown count, show the item number when available and use the current entry’s percentage. Single downloads and unknown totals retain indeterminate progress during preparation and processing. Both bars use the same indeterminate animation when there is no measurable progress and respect Reduce Motion. Linux then shows a static quarter fill.

### 3.4 Quiet Activity Log Disclosure (Bottom of Left Main Pane)
Separated by a single `1px` `border.hairline` — **no outer card frame**:

- **Collapsed Row (`36pt` height)**:
  - Disclosure chevron (`▸` / `▾`) + `"Activity Log"` (`13pt` Medium, `text.secondary`) + quiet tabular line count (`"(12)"` when non-empty) + borderless **`Copy`** button on the right (enabled when logs exist). Toggled by click or `Cmd+Shift+L` / `Ctrl+Shift+L`.
- **Expanded Monospace Pane**:
  - Clean flat monospace scroll area (`11.5pt` mono, `140–240pt` height, `8pt` radius, `log.bg` surface, selectable text, auto-scrolling to bottom).
  - Restrained readability only: plain `log.text` for normal output, muted `semantic.danger` for lines starting with `yt-dlp error:`, `Download failed:` or `File commit failed:`, muted `semantic.warning` for lines starting with `yt-dlp warning:`. **No multi-color rainbow syntax highlighting.** Clipboard copy always exports clean plain text.

### 3.5 Collapsible Right Downloads Sidebar (`280–360pt`, `surface.sidebar`)
Starts **collapsed (`false`)** by default so the app launches clean and focused. Toggled on demand via the top-right Sidebar button or `Cmd+Shift+D` / `Ctrl+Shift+D`. When open, displays flush inline beside the Main Pane on wide windows (`>= 820`, separated by a `1px` vertical hairline) or as a smooth native overlay drawer on narrow windows (`< 820`). Active transfer progress remains directly visible in the Main Pane even while the sidebar is closed:

1. **Header (`20pt` horizontal padding)**:
   - `"Downloads"` (`14pt` Semibold, `text.primary`) on the left.
   - Quiet borderless **`Clear`** action or menu (`Clear Done` / `Clear History`) on the right (visible only when clearable items exist). On Linux, **Clear** on the History tab removes everything it lists: finished session jobs and saved history.
2. **Minimal Filter Tabs**:
   - Three clean horizontal text tabs: **`All`** · **`Active`** · **`History`** (with quiet inline counts, e.g., `All 5`, `Active 1`, `History 4`).
   - Active tab uses `text.primary` Semibold with a crisp `2px` bottom underline (or ultra-subtle `surface.hover` fill) — **no outer boxed container, no colored dots**.
   - Filtering is purely presentation-layer over existing `jobs` + deduplicated `history` (`Active` = `Preparing`/`Downloading`/`Processing`/`Queued`; `History` = terminal session jobs + persisted history).
3. **Airy, Scannable Rows**:
   - On macOS, clicking a session row shows that download in the main status area with its error, recovery actions and log, even while other jobs run. It stays until the user starts, retries or removes a download or clicks the current one. The Dock and **Cancel Active Download** keep following the active job.
   - Separated by inset `1px` `border.hairline` dividers (subtle `surface.hover` on pointer hover — **no inner cards, no `32×32` colored icon squares, no bordered format/status pills**):
     - **Leading**: Crisp `14–16pt` monochrome/muted authentic source vector glyph (YouTube rounded-rectangle play / Instagram rounded-square camera with centered lens + top-right dot).
     - **Center**:
       - Title (`13pt` Medium, `text.primary`, 1-line ellipsis, full URL tooltip on hover).
       - Single quiet metadata line (`12pt`, `text.secondary`, `tnum`): `<format> · <status>` (e.g., `MP4 1080p · Downloading 64%`, `Instagram · Queued`, `MP3 192k · Completed`, `MP4 720p · Failed`). Apply subtle semantic text color **only** to the status word (`accent.primary` active, `semantic.success` completed, `semantic.danger` failed with optional tiny `6pt` dot, `text.secondary` queued/cancelled).
       - Thin **`2pt` flat progress hairline** underneath the metadata line **only** on actively downloading rows (`accent.primary` flat fill on `border.hairline` track).
     - **Trailing**: Quiet borderless `14pt` icon quick-actions (`text.tertiary` → `text.primary` on hover, with tooltips and explicit accessible labels):
       - `Queued` / Active: **Cancel** (`×`)
       - `Completed`: **Reveal in Finder / Explorer / Files** (folder), **Copy URL** (link/copy), **Remove** (trash on history/terminal items)
       - `Failed` / `Cancelled`: **Retry** (refresh), **Copy URL**, **Remove** (trash).
4. **Quiet Empty State**:
   - Centered muted copy (`"No downloads yet"`, `"No active downloads"`, `"No history yet"`) in `text.tertiary` — calm and uncluttered.

### 3.6 Settings / Preferences Window
On Linux, a change that can't be saved puts its control back to the saved value and shows the reason at the top of Preferences.

Clean native grouped preferences across two tabs/pages (no heavy visual chrome):

1. **General**:
   - Default output folder + **`Browse…`** (on macOS, a folder error shows here and in the main window, and a typed folder stays in the field until it is saved)
   - Appearance (`System`, `Light`, `Dark`)
   - Default YouTube format (`Video (MP4)`, `Audio MP3 (192 kbps)`) & Default YouTube resolution (`1080p`, `720p`, `480p`)
   - Toggle: `"Enable Firefox cookies by default"`
   - Toggle: `"Auto-switch tab when pasting a YouTube or Instagram link"`
   - `Max concurrent downloads` (`1` recommended, bounded `1..=3`)
   - Toggle: `"Allow system PATH fallback for tools"`
2. **Tools (Managed Sidecars)**:
   - Clean summary row showing health status, summary message, **`Refresh`** / **`Re-check`**, and matte **`Check for yt-dlp Updates`** button (with inline spinner while updating).
   - Clean rows for **`yt-dlp`**, **`FFmpeg / FFprobe`**, and **`Deno (YouTube EJS)`**: availability check/warning icon, tabular version string (`Updated` muted label when `is_user_updated`), and selectable monospace resolved path.
   - Toggle: `"Check for yt-dlp updates automatically"` (installs at most daily and silently, SHA-256 verified).
   - **App Updates** group (Dabbler itself): `Version X.Y.Z` row with a **`Check for Updates`** button and a one-line status (`Checking…`, `Dabbler is up to date.`, `Version X is available.`, progress or the error). Toggle: `"Check for Dabbler updates automatically"`. See [APP_UPDATES.md §5](APP_UPDATES.md).

### 3.7 App Update Banner
A flat, accent-tinted banner (red-tinted for errors, no outline) at the very top of the left main pane, above the capture area. It is a **single slim row (about 36 pt)**: a one-line truncating message (details in its tooltip), one small matte primary button, plain text secondary buttons, and a small ✕. It is never a multi-row card. It is hidden unless an update needs attention. The full state → message → actions table is in [APP_UPDATES.md §5](APP_UPDATES.md):
- **Available**: "Dabbler X is available" with **Update** (or **Download** for builds that can't update themselves), Release notes, Skip, and ✕ to hide it until the next launch.
- **Downloading**: "Downloading X… n%" plus a thin progress bar (MB in the tooltip).
- **Ready**: "Dabbler X is ready" with **Restart to update**.
- **Installing**: spinner.
- **Failed**: **Retry** and Download.

---

## 4. Minimal Visual Design Tokens (Light & Dark)

Every foreground/background pair meets **WCAG AA (`>= 4.5:1` text, `>= 3:1` controls)**. No gradients exist in this token table.

### 4.1 Color Tokens

| Role | Token | Light Mode | Dark Mode | Usage |
|---|---|---|---|---|
| **Primary Pane** | `surface.primary` | `#FFFFFF` | `#141518` | Left capture, transfer status & log pane |
| **Sidebar Pane** | `surface.sidebar` | `#F6F7F9` | `#101114` | Right Downloads sidebar |
| **Input Surface** | `surface.input` | `#FFFFFF` | `#1A1B1F` | URL input & text fields |
| **Segmented Track** | `surface.control` | `#F1F2F5` | `#1C1D22` | Flat neutral segmented tracks (source, format, resolution) |
| **Active Segment** | `surface.controlActive` | `#FFFFFF` | `#272930` | Active segment fill inside neutral track |
| **Subtle Hover** | `surface.hover` | `rgba(0, 0, 0, 0.04)` | `rgba(255, 255, 255, 0.05)` | Row hover & borderless icon button hover |
| **Hairline Divider** | `border.hairline` | `rgba(0, 0, 0, 0.08)` | `rgba(255, 255, 255, 0.08)` | Pane split, header border, section & row hairlines |
| **Control Border** | `border.control` | `rgba(0, 0, 0, 0.14)` | `rgba(255, 255, 255, 0.13)` | Resting border on URL & text inputs |
| **Primary Text** | `text.primary` | `#111214` | `#F3F4F6` | Titles, inputs, active labels, hero percentage |
| **Secondary Text** | `text.secondary` | `#5B616E` | `#9CA3AF` | Metadata lines, hints, inactive tabs |
| **Tertiary Text** | `text.tertiary` | `#666C7A` | `#858C99` | Placeholders, resting action icons, empty states |
| **Matte Primary CTA** | `cta.bg` / `cta.fg` | `#18181B` / `#FFFFFF` *(hover `#27272A`)* | `#F4F4F5` / `#111214` *(hover `#FFFFFF`)* | Single matte Download button (17:1 contrast, zero glow) |
| **Calm Accent** | `accent.primary` | `#2563EB` | `#60A5FA` | Focus ring, flat `4pt` / `2pt` progress bars, active status word, links |
| **Success** | `semantic.success` / `Bg` | `#15803D` / `#F0FDF4` | `#4ADE80` / `rgba(74, 222, 128, 0.10)` | Completed status & fill, `Settings > Tools` healthy indicators |
| **Warning** | `semantic.warning` / `Bg` | `#B45309` / `#FFFBEB` | `#FBBF24` / `rgba(251, 191, 36, 0.10)` | Degraded tools, Activity Log warnings |
| **Danger** | `semantic.danger` / `Bg` | `#B91C1C` / `#FEF2F2` | `#F87171` / `rgba(248, 113, 113, 0.10)` | Validation errors, Failed status, recovery notice, log errors |
| **Activity Log** | `log.bg` / `log.text` | `#F6F7F9` / `#27272A` | `#0E0F12` / `#D4D4D8` | Calm flat monospace pane (harmonizes with Light & Dark) |

### 4.2 Typography Scale

| Role | Size | Weight | Notes |
|---|---|---|---|
| **Transfer Percentage** | `28–32pt` | Semibold (`600`) | **Tabular numerals (`tnum`)**, `-0.02em` tracking — refined, never oversized |
| **Header / Pane Heading** | `14pt` | Semibold (`600`) | `"Dabbler"`, `"Downloads"` |
| **URL Input** | `14pt` | Regular (`400`) | Clean single-line input |
| **Body & Row Title** | `13pt` | Medium (`500`) titles · Regular (`400`) body | 1-line truncated row titles |
| **Metadata & Tabs** | `12pt` | Regular (`400`) · Medium (`500`) active | **Tabular numerals (`tnum`)** for speed, size, ETA, counts |
| **Activity Log** | `11.5pt` | Regular (`400`) | System monospace (`SF Mono` / `Cascadia Mono` / `monospace`), line-height `1.45` |

### 4.3 Radii, Spacing & Motion

- **Radii**: URL input `10pt`, Primary CTA `9pt`, Segmented tracks `8pt` (segments `6pt`), Error notice & log surface `8pt`, Progress bar `2pt` (`4pt` height; `1pt` for `2pt` row hairline).
- **Spacing**: Left pane padding `28pt` horizontal / `24pt` vertical; Right sidebar padding `20pt` horizontal / `18pt` vertical; Section vertical spacing `16–20pt`; Inline control gap `8–12pt`.
- **Motion (strictly honoring Reduced Motion)**:
  - Subtle `150ms ease-out` for disclosure reveal, Resolution segmented hide/show, and hover fills.
  - Smooth `120ms linear` progress fill updates.
  - **Reduced Motion Active**: Zero slide/pulse animations; instant state switches and opacity-only toasts.

---

## 5. Native-First Platform Translation Rules

### 5.1 macOS (`apps/macos/` — SwiftUI on macOS 14.0+ & AppKit)
- **Window & Native Logo-Free Toolbar**:
  - `UniversalDownloaderApp.swift`: `.defaultSize(width: 700, height: 600)`, `.frame(minWidth: 540, minHeight: 560)`, `.windowToolbarStyle(.unified)`.
  - Use native `.navigationTitle("Dabbler")` on `ContentView` with **no in-window app icon logo** and **no custom `ToolbarItem(placement: .navigation)`** (avoiding macOS 26 Tahoe Liquid Glass capsule clipping around custom leading toolbar items; `AppIcon.appiconset` stays strictly for Dock/Finder).
  - Trailing toolbar (`HeaderStatusView.swift`) hosts conditional tool status (hidden on `.ready`/`.checking`; shown only on `.updating` as spinner + `"Updating…"` or `.degraded`/`.missing` as `"Tools Issue"`), borderless Theme icon, borderless Settings gear, and the borderless **Downloads Sidebar toggle** (`sidebar.right` + quiet active count when closed and `activeAndQueuedCount > 0`).
- **Collapsible Native Trailing Sidebar (`ContentView.swift`)**:
  - Main Capture + Transfer Status + Activity Log pane centers cleanly (`maxWidth: 660`) on `surface.primary` when the sidebar is closed.
  - `QueueHistorySection` lives in a smooth trailing sidebar toggled by `store.isDownloadsSidebarOpen` (default `false`, `Cmd+Shift+D` in `AppCommands.swift`): inline flush split (`300–350pt`, `1px` vertical hairline) at widths `>= 820pt`, and dismissible trailing overlay drawer (outside click, `Esc`, or `Cmd+Shift+D`) at `< 820pt`, honoring `@Environment(\.accessibilityReduceMotion)`.
- **Minimal Theme (`StudioTheme.swift`)**:
  - Pure flat Light/Dark tokens from Section 4 — zero ambient washes, zero gradient fills, zero glowing shadows, and zero per-source neon accents.
  - **Critical Appearance Invariant**: Keep `NSApp.appearance` (`nil`, `.aqua`, `.darkAqua`) via `LivePlatformBridge.applyAppearance(_:)` exclusively. **Never** apply `.preferredColorScheme(_:)` to the root macOS window.
- **Controls & Tests**:
  - Clean flat segmented controls for Source (`YouTube | Instagram`), Format (`Video | Audio MP3`), and Resolution (`1080p | 720p | 480p`), native checkbox for `Firefox cookies`, borderless `Advanced cookies ▸` disclosure, borderless inline `Paste`/`Clear`/`Change…`, matte ink CTA, minimal Transfer Status (single quiet line when idle; `28–32pt` tabular % + flat `4pt` bar + 1 typographic meta line when active), minimal `Downloads` sidebar (`All · Active · History` underline tabs, `16pt` icons, 1 metadata line, `2pt` active hairline), and quiet inline Activity Log.
  - Render authentic monochrome source vector glyphs (`SourceIconView`: rounded-square Instagram camera with centered circular lens + top-right flash dot, paired proportionally with a rounded-rectangle YouTube play glyph — never SF Symbol `camera.aperture`).
  - Honor `@Environment(\.accessibilityReduceMotion)` and `@Environment(\.colorSchemeContrast)`, keep Swift 6 strict concurrency clean, and keep all `DownloaderStoreTests` & `AdvancedCookiesStateTests` passing.

### 5.2 Windows (`apps/windows/` — WinUI 3 / Windows App SDK 1.7, Unpackaged .NET 8)
- **Window Chrome & Logo-Free Pinned Header**:
  - `MainWindow.xaml.cs`: `DefaultWidthDip = 720`, `DefaultHeightDip = 600`, `MinWidthDip = 540`, `MinHeightDip = 560`.
  - Keep `MicaBackdrop` (`Kind="Base"`) and drag-only `AppTitleBar` hosting clean plain `"Dabbler"` titlebar text only — **no in-window icon `Image`** (`app-icon.ico` remains strictly for taskbar/executable/shortcuts).
  - Pinned `48dip` non-scrolling header strip (Row 0 of `MainPage.xaml`, `1dip` bottom hairline, level with the tall native caption buttons) hosting conditional tool status (hidden on `Ready`/`Checking`; shown only on `Updating` or `Degraded`/`Missing` via `IsToolStatusHeaderVisible`), borderless Theme icon button, borderless Settings gear button, and the borderless **Downloads Sidebar toggle** (Fluent right-pane icon + quiet active count when `ShowClosedSidebarActiveBadge` is true, `Ctrl+Shift+D`).
- **Collapsible Native `SplitView` Sidebar (`MainPage.xaml`)**:
  - Native WinUI 3 `SplitView` (`PanePlacement="Right"`, `OpenPaneLength="330"`, `IsPaneOpen="{x:Bind ViewModel.IsDownloadsSidebarOpen, Mode=TwoWay}"`, `PaneBackground="{ThemeResource SidebarSurfaceBrush}"`), defaulting to `IsDownloadsSidebarOpen = false`:
    - `SplitView.Content`: Centered (`MaxWidth="660"`) scrollable Main Capture + Transfer Status + Activity Log pane on `PrimarySurfaceBrush`.
    - `SplitView.Pane`: `QueueHistoryList` (`Downloads` sidebar with `1dip` leading hairline).
  - `VisualStateManager` + `<AdaptiveTrigger MinWindowWidth="820" />` sets `SplitView.DisplayMode="Inline"` on wide windows (`>= 820`) and `DisplayMode="Overlay"` on narrow windows (`< 820`).
- **Minimal Theme Dictionaries (`App.xaml`)**:
  - Pure flat `Light`, `Dark`, and `HighContrast` tokens matching Section 4 (`PrimarySurfaceBrush`, `SidebarSurfaceBrush`, `InputSurfaceBrush`, `ControlTrackBrush`, `ControlActiveBrush`, `ControlActiveForegroundBrush`, `HairlineBorderBrush`, `ControlBorderBrush`, `PrimaryCtaBackgroundBrush`, `PrimaryCtaForegroundBrush`, `QuietAccentBrush`, `LogSurfaceBrush`, `LogForegroundBrush`, semantic brushes) — zero gradients, zero glows, zero neon source accents.
  - `HeroDownloadCard`, `ActiveStatusCard`, `QueueHistoryList`, `ActivityLogExpander`, and `SettingsDialog` stay clean, flat, and typographic (no outer card-in-card boxes, no bordered badges/chips, no `32×32` colored icon squares). Render authentic monochrome WinUI 3 vector glyphs (`Viewbox`/`Canvas`/`Path` bound to `Foreground` — rounded-square Instagram camera with centered lens + top-right dot, paired with rounded-rectangle YouTube play glyph, never generic Segoe `\uE722`).
- **Invariants & Tests**:
  - Preserve `RootGrid.RequestedTheme` + `ActualThemeChanged` caption color sync, `SettingsDialog.RequestedTheme = ActualTheme`, unpackaged SDK 1.7 compatibility, `WinRT.Interop`, `SHOpenFolderAndSelectItems`, `ITaskbarList3`, and all `UniversalDownloader.Tests` assertions (`HeroPercentText`, `StatusPhaseLabel`, `QueueAndHistoryItems`, `SelectedQueueFilter`, `SwitchToFirefoxCookiesAndRetry`, etc.).

### 5.3 Linux (`apps/linux/` — Pure GTK4 >= 4.14 DE-Adaptive, Rust + Blueprint `.blp`)
- **Strict Version Guardrail (Ubuntu 24.04 / CI Compatibility)**:
  - `Cargo.toml` pins `gtk4` (`v4_14`) with **zero Libadwaita dependency** (see [ADR-0002](../decisions/0002-pure-gtk4-de-adaptive-linux-ui.md)).
  - **DO NOT use GTK 4.16+ CSS** (`color-mix()`, CSS `--custom-properties`, `@media (prefers-color-scheme: ...)`). On GTK 4.20+, `AppearanceMonitor` sets `gtk-interface-color-scheme` to the effective `dark` or `light` (never `default`, which GTK's stock theme renders light), and uses `gtk-application-prefer-dark-theme` on GTK 4.14.
  - Use strictly pure GTK 4.14 primitives: `Gtk.ApplicationWindow` (`default-width: 720; default-height: 600; width-request: 540;`), DE-adaptive `Gtk.HeaderBar` (attached via `window.set_titlebar` on GNOME CSD; kept inline as a slim `.ssd-toolbar` with `show-title-buttons: false` on KDE Plasma / XFCE / Cinnamon / Tiling WMs so KWin/Xfwm/Muffin draws a real native SSD titlebar), responsive `Gtk.Overlay` + `Gtk.Revealer` inline (`>= 820px`) / overlay (`< 820px`) Downloads sidebar driven by `GdkSurface::layout`, custom pure-GTK4 `ClampBin` (`660px` max width), `Gtk.Overlay` transient toast pill, linked `Gtk.ToggleButton` groups, `Gtk.CheckButton`, `Gtk.Revealer`, `Gtk.ProgressBar`, `Gtk.Spinner`, `Gtk.DropTarget`, `Gtk.Expander`, `Gtk.DropDown`, `Gtk.Switch`, `Gtk.SpinButton`, and a transient `Gtk.Window` Preferences window.
- **Minimal Flat DE-Adaptive CSS (`resources/style.css`)**:
  - Sync `.de-gnome`/`.de-kde`/`.de-traditional`/`.de-tiling`/`.de-other`, `.theme-dark`/`.theme-light`, `.theme-follows-system`, `.high-contrast`, and `.reduced-motion` classes via `AppearanceMonitor` (`org.freedesktop.portal.Settings` `org.freedesktop.appearance` + `gtk::Settings`).
  - Dynamically override `@qw_accent_light` / `@qw_accent_dark` with WCAG AA (`>= 4.5:1`) variants of the live XDG Portal `accent-color` when reported by the desktop.
  - On non-GNOME desktops when matching OS appearance (`.theme-follows-system`), inherit native GTK4 theme surfaces (`@theme_bg_color`, `@theme_base_color`, `@theme_fg_color`, `@borders` — e.g., Breeze-GTK on KDE Plasma) alongside DE-appropriate corner radii; when forcing the opposite Light/Dark mode, fall back cleanly to Dabbler's self-contained WCAG AA palette.
  - Keep `4px` flat solid `status_progress_bar` and `2px` flat row progress hairline; keep restrained `Gtk.TextTag` error/warning tinting only inside `log_text_view`.
- **Compatibility Guardrails**:
  - Keep existing `state::model` & `state::desktop` unit tests passing (`cargo test -p universal-downloader-linux --no-default-features`): keep `ToolChipView.label` test-compatible while hiding the header button on `Ready`/`Checking` (`show_tool_status_in_header()`, showing only on `Updating` or `Degraded`/`Missing`, and never showing a `"YouTube & Instagram"` header subtitle). Use authentic `16×16` monochrome symbolic SVGs (`ud-instagram-symbolic.svg` rounded-square camera + centered lens + top-right dot, paired with `ud-youtube-symbolic.svg`) registered in `resources.gresource.xml`.

---

## 6. Keyboard Shortcuts & Accessibility

Every shortcut and accessibility guarantee remains intact across all 3 platforms:

| Action | macOS | Windows & Linux |
|---|---|---|
| Focus URL Input | `Cmd + L` | `Ctrl + L` |
| Paste & Focus URL | `Cmd + Shift + V` | `Ctrl + Shift + V` |
| Start Download / Add to Queue | `Return` *(or `Cmd + Return`)* | `Enter` |
| Switch to YouTube / Instagram | `Cmd + 1` / `Cmd + 2` | `Ctrl + 1` / `Ctrl + 2` |
| Choose Output Folder | `Cmd + O` | `Ctrl + O` |
| Toggle Downloads Sidebar | `Cmd + Shift + D` | `Ctrl + Shift + D` |
| Toggle Activity Log | `Cmd + Shift + L` | `Ctrl + Shift + L` |
| Open Settings / Preferences | `Cmd + ,` | `Ctrl + ,` |
| Cancel Active Download | `Cmd + .` | `Ctrl + .` |
| Quit Application | `Cmd + Q` | `Alt + F4` / `Ctrl + Q` |

### Accessibility Baseline
- Full keyboard-only navigation with crisp native focus rings across every control.
- Explicit accessible names and tooltips on every icon-only button (`Clear`, `Reveal`, `Copy URL`, `Retry`, `Cancel`, `Remove`, `Theme`, `Settings`) and hidden visual form labels (`"Media URL"`, `"Format"`, `"Resolution"`, `"Output folder"`).
- Segmented controls and filter tabs expose the current choice to assistive technology, not only by colour.
- Live screen-reader announcements (`VoiceOver`, `Narrator`, `Orca`) for inline validation errors, download completion, and failures. On Windows, toasts announce completion and failure.
- Strict respect for Reduced Motion (`accessibilityReduceMotion`, `UISettings.AnimationsEnabled`, `gtk-enable-animations`), High Contrast, and dynamic font scaling.
