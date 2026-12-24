#!/usr/bin/env bash
set -euo pipefail

# Build and install Dabbler (Release) into /Applications/Dabbler.app.
# Usage:
#   ./scripts/install-macos.sh                   # Build + install (fetches sidecars if missing)
#   ./scripts/install-macos.sh --refresh-sidecars # Force re-download of sidecars
#   ./scripts/install-macos.sh --open            # Launch the installed app after installing

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MACOS_DIR="${ROOT_DIR}/apps/macos"
SIDECAR_DIR="${MACOS_DIR}/Sources/Resources/bin"
DERIVED_DATA="${MACOS_DIR}/build/DerivedData"
APP_DISPLAY_NAME="Dabbler.app"
LEGACY_APP_NAMES=("Snatch.app" "Universal Downloader.app")

if [ -w "/Applications" ]; then
  INSTALL_DIR="/Applications"
else
  INSTALL_DIR="${HOME}/Applications"
  mkdir -p "${INSTALL_DIR}"
fi
INSTALL_PATH="${INSTALL_DIR}/${APP_DISPLAY_NAME}"

REFRESH_SIDECARS=0
OPEN_AFTER=0
for arg in "$@"; do
  case "${arg}" in
    --refresh-sidecars) REFRESH_SIDECARS=1 ;;
    --open) OPEN_AFTER=1 ;;
    *)
      echo "Unknown option: ${arg}" >&2
      echo "Usage: $0 [--refresh-sidecars] [--open]" >&2
      exit 2
      ;;
  esac
done

# 1. Ensure macOS sidecar binaries (yt-dlp, ffmpeg, ffprobe, deno) are present
if [ "${REFRESH_SIDECARS}" -eq 1 ] \
  || [ ! -x "${SIDECAR_DIR}/yt-dlp" ] \
  || [ ! -x "${SIDECAR_DIR}/ffmpeg" ] \
  || [ ! -x "${SIDECAR_DIR}/ffprobe" ] \
  || [ ! -x "${SIDECAR_DIR}/deno" ]; then
  echo "==> Fetching macOS sidecars into ${SIDECAR_DIR}..."
  python3 "${ROOT_DIR}/scripts/fetch-sidecars.py" --platform macos
else
  echo "==> Sidecars already present in ${SIDECAR_DIR} (pass --refresh-sidecars to re-fetch)."
fi

# 2. Rebuild Rust UniFFI XCFramework & Swift bindings (Release)
echo "==> Building Rust UniFFI XCFramework and Swift bindings..."
"${ROOT_DIR}/scripts/gen-swift-bindings.sh" --release

# 3. Regenerate Xcode project from project.yml
echo "==> Generating Xcode project via xcodegen..."
(cd "${MACOS_DIR}" && xcodegen generate)

# 4. Build Release .app bundle (match architectures present in DownloaderCoreFFI.xcframework)
echo "==> Building Dabbler (Release)..."
XCFW_LIB="$(find "${MACOS_DIR}/Packages/DownloaderCore/Binaries/DownloaderCoreFFI.xcframework" -name 'libdownloader_ffi.a' | head -n 1)"
XCODE_ARCH_FLAGS=()
if [ -n "${XCFW_LIB}" ]; then
  LIPO_INFO="$(lipo -info "${XCFW_LIB}" 2>/dev/null || true)"
  if echo "${LIPO_INFO}" | grep -q "arm64" && echo "${LIPO_INFO}" | grep -q "x86_64"; then
    echo "    Detected universal (arm64 + x86_64) XCFramework."
  else
    HOST_ARCH="$(uname -m)"
    echo "    Detected single-arch XCFramework; building Release for ${HOST_ARCH}."
    XCODE_ARCH_FLAGS=(ONLY_ACTIVE_ARCH=YES "ARCHS=${HOST_ARCH}")
  fi
fi

xcodebuild \
  -project "${MACOS_DIR}/Dabbler.xcodeproj" \
  -scheme Dabbler \
  -configuration Release \
  -derivedDataPath "${DERIVED_DATA}" \
  "${XCODE_ARCH_FLAGS[@]}" \
  build

BUILT_APP="${DERIVED_DATA}/Build/Products/Release/Dabbler.app"
if [ ! -d "${BUILT_APP}" ]; then
  echo "ERROR: Built app bundle not found at ${BUILT_APP}" >&2
  exit 1
fi

