#!/usr/bin/env python3
"""Download and SHA-256 verify managed sidecar binaries for Universal Downloader.

Fetches official standalone releases of:
  - yt-dlp   (https://github.com/yt-dlp/yt-dlp/releases)
  - ffmpeg + ffprobe (FFmpeg-Builds for Windows/Linux; ffmpeg-static b6.1.1 for macOS)
  - deno     (https://github.com/denoland/deno/releases)

All downloads are verified against SHA-256 checksums before being atomically placed into
the output directory. Uses only the Python 3 standard library.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import urllib.error
import urllib.request
import zipfile
from dataclasses import dataclass
from pathlib import Path, PureWindowsPath
from typing import Iterable

USER_AGENT = "universal-downloader-sidecar-fetcher/0.1"
DEFAULT_DENO_VERSION = "v2.9.9"
MACOS_FFMPEG_STATIC_TAG = "b6.1.1"

# Verified SHA-256 digests for eugeneware/ffmpeg-static b6.1.1 macOS binaries
MACOS_FFMPEG_PINNED_SHA256: dict[str, str] = {
    "ffmpeg-darwin-arm64": "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584",
    "ffprobe-darwin-arm64": "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64",
    "ffmpeg-darwin-x64": "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894",
    "ffprobe-darwin-x64": "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0",
}

# FFmpeg for Windows and Linux: a month-end autobuild, which upstream keeps for two years.
# How to move to a newer one: docs/specs/SIDECAR_BINARIES.md §3.1
FFMPEG_AUTOBUILD_TAG = "autobuild-2026-11-30-12-45"
FFMPEG_AUTOBUILD_VERSION = "N-129410-g7deb6639f9"
FFMPEG_AUTOBUILD_SHA256: dict[str, str] = {
    "linux64-gpl.tar.xz": "d6f0959892078e58b7e1c7f90c00a8385c69bbcbfbce7a26f53892523ab972d7",
    "linux64-lgpl.tar.xz": "0b657db17dd40917b19e8cf79a5c8808f15f1d9c21150d731df4fd9bb6ecba8b",
    "linuxarm64-gpl.tar.xz": "6845ae01fb79bd25224c27d63a201eff24888c7c59e7e533c6e4ce07da3fa8ea",
    "linuxarm64-lgpl.tar.xz": "ec1a54062d3a9e0b7ac4ce8955292ad555a7b279b3c4ceb576784339630de9b3",
    "win64-gpl.zip": "18fbb8bf7aea6afd9defd850778e71f5944131b7cab49f5e32931fe8826a3822",
    "win64-lgpl.zip": "b63089a6e0f4f5d15f5e7f84b230277dedbe1d5db23f0ab0b21200589ce58237",
    "winarm64-gpl.zip": "429ffae12bfe050efc9383a16545e079ce8eb96ed6c5af5f82e94029f6061ef1",
    "winarm64-lgpl.zip": "7dd0f81049fa503032bf023df39bf994c803db22c0ac94d6818f6124d99ca557",
}

DEFAULT_OUT_DIRS: dict[str, Path] = {
    "macos": Path("apps/macos/Sources/Resources/bin"),
    "windows": Path("apps/windows/src/UniversalDownloader/bin-sidecars"),
    "linux": Path("apps/linux/bin"),
}

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")


@dataclass(frozen=True)
class PlannedDownload:
    tool: str
    version: str
    asset_name: str
    url: str
    checksum_url: str | None
    pinned_sha256: str | None
    output_binaries: tuple[str, ...]
    archive_kind: str | None  # None | "zip" | "tar.xz"


def detect_platform() -> str:
    sys_name = platform.system().lower()
    if sys_name == "darwin":
        return "macos"
    if sys_name == "windows":
        return "windows"
    if sys_name == "linux":
        return "linux"
    raise RuntimeError(f"Unsupported host platform: {sys_name}")


def detect_arch() -> str:
    machine = platform.machine().lower()
    if machine in ("arm64", "aarch64"):
        return "arm64"
    if machine in ("x86_64", "amd64", "x64"):
        return "x86_64"
    raise RuntimeError(f"Unsupported host architecture: {machine}")


def github_request(url: str, method: str = "GET") -> urllib.request.Request:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT}, method=method)
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if token:
        # Unredirected: release downloads redirect to another host, which must not get the token.
        req.add_unredirected_header("Authorization", f"Bearer {token}")
    return req


def http_get_bytes(url: str, timeout: int = 30) -> bytes:
    with urllib.request.urlopen(github_request(url), timeout=timeout) as resp:
        return resp.read()


def http_download_file(url: str, dest: Path, timeout: int = 180) -> str:
    """Stream-download URL to dest and return lowercase hex SHA-256 digest."""
    hasher = hashlib.sha256()
    req = github_request(url)
    with urllib.request.urlopen(req, timeout=timeout) as resp, dest.open("wb") as fh:
        while True:
            chunk = resp.read(1024 * 256)
            if not chunk:
                break
            fh.write(chunk)
            hasher.update(chunk)
    return hasher.hexdigest()


def resolve_latest_tag(repo: str) -> str:
    # Prefer the web redirect (`/releases/latest` -> `/releases/tag/<tag>`) to avoid
    # consuming GitHub REST API rate limits; fall back to the JSON API if needed.
    redirect_url = f"https://github.com/{repo}/releases/latest"
    try:
        req = github_request(redirect_url, method="HEAD")
        with urllib.request.urlopen(req, timeout=20) as resp:
            final_url = resp.geturl()
        if "/releases/tag/" in final_url:
            tag = final_url.rsplit("/releases/tag/", 1)[-1].split("?", 1)[0].strip("/")
            if tag:
                return tag
    except (urllib.error.URLError, OSError):
        pass

    url = f"https://api.github.com/repos/{repo}/releases/latest"
    payload = json.loads(http_get_bytes(url, timeout=20).decode("utf-8"))
    tag = payload.get("tag_name")
    if not tag:
        raise RuntimeError(f"Failed to determine latest release tag for {repo}")
    return str(tag)


def probe_version(binary: Path, tool: str) -> str:
    """Return the version line the app would read, so it need not run the tool at first launch."""
    flag = "--version" if tool == "deno" else "-version"
    output = subprocess.run(
        [str(binary), flag], check=True, capture_output=True, encoding="utf-8", timeout=60
    ).stdout
    return output.strip().splitlines()[0].strip()


def read_manifest_entries(path: Path, target_platform: str, arch: str) -> list[dict[str, object]]:
    """Return the entries of an earlier run for the same target, whose tools may be kept."""
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    if (manifest.get("platform"), manifest.get("arch")) != (target_platform, arch):
        return []
    return manifest["entries"]


def _path_basename(raw_path: str) -> str:
    cleaned = raw_path.strip().lstrip("*")
    if "\\" in cleaned or (len(cleaned) >= 2 and cleaned[1] == ":"):
        return PureWindowsPath(cleaned).name
    return Path(cleaned).name


def parse_sha256sums(text: str, asset_name: str) -> str:
    """Parse `<hex>  <filename>` lines or one PowerShell Get-FileHash record."""
    lines = [line.strip() for line in text.splitlines() if line.strip()]

    # PowerShell `Get-FileHash | Format-List` output (used by Windows Deno releases):
    #   Algorithm : SHA256
    #   Hash      : <64-HEX>
    #   Path      : C:\...\deno-x86_64-pc-windows-msvc.zip
    record = {
        key.strip().lower(): val.strip()
        for key, sep, val in (line.partition(":") for line in lines)
        if sep
    }
    if record.get("algorithm") == "SHA256" and _path_basename(record.get("path", "")) == asset_name:
        digest = record.get("hash", "").lower()
        if HEX64_RE.fullmatch(digest):
            return digest

    # Standard GNU/BSD sha256sum format: `<64-hex>  [*]<filename>`
    for line in lines:
        parts = line.split(None, 1)
        if len(parts) < 2:
            continue
        digest = parts[0].lower()
        filename = parts[1].strip().lstrip("*")
        if filename == asset_name or _path_basename(filename) == asset_name:
            if not HEX64_RE.fullmatch(digest):
                raise ValueError(f"Malformed SHA-256 digest for {asset_name}: {digest}")
            return digest

    raise ValueError(f"Asset '{asset_name}' not found in checksum manifest")


def plan_downloads(
    target_platform: str,
    arch: str,
    tools: Iterable[str],
    yt_dlp_version: str,
    deno_version: str,
    ffmpeg_license: str,
) -> list[PlannedDownload]:
    exe = ".exe" if target_platform == "windows" else ""
    plans: list[PlannedDownload] = []
    tool_set = set(tools)

    if "yt-dlp" in tool_set:
        if target_platform == "macos":
            asset = "yt-dlp_macos"
        elif target_platform == "windows":
            asset = "yt-dlp_arm64.exe" if arch == "arm64" else "yt-dlp.exe"
        else:
            asset = "yt-dlp_linux_aarch64" if arch == "arm64" else "yt-dlp_linux"

        if yt_dlp_version == "latest":
            base = "https://github.com/yt-dlp/yt-dlp/releases/latest/download"
        else:
            base = f"https://github.com/yt-dlp/yt-dlp/releases/download/{yt_dlp_version}"

        plans.append(
            PlannedDownload(
                tool="yt-dlp",
                version=yt_dlp_version,
                asset_name=asset,
                url=f"{base}/{asset}",
                checksum_url=f"{base}/SHA2-256SUMS",
                pinned_sha256=None,
                output_binaries=(f"yt-dlp{exe}",),
                archive_kind=None,
            )
        )

    if "deno" in tool_set:
        deno_target_map = {
            ("macos", "arm64"): "aarch64-apple-darwin",
            ("macos", "x86_64"): "x86_64-apple-darwin",
            ("windows", "x86_64"): "x86_64-pc-windows-msvc",
            ("windows", "arm64"): "aarch64-pc-windows-msvc",
            ("linux", "x86_64"): "x86_64-unknown-linux-gnu",
            ("linux", "arm64"): "aarch64-unknown-linux-gnu",
        }
        triple = deno_target_map[(target_platform, arch)]
        asset = f"deno-{triple}.zip"
        if deno_version == "latest":
            base = "https://github.com/denoland/deno/releases/latest/download"
        else:
            base = f"https://github.com/denoland/deno/releases/download/{deno_version}"

        plans.append(
            PlannedDownload(
                tool="deno",
                version=deno_version,
                asset_name=asset,
                url=f"{base}/{asset}",
                checksum_url=f"{base}/{asset}.sha256sum",
                pinned_sha256=None,
                output_binaries=(f"deno{exe}",),
                archive_kind="zip",
            )
        )

    if "ffmpeg" in tool_set:
        if target_platform == "macos":
            arch_suffix = "arm64" if arch == "arm64" else "x64"
            base = (
                f"https://github.com/eugeneware/ffmpeg-static/releases/download/"
                f"{MACOS_FFMPEG_STATIC_TAG}"
            )
            for bin_name in ("ffmpeg", "ffprobe"):
                asset = f"{bin_name}-darwin-{arch_suffix}"
                plans.append(
                    PlannedDownload(
                        tool=bin_name,
                        version=MACOS_FFMPEG_STATIC_TAG,
                        asset_name=asset,
                        url=f"{base}/{asset}",
                        checksum_url=None,
                        pinned_sha256=MACOS_FFMPEG_PINNED_SHA256[asset],
                        output_binaries=(bin_name,),
                        archive_kind=None,
                    )
                )
        else:
            plat_key, ext = {
                ("windows", "x86_64"): ("win64", "zip"),
                ("windows", "arm64"): ("winarm64", "zip"),
                ("linux", "x86_64"): ("linux64", "tar.xz"),
                ("linux", "arm64"): ("linuxarm64", "tar.xz"),
            }[(target_platform, arch)]
            build = f"{plat_key}-{ffmpeg_license}.{ext}"
            asset = f"ffmpeg-{FFMPEG_AUTOBUILD_VERSION}-{build}"
            base = (
                f"https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/"
                f"{FFMPEG_AUTOBUILD_TAG}"
            )
            plans.append(
                PlannedDownload(
                    tool="ffmpeg",
                    version=f"{FFMPEG_AUTOBUILD_VERSION}-{ffmpeg_license}",
                    asset_name=asset,
                    url=f"{base}/{asset}",
                    checksum_url=None,
                    pinned_sha256=FFMPEG_AUTOBUILD_SHA256[build],
                    output_binaries=(f"ffmpeg{exe}", f"ffprobe{exe}"),
                    archive_kind=ext,
                )
            )

    return plans


def make_executable(path: Path, target_platform: str) -> None:
    if target_platform != "windows":
        mode = path.stat().st_mode
        path.chmod(mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def atomic_install(src: Path, dest: Path, target_platform: str) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp_dest = dest.parent / f".{dest.name}.tmp.{os.getpid()}"
    shutil.copy2(src, tmp_dest)
    make_executable(tmp_dest, target_platform)
    os.replace(tmp_dest, dest)


def extract_binaries_from_zip(
    archive_path: Path, wanted_names: set[str], extract_dir: Path
) -> dict[str, Path]:
    found: dict[str, Path] = {}
    with zipfile.ZipFile(archive_path, "r") as zf:
        for info in zf.infolist():
            if info.is_dir():
                continue
            base = Path(info.filename).name
            if base in wanted_names and base not in found:
                out_path = extract_dir / base
                with zf.open(info, "r") as src, out_path.open("wb") as dst:
                    shutil.copyfileobj(src, dst)
                found[base] = out_path
    return found


def extract_binaries_from_tar(
    archive_path: Path, wanted_names: set[str], extract_dir: Path
) -> dict[str, Path]:
    found: dict[str, Path] = {}
    with tarfile.open(archive_path, "r:*") as tf:
        for member in tf.getmembers():
            if not member.isfile():
                continue
            base = Path(member.name).name
            if base in wanted_names and base not in found:
                extracted = tf.extractfile(member)
                if extracted is None:
                    continue
                out_path = extract_dir / base
                with extracted, out_path.open("wb") as dst:
                    shutil.copyfileobj(extracted, dst)
                found[base] = out_path
    return found


def execute_plan(
    plans: list[PlannedDownload],
    out_dir: Path,
    target_platform: str,
    arch: str,
    dry_run: bool,
    force: bool,
) -> int:
    if dry_run:
        print(
            f"[dry-run] platform={target_platform} arch={arch} out_dir={out_dir}"
        )
        for plan in plans:
            checksum_src = plan.checksum_url or f"pinned:{plan.pinned_sha256}"
            print(
                f"  - {plan.tool} ({plan.version}): {plan.url}\n"
                f"      checksum: {checksum_src}\n"
                f"      outputs:  {', '.join(plan.output_binaries)}"
            )
        return 0

    out_dir.mkdir(parents=True, exist_ok=True)
    manifest_entries: list[dict[str, object]] = []

    for plan in plans:
        dest_paths = [out_dir / name for name in plan.output_binaries]
        if not force and all(p.exists() for p in dest_paths):
            print(
                f"[skip] {plan.tool}: already present in {out_dir} "
                f"({', '.join(plan.output_binaries)}); pass --force to re-download"
            )
            continue

        if plan.pinned_sha256 is not None:
            expected_sha256 = plan.pinned_sha256.lower()
        elif plan.checksum_url is not None:
            print(f"[checksum] fetching {plan.checksum_url}")
            checksums = http_get_bytes(plan.checksum_url, timeout=30).decode("utf-8")
            expected_sha256 = parse_sha256sums(checksums, plan.asset_name)
        else:
            raise RuntimeError(f"No SHA-256 verification source configured for {plan.tool}")

        with tempfile.TemporaryDirectory(prefix=f"ud-sidecar-{plan.tool}-") as tmp:
            tmp_dir = Path(tmp)
            download_path = tmp_dir / plan.asset_name
            print(f"[download] {plan.tool}: {plan.url}")
            actual_sha256 = http_download_file(plan.url, download_path)

            if actual_sha256 != expected_sha256:
                raise RuntimeError(
                    f"SHA-256 mismatch for {plan.asset_name}!\n"
                    f"  expected: {expected_sha256}\n"
                    f"  actual:   {actual_sha256}"
                )
            print(f"[verified] {plan.asset_name} sha256={actual_sha256}")

            if plan.archive_kind is None:
                dest_name = plan.output_binaries[0]
                atomic_install(download_path, out_dir / dest_name, target_platform)
            else:
                wanted = set(plan.output_binaries)
                extract_dir = tmp_dir / "extracted"
                extract_dir.mkdir()
                if plan.archive_kind == "zip":
                    extracted = extract_binaries_from_zip(
                        download_path, wanted, extract_dir
                    )
                else:
                    extracted = extract_binaries_from_tar(
                        download_path, wanted, extract_dir
                    )

                missing = wanted - set(extracted.keys())
                if missing:
                    raise RuntimeError(
                        f"Archive {plan.asset_name} missing expected binaries: {sorted(missing)}"
                    )
                for name, src_path in extracted.items():
                    atomic_install(src_path, out_dir / name, target_platform)

            resolved_version = plan.version
            if plan.tool == "yt-dlp" and resolved_version == "latest":
                try:
                    resolved_version = resolve_latest_tag("yt-dlp/yt-dlp")
                except (RuntimeError, urllib.error.URLError, OSError):
                    resolved_version = plan.version

            output_sizes = {
                name: (out_dir / name).stat().st_size
                for name in plan.output_binaries
            }

            entry: dict[str, object] = {
                "tool": plan.tool,
                "version": resolved_version,
                "asset": plan.asset_name,
                "url": plan.url,
                "sha256": actual_sha256,
                "outputs": list(plan.output_binaries),
                "output_sizes": output_sizes,
            }
            if plan.tool == "yt-dlp":
                if resolved_version != "latest":
                    entry["resolved_version"] = resolved_version
            elif (target_platform, arch) == (detect_platform(), detect_arch()):
                entry["resolved_version"] = probe_version(
                    out_dir / plan.output_binaries[0], plan.tool
                )
            manifest_entries.append(entry)

    if manifest_entries:
        manifest_path = out_dir / "sidecars-manifest.json"
        fetched = {entry["tool"] for entry in manifest_entries}
        manifest_entries += [
            entry
            for entry in read_manifest_entries(manifest_path, target_platform, arch)
            if entry["tool"] not in fetched
        ]
        manifest_data = {
            "platform": target_platform,
            "arch": arch,
            "entries": manifest_entries,
        }
        manifest_path.write_text(
            json.dumps(manifest_data, indent=2) + "\n", encoding="utf-8"
        )
        print(f"[manifest] wrote {manifest_path}")

    return 0


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Download and SHA-256 verify yt-dlp, ffmpeg/ffprobe, and deno sidecar "
            "binaries for Universal Downloader."
        )
    )
    parser.add_argument(
        "--platform",
        choices=("macos", "windows", "linux"),
        default=None,
        help="Target OS platform (default: auto-detect host OS).",
    )
    parser.add_argument(
        "--arch",
        choices=("arm64", "x86_64"),
        default=None,
        help="Target CPU architecture (default: auto-detect host arch).",
    )
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=None,
        help="Destination directory for binaries (default: platform bundle dir).",
    )
    parser.add_argument(
        "--tools",
        default="yt-dlp,ffmpeg,deno",
        help="Comma-separated list of tools to fetch: yt-dlp,ffmpeg,deno (default: all).",
    )
    parser.add_argument(
        "--yt-dlp-version",
        default="latest",
        help="yt-dlp release tag or 'latest' (default: latest).",
    )
    parser.add_argument(
        "--deno-version",
        default=DEFAULT_DENO_VERSION,
        help=f"Deno release tag or 'latest' (default: {DEFAULT_DENO_VERSION}).",
    )
    parser.add_argument(
        "--ffmpeg-license",
        choices=("lgpl", "gpl"),
        default="lgpl",
        help="FFmpeg build license variant for Windows/Linux (default: lgpl).",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print planned download URLs and checksum sources without downloading.",
    )
    parser.add_argument(
        "--force",
        action="store_true",
        help="Re-download and overwrite binaries even if already present.",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    target_platform = args.platform or detect_platform()
    arch = args.arch or detect_arch()

    repo_root = Path(__file__).resolve().parent.parent
    out_dir = (
        args.out_dir.resolve()
        if args.out_dir is not None
        else (repo_root / DEFAULT_OUT_DIRS[target_platform]).resolve()
    )

    valid_tools = {"yt-dlp", "ffmpeg", "deno"}
    tools = [t.strip().lower() for t in args.tools.split(",") if t.strip()]
    unknown = set(tools) - valid_tools
    if unknown:
        print(f"error: unknown tool(s): {', '.join(sorted(unknown))}", file=sys.stderr)
        return 2

    plans = plan_downloads(
        target_platform=target_platform,
        arch=arch,
        tools=tools,
        yt_dlp_version=args.yt_dlp_version,
        deno_version=args.deno_version,
        ffmpeg_license=args.ffmpeg_license,
    )

    try:
        return execute_plan(
            plans=plans,
            out_dir=out_dir,
            target_platform=target_platform,
            arch=arch,
            dry_run=args.dry_run,
            force=args.force,
        )
    except (RuntimeError, ValueError, urllib.error.URLError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
