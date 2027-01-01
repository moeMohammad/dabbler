# Changelog

All notable user-facing changes to Dabbler are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow the policy in
[docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md).

Agents: add an entry under `## [Unreleased]` in the same commit as every user-facing change.
`scripts/bump-version.py` moves these entries into a versioned section when a release is cut,
and the release workflow publishes that section as the GitHub release notes.

## [Unreleased]

## [0.3.0] - 2027-01-01

### Added
- Download a whole Instagram saved collection at once. Paste the collection's link (or your “All posts” link) with cookies from the browser where you are logged in. Photos and every carousel slide are included, and progress shows which item is downloading. Posts already in the save folder are skipped, so downloading the collection again only fetches what is new.

## [0.2.3] - 2026-12-26

### Fixed
- Linux: fixed the narrow-window Downloads overlay drawer leaving an un-dimmed, unclickable dead zone across the middle of the window, and fixed the Downloads sidebar stretching past 320 px on wide windows or stealing width from the main pane while closed.
- Linux: closing the narrow-window Downloads overlay drawer now releases clicks immediately, and focusing/pasting/dropping a link or loading a link from history dismisses the overlay so the form and **Download** button are immediately accessible.
- Linux: long spaceless URLs and error messages now wrap cleanly instead of widening the window; the Activity Log **Copy** button no longer overlaps the log box; the Preferences **Tools** status summary no longer gets squeezed at minimum width; and Activity Log auto-scrolling and text selection stay reliable on GTK 4.20+.

## [0.2.2] - 2026-12-26

### Fixed
- Windows: the main column is centered again. With a short save folder path it sat too far right, and **Paste**, **Download** and **Copy** were cut off at the window edge or behind the Downloads sidebar.
- Windows: the minimize, maximize and close buttons line up with the other header icons.
- Windows: the **Firefox cookies** checkbox and the Downloads filter tabs line up with the text beside and above them.

## [0.2.1] - 2026-12-25

### Changed
- Windows and Linux: every build of Dabbler now contains the same, fixed FFmpeg version (30 November 2026) instead of whichever was newest that day.
- Saving each file of a playlist is faster when the download folder already holds many files.
- Linux: the window uses less CPU while downloads are running, especially with long playlists or a long download history.
- Settings from “Snatch” and the original “Universal Downloader” prototype are no longer imported on first launch.

