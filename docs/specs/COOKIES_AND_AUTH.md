# Browser Cookies & Authentication Specification

- **Status**: Active
- **Last Updated**: 2026-12-24
- **Scope**: `crates/downloader-core/src/cookies/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [DOWNLOAD_ENGINE.md](DOWNLOAD_ENGINE.md), [UI_UX_SPEC.md](UI_UX_SPEC.md)

---

## 1. Philosophy & UX Model

YouTube (age-restricted / bot-check videos) and Instagram (private posts, Stories, login-walled Reels) frequently require cookies from a logged-in browser session.

Carrying forward the cross-platform design refined in the legacy Python prototype's `universal_downloader/core/cookies.py`:

1. **Simple Default Path (Primary UI)**:
   - Each tab exposes a single **`Firefox cookies`** checkbox.
   - When checked, `downloader-core` passes `--cookies-from-browser firefox` directly to `yt-dlp`.
   - **Why Firefox is the primary recommendation**: Unlike Chromium browsers on Windows (App-Bound Encryption / DPAPI locks) and macOS (Keychain prompts) or Safari (Full Disk Access restriction), Firefox stores its SQLite cookie database unencrypted in predictable user profile directories across macOS, Windows, and Linux — making it by far the most reliable zero-friction path for end users.
2. **Advanced Cookie Options (Collapsible Disclosure / Advanced Sheet)**:
   - Users can choose **another installed browser** (from OS-supported browsers detected by `downloader-core`) **OR** pick a **Netscape `cookies.txt` file** via native file picker.
   - **Mutual Exclusivity Rule**: Enabling the quick `Firefox cookies` checkbox, selecting an alternate browser, and supplying a `cookies.txt` file are strictly mutually exclusive. `downloader-core` enforces this invariant and returns `CoreError::InvalidOptions` if violated.
3. **Zero Cookie Exfiltration**:
   - `downloader-core` **never** reads, parses, copies, logs, or persists the contents of any browser cookie database or `cookies.txt` file. It only inspects filesystem metadata (existence & `mtime`) to resolve profile paths and passes the selected source reference to `yt-dlp`.

---

## 2. Supported Browsers by Operating System

| Browser ID | Display Name | Family | macOS | Windows | Linux |
|---|---|---|---|---|---|
| `firefox` | Firefox | Gecko | Yes (Default) | Yes (Default) | Yes (Default) |
| `chrome` | Google Chrome | Chromium | Yes | Yes | Yes |
| `chromium` | Chromium | Chromium | Yes | Yes | Yes |
| `brave` | Brave | Chromium | Yes | Yes | Yes |
| `edge` | Microsoft Edge | Chromium | Yes | Yes | Yes |
| `opera` | Opera | Chromium | Yes | Yes | Yes |
| `vivaldi` | Vivaldi | Chromium | Yes | Yes | Yes |
| `safari` | Safari | WebKit | Yes | No | No |

`supported_browsers()` returns the OS-appropriate list (exposing `safari` **only** on macOS), alongside a `detected: bool` hint indicating whether a profile directory appears to exist on the user's machine so UIs can highlight detected browsers without blocking manual selection.

---

## 3. Cross-Platform Browser Data Directory Discovery

`cookies/discovery.rs` ports the exact symmetric candidate model from the legacy Python prototype's `universal_downloader/core/cookies.py`:

### 3.1 Linux (`XDG_CONFIG_HOME` fallback `~/.config`)
- **Firefox**:
  1. `xdg`: `$XDG_CONFIG_HOME/mozilla/firefox`
  2. `legacy`: `~/.mozilla/firefox`
  3. `flatpak-config`: `~/.var/app/org.mozilla.firefox/config/mozilla/firefox`
  4. `flatpak-legacy`: `~/.var/app/org.mozilla.firefox/.mozilla/firefox`
  5. `snap`: `~/snap/firefox/common/.mozilla/firefox`
- **Chromium Family** (`native`, plus `snap` and `flatpak` candidates where applicable):
  - `chrome`: `$XDG_CONFIG_HOME/google-chrome`, Flatpak `com.google.Chrome`
  - `chromium`: `$XDG_CONFIG_HOME/chromium`, Snap `chromium`, Flatpak `org.chromium.Chromium`
  - `brave`: `$XDG_CONFIG_HOME/BraveSoftware/Brave-Browser`, Snap `brave`, Flatpak `com.brave.Browser`
  - `edge`: `$XDG_CONFIG_HOME/microsoft-edge`, Flatpak `com.microsoft.Edge`
  - `opera`: `$XDG_CONFIG_HOME/opera`, Snap `opera`, Flatpak `com.opera.Opera`
  - `vivaldi`: `$XDG_CONFIG_HOME/vivaldi`, Snap `vivaldi`, Flatpak `com.vivaldi.Vivaldi`
  - Snap root format: `~/snap/<snap_name>/current/.config/<linux_path>`
  - Flatpak root format: `~/.var/app/<flatpak_id>/config/<linux_path>`

### 3.2 macOS (`~/Library/Application Support`)
- `firefox`: `~/Library/Application Support/Firefox/Profiles`
- `safari`: `~/Library/Containers/com.apple.Safari/Data/Library/Cookies`
- `chrome`: `~/Library/Application Support/Google/Chrome`
- `chromium`: `~/Library/Application Support/Chromium`
- `brave`: `~/Library/Application Support/BraveSoftware/Brave-Browser`
- `edge`: `~/Library/Application Support/Microsoft Edge`
- `opera`: `~/Library/Application Support/com.operasoftware.Opera`
- `vivaldi`: `~/Library/Application Support/Vivaldi`

### 3.3 Windows (`%LOCALAPPDATA%` default, `%APPDATA%` for Roaming)
- `firefox`: `%APPDATA%\Mozilla\Firefox\Profiles` (roaming; note `yt-dlp` auto-discovers Firefox natively)
- `chrome`: `%LOCALAPPDATA%\Google\Chrome\User Data`
- `chromium`: `%LOCALAPPDATA%\Chromium\User Data`
- `brave`: `%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data`
- `edge`: `%LOCALAPPDATA%\Microsoft\Edge\User Data`
- `opera`: `%APPDATA%\Opera Software\Opera Stable` *(Roaming AppData!)*
- `vivaldi`: `%LOCALAPPDATA%\Vivaldi\User Data`

---

## 4. Profile Resolution Algorithm

### 4.1 Firefox & Safari (Non-Chromium)
- **Firefox**:
  - macOS and Windows pass `profile = None` for native yt-dlp discovery.
  - On macOS only, the worker checks the standard Firefox Profiles directory for a regular `cookies.sqlite` before launching yt-dlp for a Firefox request. This metadata check runs on each attempt, including Retry. It never opens the database. A usable sibling profile takes precedence over an inaccessible one. The startup browser list remains a directory hint.
  - A missing database, blocked access and other lookup failures receive distinct guidance. The user can review access, choose another cookie source or explicitly retry a public link without cookies. Dabbler never changes authentication automatically.
  - On Linux, if a native (`xdg` or `legacy`) Firefox directory exists, return `profile = None`; if **only** a Snap or Flatpak Firefox profile directory exists, pass the resolved profile container path to `yt-dlp` if needed (tested against current `yt-dlp` native Snap/Flatpak probing).
- **Safari (macOS only)**:
  - Always return `profile = None` (`--cookies-from-browser safari`).

### 4.2 Chromium-Based Browsers
1. Candidate profile subdirectories checked under each browser root:
   - `"Default"`, `"Profile 1"`, `"Profile 2"`, ..., `"Profile 9"`.
2. Inside each profile directory, check both cookie database paths:
   - `<profile>/Cookies`
   - `<profile>/Network/Cookies` (modern Chromium layout)
3. Select the profile directory whose cookie database has the **most recent `mtime`**.
4. **Native-First Passthrough Rule**:
   - If the `native` installation candidate contains a valid Cookies database, return `profile = None` so `yt-dlp` runs its native discovery (preserving `Local State` key lookup).
   - If the `native` installation does **not** have cookies, inspect alternative candidates (`snap`, `flatpak`) in order and return the **specific profile directory path** (e.g., `/home/user/.var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser/Profile 2`). Passing the profile directory (not the parent root) ensures `yt-dlp` treats its parent as the User Data dir to locate `Local State`.

---

## 5. Platform Security & Permission Pitfalls

Each platform guide and `engine/hints.rs` must account for real-world OS constraints:

| Platform | Browser | Known Constraint | Mitigation |
|---|---|---|---|
| **macOS** | Firefox | Privacy restrictions can hide an existing profile from the downloader. | Explain the permission issue, offer Open Privacy Settings and let the user retry without cookies. |
| **macOS** | Safari | Protected by TCC (`~/Library/Containers/com.apple.Safari/...` requires **Full Disk Access**). | Surface a clear inline guidance alert with a deep-link button to `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`, or recommend Firefox. |
| **macOS** | Chromium (Chrome/Brave/Edge) | Triggers macOS Keychain access dialog (`"yt-dlp wants to use your confidential information stored in 'Chrome Safe Storage'"`). | Explain expected prompt in UI tooltip; Firefox avoids Keychain prompts entirely. |
| **macOS** | App Sandbox | Sandboxed Mac App Store apps cannot read browser profile folders at all. | Ship macOS app **non-sandboxed**, Developer ID signed & notarized (see [MACOS.md](../platforms/MACOS.md)). |
| **Windows** | Chromium (Chrome/Edge v127+) | Chromium locks `Cookies` exclusively while running **and** enforces App-Bound Encryption (`v20`) which breaks DPAPI decryption in `yt-dlp`. | Recommend **Firefox cookies** as the primary option; detect DPAPI and locked-DB errors in `hints.rs` and guide users to close the browser, switch to Firefox, or export a Netscape `cookies.txt` file. |
| **Windows** | MSIX Virtualization | Packaged MSIX apps virtualize `%LOCALAPPDATA%` / `%APPDATA%`, which can hide browser profiles. | Ship Windows app as **unpackaged, self-contained** WinUI 3 (see [WINDOWS.md](../platforms/WINDOWS.md)). |
| **Linux** | Flatpak Packaging | Default Flatpak sandbox blocks reading `~/.mozilla/firefox` and browser config dirs. | Document explicit read-only filesystem permissions (or user-documented Flatseal opt-in) for browser cookie directories in [LINUX.md](../platforms/LINUX.md), and support `cookies.txt` via XDG File Chooser Portal inside strict sandboxes. |

---

## 6. Test Matrix

Unit tests in `crates/downloader-core/src/cookies/` must mirror and expand the legacy Python prototype's `tests/test_cookies.py`:
- Linux native Chromium install -> returns `None` (let `yt-dlp` use default).
- Linux Snap & Flatpak Chromium installs when native is missing -> returns exact `<alt-root>/<Profile>` path.
- Chromium `Network/Cookies` subdir discovery.
- Multiple Chromium profiles (`Default` vs `Profile 1`) -> selects newest `mtime`.
- macOS and Windows stock/missing installs -> returns `None` for the native profile override.
- macOS Firefox worker checks cover missing and empty folders, access-denied guidance, a database disappearing during download and an explicit cookie-free retry.
- Windows Opera resolves under `%APPDATA%` (roaming), whereas Chrome/Brave/Edge/Vivaldi resolve under `%LOCALAPPDATA%`.
- `safari` appears in `supported_browsers("macos")` and NEVER in Linux or Windows.
- Mutual-exclusivity validation rejects `browser + cookie_file` and rejects nonexistent `cookie_file`.
