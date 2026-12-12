#!/usr/bin/env python3
"""Validate all relative Markdown links across the Universal Downloader repository.

Exits with status 0 if every relative link resolves to an existing file or directory
within the repository root, or status 1 if any broken or escaping links are found.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path
from urllib.parse import unquote

SKIP_DIRS = {
    ".git",
    "target",
    "node_modules",
    ".build",
    "build",
    "DerivedData",
    "bin",
    "obj",
    ".flatpak-builder",
    "__pycache__",
    ".venv",
}

EXTERNAL_SCHEMES = (
    "http://",
    "https://",
    "mailto:",
    "tel:",
    "ftp://",
    "file://",
    "x-apple.systempreferences:",
    "ms-settings:",
)

# Inline Markdown links and images: [label](target) or ![alt](target)
INLINE_LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)\n]+)\)")
# Reference link definitions: [label]: target
REF_LINK_RE = re.compile(r"^\s*\[[^\]]+\]:\s*(\S+)")
# Inline code spans: `...`
INLINE_CODE_RE = re.compile(r"`[^`]*`")
# Fenced code block delimiter at line start: ``` or ~~~
FENCE_RE = re.compile(r"^\s*(`{3,}|~{3,})")


def extract_target(raw: str) -> str:
    """Normalize a Markdown link target, stripping surrounding <> and optional title."""
    target = raw.strip()
    if target.startswith("<") and ">" in target:
        target = target[1 : target.index(">")].strip()
    else:
        # Strip optional title after whitespace: path/to/file.md "Title"
        parts = target.split()
        target = parts[0] if parts else ""
    return target


def is_external_or_anchor(target: str) -> bool:
    if not target or target.startswith("#"):
        return True
    lower = target.lower()
    return any(lower.startswith(scheme) for scheme in EXTERNAL_SCHEMES)


def iter_markdown_files(root: Path) -> list[Path]:
    files: list[Path] = []
    for path in sorted(root.rglob("*.md")):
        rel_parts = path.relative_to(root).parts
        if any(part in SKIP_DIRS for part in rel_parts[:-1]):
            continue
        files.append(path)
    return files


def check_file(md_path: Path, root: Path) -> tuple[int, list[str]]:
    """Check all relative links in one Markdown file. Returns (checked_count, errors)."""
    checked = 0
    errors: list[str] = []
    in_fence = False
    fence_char = ""
    fence_len = 0

    rel_md = md_path.relative_to(root)
    lines = md_path.read_text(encoding="utf-8").splitlines()

    for line_no, line in enumerate(lines, start=1):
        fence_match = FENCE_RE.match(line)
        if fence_match:
            marker = fence_match.group(1)
            if not in_fence:
                in_fence = True
                fence_char = marker[0]
                fence_len = len(marker)
            elif marker[0] == fence_char and len(marker) >= fence_len:
                in_fence = False
            continue

        if in_fence:
            continue

        # Remove inline code spans so code examples don't trigger false positives
        cleaned = INLINE_CODE_RE.sub("", line)

        raw_targets: list[str] = [m.group(1) for m in INLINE_LINK_RE.finditer(cleaned)]
        ref_match = REF_LINK_RE.match(cleaned)
        if ref_match:
            raw_targets.append(ref_match.group(1))

        for raw_target in raw_targets:
            target = extract_target(raw_target)
            if is_external_or_anchor(target):
                continue

            # Strip fragment (#section) and query string (?...)
            path_part = target.split("#", 1)[0].split("?", 1)[0]
            path_part = unquote(path_part)
            if not path_part:
                continue

            checked += 1
            if path_part.startswith("/"):
                resolved = (root / path_part.lstrip("/")).resolve()
            else:
                resolved = (md_path.parent / path_part).resolve()

            try:
                resolved.relative_to(root.resolve())
            except ValueError:
                errors.append(
                    f"{rel_md}:{line_no}: link '{target}' escapes repository root"
                )
                continue

            if not resolved.exists():
                errors.append(
                    f"{rel_md}:{line_no}: broken relative link '{target}'"
                )

    return checked, errors


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate relative Markdown links across the repository."
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="Repository root directory (default: parent of scripts/).",
    )
    args = parser.parse_args()

    root = args.root.resolve()
    if not root.is_dir():
        print(f"error: root directory not found: {root}", file=sys.stderr)
        return 2

    md_files = iter_markdown_files(root)
    total_checked = 0
    all_errors: list[str] = []

    for md_file in md_files:
        checked, errors = check_file(md_file, root)
        total_checked += checked
        all_errors.extend(errors)

    if all_errors:
        print(
            f"FAILED: {len(all_errors)} broken Markdown link(s) across {len(md_files)} file(s):",
            file=sys.stderr,
        )
        for err in all_errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(
        f"OK: verified {total_checked} relative link(s) across {len(md_files)} Markdown file(s)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
