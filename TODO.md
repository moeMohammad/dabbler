# Platform tasks

## macOS

## Windows

### Show the current playlist title and live download progress

On Windows, fix the WinUI 3 transfer card, Downloads sidebar and taskbar so they show progress throughout a playlist. Reproduce the first title sticking and the jump from Processing to Completed. Follow [AGENTS.md](AGENTS.md) and use the [macOS behavior](docs/specs/UI_UX_SPEC.md#33-minimal-transfer-status-section-middle-of-left-main-pane) as the reference.

Enable the existing Rust `--progress` and YouTube `before_dl` options for Windows in `engine/args.rs`, preserving every other platform’s behavior. Check the generated C# mapping of `JobSnapshot` and update `MainViewModel`, `QueueItemViewModel` and taskbar progress as needed. Keep all yt-dlp parsing in Rust. Show the new title and item number before each transfer. Keep the overall percentage steady through merging and conversion, use item progress when the playlist length is unknown, and show 100% on completion.

Add xUnit coverage and run the Rust and Windows tests. Regenerate bindings, publish and reinstall on Windows. Verify an authorized multi-item MP4 playlist with separate audio and video, MP3 conversion, duplicate titles, cancellation, retry and a single download in the installed app. Check that history and saved files are intact. Update the affected docs and changelog, then remove this task once verified.

## Linux

### Show the current playlist title and live download progress

On Linux, fix the GTK4 transfer area and Downloads rows so the first title no longer sticks and progress advances before completion. Follow [AGENTS.md](AGENTS.md) and use the [macOS behavior](docs/specs/UI_UX_SPEC.md#33-minimal-transfer-status-section-middle-of-left-main-pane) as the reference.

Enable the existing Rust `--progress` and YouTube `before_dl` options for Linux in `engine/args.rs`, preserving every other platform’s behavior. Use core snapshots in `apps/linux/src/state/model.rs` and check GTK widget updates. Show the current title and item number before each transfer. Keep the overall percentage steady through merging and conversion, use item progress when the playlist length is unknown, and show 100% on completion. Keep yt-dlp parsing in the core and respect reduced motion.

Add presenter tests and run the Rust core, Linux presenter and GTK smoke tests under Xvfb. Build and reinstall on Linux. Verify an authorized multi-item MP4 playlist with separate audio and video, MP3 conversion, duplicate titles, cancellation, retry and a single download in the installed app. Check that history and saved files are intact. Update the affected docs and changelog, then remove this task once verified.