### Fixed
- YouTube Shorts and other vertical videos now download at the chosen resolution. Choosing 1080p used to save 608×1080 instead of 1080×1920.
- A download no longer replaces an existing file whose name differs only in ways the disk ignores, such as how an accented letter is encoded. It is saved under a numbered name instead.
- File names no longer start with a piece of the video ID when that ID contains two underscores in a row.
- Linux: YouTube videos with very long titles in scripts such as Japanese or Arabic no longer fail with a “File name too long” error. The file name is shortened instead.
- An age-restricted YouTube video now suggests turning on Firefox cookies instead of showing yt-dlp’s command-line advice.
- Settings can be changed again while the download folder is unavailable, for example on an unplugged drive.
- **Remove** on a finished download now removes it with one click. Its history entry used to take its place in the list.
- Quitting with downloads still waiting in the queue no longer loses them. They appear in history as cancelled, so you can download them again.
- A damaged download history file no longer stops Dabbler from starting. The file is renamed to `history.db.corrupt` and a new history begins.
- A link with nothing to download, such as an empty playlist, is now reported as failed instead of “Download completed successfully”.
- Linux: a Dabbler built from source and started from inside another app’s AppImage no longer offers an update that would overwrite that other app.
- Linux: cookies from the Chromium snap, Ubuntu’s default Chromium, are found again.
- macOS: clicking a finished or failed download in the sidebar now shows its details, error and log while other downloads are running.
- macOS: after closing the “update is ready” banner, **Check for Updates** brings it back so you can still install the update.
- **Use Firefox Cookies & Retry** stays available after you turn on Firefox cookies, as the hint asks. The plain **Retry** kept running without cookies.
- Windows: **Use Firefox Cookies & Retry** keeps the failed download’s format and resolution instead of using whatever the form currently shows.
- Windows: choosing cookies.txt without picking a file now shows an error instead of downloading without cookies.
- Windows: clicking a download notification brings the running Dabbler window to the front instead of opening a second copy.
- Windows: screen readers now say which source, format, resolution, cookie, appearance and filter option is selected.
- Windows: Narrator now announces form errors and the automatic switch between YouTube and Instagram.
- Windows: the installer no longer offers an “all users” option, which installed Dabbler into a single user’s private folder.
- Linux: on GTK 4.20 and later, Dabbler no longer shows a light, low-contrast window when following a dark system.
- Linux: when a preference can’t be saved, Preferences now says why and the control returns to the saved value.
- Linux: switching to another window while typing a folder path no longer creates and saves the half-typed folder.
- Linux: **Clear** on the History tab now also removes downloads finished in this session.
- Linux: screen readers now announce the name of each switch, dropdown and number field in Preferences and Advanced Cookies.
- The Activity Log no longer shows raw `__UD_POST__` marker lines.
- A download no longer fails or loses its file when yt-dlp prints text that isn’t valid UTF-8, for example on Linux with an older language setting.
- When YouTube’s challenge solver fails, the failed download now says to check Deno and update yt-dlp.
- Cookie error hints name the browser properly, such as “Google Chrome” instead of “chrome”.
- The download speed no longer briefly reads “Unknown B/s” at the start of a transfer.
- A finished download no longer stays listed as active when several downloads end at almost the same moment, and its notification is no longer skipped.
- If a finished download can’t be added to the history, its Activity Log says so.
- Changing a setting that can’t be saved no longer changes it anyway until the next start.
- One value in `settings.json` that Dabbler doesn’t recognize no longer resets every other setting, and a file it can’t fully read is kept as `settings.json.corrupt`.
- Folders whose name ends in a space can be chosen as the download folder.
- A read-only `cookies.txt` is refused before the download starts. Before, the download was saved but marked as failed.
- Linux: with several Firefox installations, cookies come from the most recently used profile.
- The app no longer crashes at launch when an environment variable isn’t valid UTF-8.
- **Check for Updates** always reports its result, even when an automatic check is already running.
- If the downloaded app update disappears before it is installed, the banner now offers to download it again.
- Refreshing the media tools while yt-dlp updates no longer makes the update look finished or removes the new version.
- If the system blocks the bundled yt-dlp, **Refresh** now reports it as missing instead of ready, so it can be repaired by updating.
- A slow yt-dlp start check no longer leaves a stray process and about 70 MB of temporary files behind.
- A damaged certificate file in `SSL_CERT_FILE` or similar variables no longer blocks app and yt-dlp updates.
- Windows: Settings no longer keeps showing “Checking for yt-dlp updates...” after the update has finished or failed.
- Windows: leaving the output folder box empty now brings back the saved folder instead of staying blank.
- Windows: yt-dlp warnings and errors are now highlighted in the Activity Log.
- Windows: Browse no longer closes Dabbler when it runs as administrator. It shows an error instead.
- Windows: an error is now shown when the download history can’t be cleared.
- Windows: the selected option is easier to read in High Contrast.
- Windows: colours now update when High Contrast is turned on or off while Dabbler is open.
- Windows: a “Ctrl+L” tooltip no longer appears when the mouse rests on the window.
- Windows: the Activity Log now opens at, and follows, its last line.
- Windows: an update no longer stops to ask about the Visual C++ runtime.
- Windows: the installer now refuses ARM64 Windows 10, which can’t run Dabbler, instead of installing an app that won’t start.
- macOS: an output folder that can’t be used now shows its error in Settings too, not only in the main window.
- macOS: when **Check for yt-dlp Updates** or the appearance button fails, the main window now says why.
- macOS: the first notification for a download that finishes in the background is no longer lost while macOS asks for permission.
- macOS: **Reveal in Finder** now tells you when the file and its folder are gone instead of doing nothing.
- macOS: changing a setting no longer discards an output folder you typed but hadn’t confirmed.
- macOS: the cookies.txt picker now accepts files without a .txt extension.
- macOS: the Activity Log now highlights yt-dlp warnings and errors, and no longer colours a line red because a title contains “ERROR”.
- macOS: small grey text, row icons and red error text are easier to read.
- macOS: VoiceOver now says which cookie source is active on the **Advanced cookies** button.
- macOS: the Activity Log opens at its latest line.
- Retrying a failed download with other cookies keeps its format and folder without changing your default folder.
- Windows: small grey text and red error text are easier to read.
- Linux: **Reveal in Files** now tells you when the file and its folder are gone or no file manager opens, instead of doing nothing.
- Linux: the Activity Log keeps your selection and scroll position when new lines arrive, and follows its last line only while you are at the bottom.
- Linux: the Activity Log now highlights yt-dlp warnings and errors, and no longer colours a line red because a title contains “ERROR”.
- Linux: finished downloads are listed by when they finished.
- Linux: on GNOME, the Downloads drawer no longer opens over the form in windows just under 820 pixels wide.
- Linux: the form and the update banner no longer animate when the desktop asks for reduced motion.
- Linux: screen readers now announce every finished or failed download, including one that fails again after **Retry**.
- Linux: buttons that can’t be used now look disabled, and the yt-dlp update button says why.
- Linux: small grey text, red error text, the link field’s hint and accent colours taken from the desktop are easier to read.
- Linux: Dabbler’s launcher entry no longer claims to open links, which it ignored.
- Linux: the AppImage starts checking its tools faster because it includes their versions.
- The message about a failed app update no longer says “failed” twice.
- Linux: **Retry** and **Use Firefox Cookies & Retry** in the main window no longer crash the app.
- **Check for yt-dlp updates automatically** now works. The setting was on by default but did nothing; Dabbler now updates yt-dlp in the background at most once a day, never during a download.
- Updating yt-dlp on a slow connection no longer fails after two minutes.