# 5. Ensure bundled sidecars are executable and ad-hoc signed with hardened runtime
# Note: yt-dlp_macos is a PyInstaller single-file binary that dlopens its extracted Python.framework,
# so it requires YtDlpEntitlements.plist (disable-library-validation) under Hardened Runtime.
APP_BIN_DIR="${BUILT_APP}/Contents/Resources/bin"
YTDLP_ENTITLEMENTS="${MACOS_DIR}/Sources/Resources/YtDlpEntitlements.plist"
for tool in yt-dlp ffmpeg ffprobe deno; do
  if [ ! -f "${APP_BIN_DIR}/${tool}" ]; then
    echo "ERROR: Expected bundled sidecar missing: ${APP_BIN_DIR}/${tool}" >&2
    exit 1
  fi
  chmod +x "${APP_BIN_DIR}/${tool}"
  if [ "${tool}" = "yt-dlp" ]; then
    codesign --force --sign - --options runtime --entitlements "${YTDLP_ENTITLEMENTS}" "${APP_BIN_DIR}/${tool}"
  elif [ "${tool}" = "deno" ]; then
    codesign --force --sign - --options runtime --entitlements "${MACOS_DIR}/Sources/Resources/DenoEntitlements.plist" "${APP_BIN_DIR}/${tool}"
  else
    codesign --force --sign - --options runtime "${APP_BIN_DIR}/${tool}"
  fi
done

# Verify signed sidecars once at build time and record verified versions + post-sign sizes
# into sidecars-manifest.json before sealing the app signature so first-launch startup probe is instant.
echo "==> Verifying signed sidecars and stamping sidecars-manifest.json..."
"${ROOT_DIR}/scripts/check-macos-deno.sh" "${APP_BIN_DIR}/deno"
YTDLP_VER="$("${APP_BIN_DIR}/yt-dlp" --version)"
FFMPEG_VER="$("${APP_BIN_DIR}/ffmpeg" -version | head -n 1)"
FFPROBE_VER="$("${APP_BIN_DIR}/ffprobe" -version | head -n 1)"
DENO_VER="$("${APP_BIN_DIR}/deno" --version | head -n 1)"
if [ -z "${YTDLP_VER}" ] || [ -z "${FFMPEG_VER}" ] || [ -z "${FFPROBE_VER}" ] || [ -z "${DENO_VER}" ]; then
  echo "ERROR: Sidecar verification returned empty version output." >&2
  exit 1
fi
python3 - "${APP_BIN_DIR}" "${YTDLP_VER}" "${FFMPEG_VER}" "${FFPROBE_VER}" "${DENO_VER}" <<'PY'
import json
import sys
from pathlib import Path

bin_dir = Path(sys.argv[1])
versions = {
    "yt-dlp": sys.argv[2].strip(),
    "ffmpeg": sys.argv[3].strip(),
    "ffprobe": sys.argv[4].strip(),
    "deno": sys.argv[5].strip(),
}
manifest_path = bin_dir / "sidecars-manifest.json"
if manifest_path.is_file():
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
else:
    data = {"platform": "macos", "arch": "host", "entries": []}

entries = list(data.get("entries", []))
for tool_name, ver in versions.items():
    exe_path = bin_dir / tool_name
    size = exe_path.stat().st_size if exe_path.is_file() else None
    matched = next((e for e in entries if e.get("tool") == tool_name), None)
    if matched is None:
        matched = {"tool": tool_name, "version": ver, "outputs": [tool_name]}
        entries.append(matched)
    matched["resolved_version"] = ver
    if tool_name == "yt-dlp":
        matched["version"] = ver
    if size is not None:
        sizes = dict(matched.get("output_sizes", {}))
        sizes[tool_name] = size
        matched["output_sizes"] = sizes

data["entries"] = entries
manifest_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
PY

codesign --force --sign - --options runtime --entitlements "${MACOS_DIR}/Sources/Resources/Entitlements.plist" "${BUILT_APP}"

# 6. Gracefully quit any running instance (new or legacy name) before replacing the installed bundle
for proc_name in Dabbler Snatch UniversalDownloader; do
  if pgrep -x "${proc_name}" >/dev/null 2>&1; then
    echo "==> Quitting running ${proc_name} instance..."
    osascript -e 'tell application "Dabbler" to quit' >/dev/null 2>&1 || true
    osascript -e 'tell application "Snatch" to quit' >/dev/null 2>&1 || true
    osascript -e 'tell application "Universal Downloader" to quit' >/dev/null 2>&1 || true
    sleep 1
    pkill -x "${proc_name}" >/dev/null 2>&1 || true
  fi
done

# 7. Install to /Applications/Dabbler.app (and remove legacy app bundles if present)
for legacy_name in "${LEGACY_APP_NAMES[@]}"; do
  legacy_path="${INSTALL_DIR}/${legacy_name}"
  if [ -d "${legacy_path}" ]; then
    echo "==> Removing legacy ${legacy_path}..."
    rm -rf "${legacy_path}"
  fi
done
echo "==> Installing to ${INSTALL_PATH}..."
rm -rf "${INSTALL_PATH}"
ditto "${BUILT_APP}" "${INSTALL_PATH}"

# 8. Verify installed bundle signature
echo "==> Verifying installed bundle signature..."
codesign --verify --deep --strict "${INSTALL_PATH}"
echo "    yt-dlp : ${YTDLP_VER}"
echo "    ffmpeg : ${FFMPEG_VER}"
echo "    ffprobe: ${FFPROBE_VER}"
echo "    deno   : ${DENO_VER}"
echo "==> Installed cleanly at: ${INSTALL_PATH}"

if [ "${OPEN_AFTER}" -eq 1 ]; then
  open "${INSTALL_PATH}"
fi
