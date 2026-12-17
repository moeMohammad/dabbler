#!/usr/bin/env python3
"""Bump or verify Dabbler's app version across every file that carries it.

See docs/specs/RELEASES_AND_VERSIONING.md for the versioning policy.

Usage:
  python3 scripts/bump-version.py current            # print the current version
  python3 scripts/bump-version.py patch|minor|major  # compute the next version and apply it
  python3 scripts/bump-version.py 1.4.0              # apply an explicit version
  python3 scripts/bump-version.py --check [X.Y.Z]    # verify all files agree (CI release guard)
  add --dry-run to any bump to print the plan without writing

Applying a version:
  * rewrites every version-bearing file listed in VERSION_FILES,
  * increments the macOS build number (CURRENT_PROJECT_VERSION),
  * adds a <release> entry to the Linux AppStream metainfo,
  * moves CHANGELOG.md's "## [Unreleased]" entries into a new "## [X.Y.Z] - YYYY-MM-DD" section,
  * refreshes Cargo.lock for the workspace crates (`cargo update --workspace --offline`).

Pre-release suffixes (-rc.1, -beta.2) are never written to files: files always carry the
plain X.Y.Z and release candidates are expressed only through the Git tag (vX.Y.Z-rc.N).
"""

from __future__ import annotations

import argparse
import datetime as dt
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
TAG_VERSION = re.compile(r"^v?((?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))(?:-[0-9A-Za-z.-]+)?$")

# (path, regex with one capture group around the version, replacement template)
# `{v}` = X.Y.Z, `{v4}` = X.Y.Z.0 (Windows four-part numeric versions).
VERSION_FILES: list[tuple[str, str, str]] = [
    ("Cargo.toml", r'(?m)^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"', "{v}"),
    ("apps/macos/project.yml", r'MARKETING_VERSION: "([^"]+)"', "{v}"),
    ("apps/windows/Directory.Build.props", r"<Version>([^<]+)</Version>", "{v}"),
    ("apps/windows/Directory.Build.props", r"<AssemblyVersion>([^<]+)</AssemblyVersion>", "{v4}"),
    ("apps/windows/Directory.Build.props", r"<FileVersion>([^<]+)</FileVersion>", "{v4}"),
    ("apps/windows/src/UniversalDownloader/app.manifest", r'<assemblyIdentity version="([^"]+)"', "{v4}"),
    ("apps/windows/installer/UniversalDownloader.iss", r'#define MyAppVersion "([^"]+)"', "{v}"),
    ("apps/linux/packaging/deb/control", r"(?m)^Version: (\S+)$", "{v}"),
    ("apps/linux/data/io.github.moemohammad.Dabbler.metainfo.xml.in", r'<release version="([^"]+)"', "{v}"),
    ("docs/specs/RELEASES_AND_VERSIONING.md", r"\*\*Current Version\*\*: `([^`]+)`", "{v}"),
]
MACOS_BUILD = ("apps/macos/project.yml", r'CURRENT_PROJECT_VERSION: "(\d+)"')
METAINFO = "apps/linux/data/io.github.moemohammad.Dabbler.metainfo.xml.in"
CHANGELOG = "CHANGELOG.md"
REPO_URL = "https://github.com/moeMohammad/dabbler"


def read(rel: str) -> str:
    return (REPO / rel).read_text(encoding="utf-8")


def write(rel: str, text: str) -> None:
    (REPO / rel).write_text(text, encoding="utf-8")


def found_versions() -> list[tuple[str, str]]:
    out = []
    for rel, pattern, template in VERSION_FILES:
        m = re.search(pattern, read(rel))
        if not m:
            sys.exit(f"error: version pattern not found in {rel}: {pattern}")
        value = m.group(1)
        if template == "{v4}":
            value = value[:-2] if value.endswith(".0") and value.count(".") == 3 else value
        out.append((rel, value))
    return out


def current_version() -> str:
    return found_versions()[0][1]


def check(expected: str | None) -> int:
    versions = found_versions()
    want = expected or versions[0][1]
    bad = [(rel, v) for rel, v in versions if v != want]
    if bad:
        print(f"error: version mismatch (expected {want}):", file=sys.stderr)
        for rel, v in bad:
            print(f"  {rel}: {v}", file=sys.stderr)
        return 1
    print(f"OK: all {len(versions)} version fields are {want}")
    return 0


