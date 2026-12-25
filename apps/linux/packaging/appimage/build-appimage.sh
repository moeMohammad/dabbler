#!/usr/bin/env bash
set -euo pipefail

# Build a self-contained Dabbler AppImage with bundled yt-dlp, ffmpeg, ffprobe, and deno.
# Requirements on Linux build host:
#   - Rust toolchain + GTK4 dev headers + blueprint-compiler
#   - python3 (for scripts/fetch-sidecars.py if apps/linux/bin/ is not pre-populated)
#   - appimagetool (https://github.com/AppImage/appimagetool)

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../../../.." && pwd)"
LINUX_DIR="${REPO_ROOT}/apps/linux"

HOST_ARCH="$(uname -m)"
case "${HOST_ARCH}" in
  x86_64|amd64)
    APPIMAGE_ARCH="x86_64"
    FETCH_ARCH="x86_64"
    ;;
  aarch64|arm64)
    APPIMAGE_ARCH="aarch64"
    FETCH_ARCH="arm64"
    ;;
  *)
    echo "error: unsupported architecture: ${HOST_ARCH}" >&2
    exit 1
    ;;
esac

APP_ID="io.github.moemohammad.Dabbler"
BUILD_ROOT="${LINUX_DIR}/target-appimage"
APPDIR="${BUILD_ROOT}/Dabbler.AppDir"
OUT_APPIMAGE="${BUILD_ROOT}/Dabbler-${APPIMAGE_ARCH}.AppImage"

rm -rf "${APPDIR}"

echo "[1/4] Building dabbler (release)..."
(cd "${REPO_ROOT}" && cargo build --release -p universal-downloader-linux)

install -Dm755 \
  "${REPO_ROOT}/target/release/dabbler" \
  "${APPDIR}/usr/bin/dabbler"

echo "[2/4] Bundling SHA-256 verified sidecar binaries into AppDir/usr/bin..."
SIDECAR_DIR="${LINUX_DIR}/bin"
if [[ ! -x "${SIDECAR_DIR}/yt-dlp" || ! -x "${SIDECAR_DIR}/ffmpeg" || ! -x "${SIDECAR_DIR}/ffprobe" || ! -x "${SIDECAR_DIR}/deno" ]]; then
  python3 "${REPO_ROOT}/scripts/fetch-sidecars.py" \
    --platform linux \
    --arch "${FETCH_ARCH}" \
    --out-dir "${SIDECAR_DIR}"
fi

for tool in yt-dlp ffmpeg ffprobe deno; do
  if [[ ! -f "${SIDECAR_DIR}/${tool}" ]]; then
    echo "error: missing sidecar binary ${SIDECAR_DIR}/${tool}" >&2
    exit 1
  fi
  install -Dm755 "${SIDECAR_DIR}/${tool}" "${APPDIR}/usr/bin/${tool}"
done
# Known versions. The AppImage mounts at a new path each launch, so cached probes never match and
# without this every start would unpack yt-dlp only to read its version.
if [[ -f "${SIDECAR_DIR}/sidecars-manifest.json" ]]; then
  install -Dm644 "${SIDECAR_DIR}/sidecars-manifest.json" "${APPDIR}/usr/bin/sidecars-manifest.json"
else
  echo "warning: no sidecars-manifest.json; the app will probe its tools on every start" >&2
fi

echo "[3/4] Installing desktop entry, metainfo, icons, and AppRun..."
install -Dm644 \
  "${LINUX_DIR}/data/${APP_ID}.desktop.in" \
  "${APPDIR}/usr/share/applications/${APP_ID}.desktop"
install -Dm644 \
  "${LINUX_DIR}/data/${APP_ID}.desktop.in" \
  "${APPDIR}/${APP_ID}.desktop"

install -Dm644 \
  "${LINUX_DIR}/data/${APP_ID}.metainfo.xml.in" \
  "${APPDIR}/usr/share/metainfo/${APP_ID}.metainfo.xml"

install -Dm644 \
  "${LINUX_DIR}/resources/icons/hicolor/scalable/apps/${APP_ID}.svg" \
  "${APPDIR}/usr/share/icons/hicolor/scalable/apps/${APP_ID}.svg"
install -Dm644 \
  "${LINUX_DIR}/resources/icons/hicolor/256x256/apps/${APP_ID}.png" \
  "${APPDIR}/usr/share/icons/hicolor/256x256/apps/${APP_ID}.png"
install -Dm644 \
  "${LINUX_DIR}/resources/icons/hicolor/256x256/apps/${APP_ID}.png" \
  "${APPDIR}/${APP_ID}.png"

cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "${0}")")"
export APPDIR="${HERE}"
export PATH="${HERE}/usr/bin:${PATH}"
export XDG_DATA_DIRS="${HERE}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "${HERE}/usr/bin/dabbler" "$@"
EOF
chmod 0755 "${APPDIR}/AppRun"

echo "[4/4] Packaging AppImage..."
if ! command -v appimagetool >/dev/null 2>&1; then
  echo "error: appimagetool not found in PATH. AppDir staged cleanly at: ${APPDIR}" >&2
  exit 1
fi

ARCH="${APPIMAGE_ARCH}" appimagetool "${APPDIR}" "${OUT_APPIMAGE}"
echo "Built AppImage: ${OUT_APPIMAGE}"
