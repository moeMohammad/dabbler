#!/usr/bin/env bash
set -euo pipefail

# Build Rust `downloader-ffi` staticlib, generate Swift UniFFI bindings, and
# assemble `apps/macos/Packages/DownloaderCore/Binaries/DownloaderCoreFFI.xcframework`.
#
# Usage:
#   ./scripts/gen-swift-bindings.sh [--release | --debug]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

PROFILE="release"
CARGO_PROFILE_ARGS=("--release")

for arg in "$@"; do
  case "$arg" in
    --release)
      PROFILE="release"
      CARGO_PROFILE_ARGS=("--release")
      ;;
    --debug)
      PROFILE="debug"
      CARGO_PROFILE_ARGS=()
      ;;
    -h|--help)
      echo "Usage: $0 [--release | --debug]"
      exit 0
      ;;
    *)
      echo "Error: unknown argument '$arg'" >&2
      echo "Usage: $0 [--release | --debug]" >&2
      exit 1
      ;;
  esac
done

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"

PKG_DIR="$REPO_ROOT/apps/macos/Packages/DownloaderCore"
SWIFT_SOURCES_DIR="$PKG_DIR/Sources/DownloaderCore"
BINARIES_DIR="$PKG_DIR/Binaries"
XCFRAMEWORK_OUT="$BINARIES_DIR/DownloaderCoreFFI.xcframework"

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/ud-swift-bindgen.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

BINDGEN_OUT="$WORK_DIR/bindgen"
HEADERS_DIR="$WORK_DIR/headers"
mkdir -p "$BINDGEN_OUT" "$HEADERS_DIR" "$SWIFT_SOURCES_DIR" "$BINARIES_DIR"

has_both_macos_targets() {
  if ! command -v rustup >/dev/null 2>&1; then
    return 1
  fi
  local installed
  installed="$(rustup target list --installed 2>/dev/null || true)"
  grep -qx "aarch64-apple-darwin" <<<"$installed" && grep -qx "x86_64-apple-darwin" <<<"$installed"
}

STATIC_LIB=""
BINDGEN_INPUT_LIB=""

pushd "$REPO_ROOT" >/dev/null

if has_both_macos_targets; then
  echo "==> Building universal macOS staticlib (aarch64-apple-darwin + x86_64-apple-darwin, profile: $PROFILE)..."
  cargo build -p downloader-ffi --lib ${CARGO_PROFILE_ARGS[@]+"${CARGO_PROFILE_ARGS[@]}"} --target aarch64-apple-darwin
  cargo build -p downloader-ffi --lib ${CARGO_PROFILE_ARGS[@]+"${CARGO_PROFILE_ARGS[@]}"} --target x86_64-apple-darwin

  ARM64_LIB="$REPO_ROOT/target/aarch64-apple-darwin/$PROFILE/libdownloader_ffi.a"
  X64_LIB="$REPO_ROOT/target/x86_64-apple-darwin/$PROFILE/libdownloader_ffi.a"
  STATIC_LIB="$WORK_DIR/libdownloader_ffi.a"
  lipo -create "$ARM64_LIB" "$X64_LIB" -output "$STATIC_LIB"
  BINDGEN_INPUT_LIB="$ARM64_LIB"
else
  HOST_ARCH="$(uname -m)"
  echo "==> Building host-architecture macOS staticlib ($HOST_ARCH, profile: $PROFILE)..."
  echo "    (Tip: install both aarch64-apple-darwin and x86_64-apple-darwin via rustup for a universal binary.)"
  cargo build -p downloader-ffi --lib ${CARGO_PROFILE_ARGS[@]+"${CARGO_PROFILE_ARGS[@]}"}
  STATIC_LIB="$REPO_ROOT/target/$PROFILE/libdownloader_ffi.a"
  BINDGEN_INPUT_LIB="$STATIC_LIB"
fi

if [[ ! -f "$STATIC_LIB" ]]; then
  echo "Error: expected static library not found at $STATIC_LIB" >&2
  exit 1
fi

# The generator only changes with the UniFFI pin, so keep one built copy per version. CI caches this
# folder (.github/workflows/macos.yml).
UNIFFI_VERSION="$(sed -n 's/^uniffi = "=\(.*\)"$/\1/p' Cargo.toml)"
if [[ -z "$UNIFFI_VERSION" ]]; then
  echo "Error: no exact uniffi pin found in Cargo.toml" >&2
  exit 1
fi
BINDGEN_DIR="$REPO_ROOT/apps/macos/build/uniffi-bindgen"
BINDGEN_BIN="$BINDGEN_DIR/uniffi-bindgen-$UNIFFI_VERSION-$(uname -m)"
if [[ ! -x "$BINDGEN_BIN" ]]; then
  echo "==> Building uniffi-bindgen $UNIFFI_VERSION..."
  cargo build --release -p downloader-bindgen
  mkdir -p "$BINDGEN_DIR"
  cp "$REPO_ROOT/target/release/uniffi-bindgen" "$BINDGEN_BIN"
fi

echo "==> Generating Swift UniFFI bindings..."
# --no-format: UniFFI runs `xcrun swift-format` without --in-place and discards the output, so
# formatting never changes the bindings, but it took about 11 minutes on GitHub's Xcode 16.4 runners.
"$BINDGEN_BIN" generate \
  --library "$BINDGEN_INPUT_LIB" \
  --crate downloader_ffi \
  --language swift \
  --metadata-no-deps \
  --no-format \
  --out-dir "$BINDGEN_OUT"

# Sync generated Swift source(s) cleanly without leaving stale files behind.
find "$SWIFT_SOURCES_DIR" -maxdepth 1 -type f -name '*.swift' -delete
cp "$BINDGEN_OUT"/*.swift "$SWIFT_SOURCES_DIR/"

# Assemble C header + module.modulemap for XCFramework consumption.
HEADER_FILE="$BINDGEN_OUT/DownloaderCoreFFI.h"
MODULEMAP_FILE="$BINDGEN_OUT/DownloaderCoreFFI.modulemap"

if [[ ! -f "$HEADER_FILE" ]]; then
  echo "Error: expected generated header $HEADER_FILE not found" >&2
  exit 1
fi
if [[ ! -f "$MODULEMAP_FILE" ]]; then
  echo "Error: expected generated modulemap $MODULEMAP_FILE not found" >&2
  exit 1
fi

cp "$HEADER_FILE" "$HEADERS_DIR/DownloaderCoreFFI.h"
cp "$MODULEMAP_FILE" "$HEADERS_DIR/module.modulemap"

echo "==> Creating XCFramework at $XCFRAMEWORK_OUT..."
rm -rf "$XCFRAMEWORK_OUT"
xcodebuild -create-xcframework \
  -library "$STATIC_LIB" \
  -headers "$HEADERS_DIR" \
  -output "$XCFRAMEWORK_OUT"

popd >/dev/null

echo "==> Done!"
echo "    Swift bindings: $SWIFT_SOURCES_DIR"
echo "    XCFramework:    $XCFRAMEWORK_OUT"
lipo -info "$STATIC_LIB" || true