def next_version(current: str, part: str) -> str:
    major, minor, patch = (int(x) for x in SEMVER.match(current).groups())
    if part == "major":
        return f"{major + 1}.0.0"
    if part == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def changelog_release(text: str, version: str, today: str) -> str:
    if re.search(rf"(?m)^## \[{re.escape(version)}\]", text):
        sys.exit(f"error: {CHANGELOG} already has a [{version}] section")
    m = re.search(r"(?ms)^## \[Unreleased\]\n(.*?)(?=^## \[|\Z)", text)
    if not m:
        sys.exit(f"error: {CHANGELOG} has no '## [Unreleased]' section")
    body = m.group(1).strip()
    if not body:
        sys.exit(f"error: {CHANGELOG} [Unreleased] is empty; add entries before releasing")
    new = f"## [Unreleased]\n\n## [{version}] - {today}\n\n{body}\n\n"
    text = text[: m.start()] + new + text[m.end():]
    # Maintain compare links at the bottom of the file.
    prev = re.search(r"(?m)^## \[(\d+\.\d+\.\d+)\]", text[text.index(f"## [{version}]") + 1:])
    text = re.sub(r"(?m)^\[Unreleased\]: .*$", f"[Unreleased]: {REPO_URL}/compare/v{version}...HEAD", text)
    link = (
        f"[{version}]: {REPO_URL}/compare/v{prev.group(1)}...v{version}"
        if prev
        else f"[{version}]: {REPO_URL}/releases/tag/v{version}"
    )
    text = re.sub(r"(?m)^(\[Unreleased\]: .*)$", rf"\1\n{link}", text, count=1)
    return text


def apply(version: str, dry_run: bool) -> int:
    old = current_version()
    if version == old:
        sys.exit(f"error: version is already {version}")
    today = dt.date.today().isoformat()
    v4 = f"{version}.0"
    pending: dict[str, str] = {}

    def get(rel: str) -> str:
        return pending.get(rel, read(rel))

    # The metainfo keeps history: insert a new <release> rather than rewriting the newest one.
    meta = get(METAINFO)
    entry = (
        f'    <release version="{version}" date="{today}">\n'
        f"      <description>\n"
        f"        <p>Dabbler {version}. Full release notes are on GitHub.</p>\n"
        f"      </description>\n"
        f'      <url type="details">{REPO_URL}/releases/tag/v{version}</url>\n'
        f"    </release>\n"
    )
    pending[METAINFO] = meta.replace("  <releases>\n", "  <releases>\n" + entry, 1)

    for rel, pattern, template in VERSION_FILES:
        if rel == METAINFO:
            continue
        text = get(rel)
        m = re.search(pattern, text)
        value = template.format(v=version, v4=v4)
        pending[rel] = text[: m.start(1)] + value + text[m.end(1):]

    rel, pattern = MACOS_BUILD
    text = get(rel)
    m = re.search(pattern, text)
    build = int(m.group(1)) + 1
    pending[rel] = text[: m.start(1)] + str(build) + text[m.end(1):]

    pending[CHANGELOG] = changelog_release(get(CHANGELOG), version, today)

    print(f"Bumping {old} -> {version} (macOS build {build}, {today})")
    for rel in pending:
        print(f"  update {rel}")
    if dry_run:
        print("dry run: nothing written")
        return 0
    for rel, text in pending.items():
        write(rel, text)
    result = subprocess.run(
        ["cargo", "update", "--workspace", "--offline"], cwd=REPO, capture_output=True, text=True
    )
    if result.returncode != 0:
        print("warning: `cargo update --workspace --offline` failed; run `cargo update --workspace` "
              "to refresh Cargo.lock:\n" + result.stderr, file=sys.stderr)
    else:
        print("  update Cargo.lock")
    return check(version)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("target", nargs="?", help="current | patch | minor | major | X.Y.Z")
    parser.add_argument("--check", nargs="?", const="", metavar="VERSION",
                        help="verify all files agree (optionally against VERSION or a vX.Y.Z[-rc.N] tag)")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    if args.check is not None:
        expected = None
        if args.check:
            m = TAG_VERSION.match(args.check)
            if not m:
                sys.exit(f"error: not a version or tag: {args.check}")
            expected = m.group(1)
        return check(expected)
    if args.target in (None, "current"):
        print(current_version())
        return 0
    if args.target in ("patch", "minor", "major"):
        return apply(next_version(current_version(), args.target), args.dry_run)
    if not SEMVER.match(args.target):
        sys.exit("error: version must be plain X.Y.Z (express release candidates only in the Git tag)")
    return apply(args.target, args.dry_run)


if __name__ == "__main__":
    sys.exit(main())