## [0.2.0] - 2026-12-25

### Added
- In-app updates: Dabbler now checks GitHub for new releases at launch and every 12 hours. A slim banner offers the new version, and **Update** downloads and checksum-verifies it. **Restart to update** installs it and reopens Dabbler, with no manual download. This works for the macOS app, the Windows installer version and the Linux AppImage. Other builds, such as the Windows portable ZIP, get a link to the release page. Settings has a new "App Updates" group with a **Check for Updates** button and an automatic-check toggle, and macOS adds **Check for Updates…** to the app menu.
- Windows: the installer and portable ZIP now include a `licenses` folder with Dabbler's MIT license, third-party notices, the Microsoft Windows App SDK and WebView2 license terms, and FFmpeg's LGPL/GPL texts. The installer shows a license agreement page before installing.

### Fixed
- Fixed a macOS crash in the bundled Deno runtime that could leave YouTube downloads with only images available and a “Requested format is not available” error.
- macOS now explains when Firefox cookies are missing or inaccessible. You can retry a public link without cookies or choose another source without re-entering the URL.
- macOS now shows the current YouTube playlist title and item number. The main progress bar, Downloads sidebar and Dock advance as files download and retain playlist progress during processing.
- Linux now shows the current YouTube playlist title and item number. The main progress bar and Downloads sidebar advance as files download and retain playlist progress during processing.
- Windows now shows the current YouTube playlist title and item number. The main progress bar, Downloads sidebar and taskbar button advance as files download and retain playlist progress during processing.
- Windows: videos with a colon or other special characters in the title no longer fail with “Could not move staged file”. One such title made a whole playlist fail with nothing saved.
- Linux and Windows: buttons in the Downloads sidebar keep responding while a download is running, instead of being replaced each time its progress changes.
- Linux and macOS: a yt-dlp, FFmpeg or Deno check made just after the file is written no longer reports the tool as missing because the file is briefly busy.
- `THIRD_PARTY_LICENSES.md` now lists the Windows App SDK as proprietary Microsoft terms (it said MIT), and the BtbN FFmpeg builds as LGPL-3.0-or-later (it said LGPL-2.1).

## [0.1.0] - 2026-12-17

First public release.

### Added
- YouTube downloads as MP4 (1080p / 720p / 480p) or MP3 (192 kbps), including playlists with collision-free file names.
- Instagram Reels, Posts and Carousels, with authenticated media via browser cookies (Firefox by default) or a Netscape `cookies.txt` file.
- Native apps for macOS (SwiftUI, Apple Silicon), Windows (WinUI 3, x64 installer and portable ZIP) and Linux (GTK4 AppImage, x86_64), sharing one Rust core.
- Bundled `yt-dlp`, `ffmpeg`/`ffprobe` and `deno`, so nothing else needs to be installed; `yt-dlp` updates itself with checksum verification.
- Download queue with cancellation, progress, history, and a collapsible Downloads sidebar.

[Unreleased]: https://github.com/moeMohammad/dabbler/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/moeMohammad/dabbler/compare/v0.2.3...v0.3.0
[0.2.3]: https://github.com/moeMohammad/dabbler/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/moeMohammad/dabbler/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/moeMohammad/dabbler/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/moeMohammad/dabbler/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/moeMohammad/dabbler/releases/tag/v0.1.0
