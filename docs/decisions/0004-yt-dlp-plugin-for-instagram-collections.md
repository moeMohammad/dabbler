# 0004: yt-dlp Plugin for Saved Instagram Collections

- **Status**: Accepted
- **Date**: 2027-01-01
- **Related Docs**: [DOWNLOAD_ENGINE.md](../specs/DOWNLOAD_ENGINE.md), [COOKIES_AND_AUTH.md](../specs/COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md)

## Context
Users want to download a saved Instagram collection with one link. yt-dlp has no extractor for it: it follows the redirect to the login page and fails with `Unsupported URL`. The list comes from a private Instagram API that needs the account's cookies, and Dabbler must never read cookie contents.

## Decision
Ship a small yt-dlp extractor plugin. The core embeds it, writes it into the job's staging folder and passes `--plugin-dirs`, only for saved collection links. It builds on yt-dlp's own Instagram extractor, and the rest of the pipeline treats the collection as a playlist.

The plugin is Python, but runs in the interpreter inside the standalone yt-dlp binary. Users still need no Python.

## Alternatives Considered
1. **Call Instagram from Rust**: keeps everything in one language, but the core would have to decrypt browser cookies itself or have yt-dlp export them to a file. Both break the cookie rules, and the browser-like requests yt-dlp makes would have to be rebuilt.
2. **Bundle gallery-dl**: supports collections, but adds a fourth sidecar to ship, update and license for one feature, with its own progress output to parse.
3. **Contribute the extractor to yt-dlp**: still worthwhile, and would let us delete the plugin, but its timing isn't ours.

## Consequences
- Cookies stay inside yt-dlp, and all three platforms get the feature without UI or FFI changes.
- yt-dlp promises no stability for plugins or for the extractor methods used here. A yt-dlp self-update can break collections until the next Dabbler release; other downloads never load the plugin. CI tests it against the latest yt-dlp.
