#!/usr/bin/env bash
# Builds dist/DiskMark.app:
#   1. the Rust core as a static library (crates/diskmark-ffi),
#   2. the SwiftUI app (app/), linked against it,
#   3. the app bundle with Info.plist and a generated icon, ad-hoc signed.
#
# Usage: scripts/build-app.sh [--debug] [--universal] [--zip] [--dmg]
#   --debug      debug build (default: release)
#   --universal  Apple Silicon + Intel binary (needs: rustup target add x86_64-apple-darwin)
#   --zip        also write dist/DiskMark.zip and dist/DiskMark.zip.sha256
#   --dmg        also write dist/DiskMark.dmg and dist/DiskMark.dmg.sha256
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG="release"
UNIVERSAL=0
ZIP=0
DMG=0
for arg in "$@"; do
    case "$arg" in
        --debug) CONFIG="debug" ;;
        --universal) UNIVERSAL=1 ;;
        --zip) ZIP=1 ;;
        --dmg) DMG=1 ;;
        -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
        *) echo "error: unknown option $arg" >&2; exit 64 ;;
    esac
done

# Use rustup's cargo if it is installed but not on PATH (e.g. Homebrew rustup).
if ! command -v cargo >/dev/null 2>&1; then
    if command -v brew >/dev/null 2>&1 && [[ -x "$(brew --prefix rustup 2>/dev/null)/bin/cargo" ]]; then
        export PATH="$(brew --prefix rustup)/bin:$PATH"
    elif [[ -x "$HOME/.cargo/bin/cargo" ]]; then
        export PATH="$HOME/.cargo/bin:$PATH"
    elif [[ -x "$HOME/.rustup/toolchains/stable-$(uname -m | sed 's/arm64/aarch64/')-apple-darwin/bin/cargo" ]]; then
        export PATH="$HOME/.rustup/toolchains/stable-$(uname -m | sed 's/arm64/aarch64/')-apple-darwin/bin:$PATH"
    else
        echo "error: cargo not found. Install Rust from https://rustup.rs" >&2
        exit 1
    fi
fi

# Match the app's minimum macOS (Info.plist LSMinimumSystemVersion).
export MACOSX_DEPLOYMENT_TARGET=13.0

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
ARCH_LABEL="$([[ $UNIVERSAL == 1 ]] && echo universal || uname -m)"
echo "==> DiskMark $VERSION ($CONFIG, $ARCH_LABEL)"

CARGO_PROFILE=()
[[ "$CONFIG" == "release" ]] && CARGO_PROFILE=(--release)
SWIFT_ARCHS=()

echo "==> Building Rust core"
if [[ $UNIVERSAL == 1 ]]; then
    LIB_DIR="$ROOT/target/universal/$CONFIG"
    mkdir -p "$LIB_DIR"
    LIBS=()
    for triple in aarch64-apple-darwin x86_64-apple-darwin; do
        cargo build "${CARGO_PROFILE[@]}" -p diskmark-ffi --target "$triple" --manifest-path "$ROOT/Cargo.toml"
        LIBS+=("$ROOT/target/$triple/$CONFIG/libdiskmark_ffi.a")
    done
    lipo -create "${LIBS[@]}" -output "$LIB_DIR/libdiskmark_ffi.a"
    SWIFT_ARCHS=(--arch arm64 --arch x86_64)
else
    cargo build "${CARGO_PROFILE[@]}" -p diskmark-ffi --manifest-path "$ROOT/Cargo.toml"
    LIB_DIR="$ROOT/target/$CONFIG"
fi

echo "==> Building SwiftUI app"
SWIFT_ARGS=(--package-path "$ROOT/app" -c "$CONFIG" ${SWIFT_ARCHS[@]+"${SWIFT_ARCHS[@]}"})
swift build "${SWIFT_ARGS[@]}" -Xlinker "-L$LIB_DIR"
BIN_DIR="$(swift build "${SWIFT_ARGS[@]}" --show-bin-path)"

echo "==> Assembling bundle"
APP="$ROOT/dist/DiskMark.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN_DIR/DiskMark" "$APP/Contents/MacOS/DiskMark"
sed "s/__VERSION__/$VERSION/g" "$ROOT/app/Resources/Info.plist" > "$APP/Contents/Info.plist"
# Translations, when there are any (en is the source language).
for lproj in "$ROOT"/app/Resources/*.lproj; do
    if [[ -d "$lproj" ]]; then cp -R "$lproj" "$APP/Contents/Resources/"; fi
done

ICONSET="$ROOT/target/AppIcon.iconset"
rm -rf "$ICONSET"
swift "$ROOT/scripts/make-icon.swift" "$ICONSET"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

echo "==> Signing (ad hoc)"
codesign --force --sign - --timestamp=none "$APP"
echo "    architectures: $(lipo -archs "$APP/Contents/MacOS/DiskMark")"

if [[ $ZIP == 1 ]]; then
    echo "==> Compressing"
    ZIP_PATH="$ROOT/dist/DiskMark.zip"
    rm -f "$ZIP_PATH" "$ZIP_PATH.sha256"
    # ditto keeps the bundle's symlinks, permissions and signature intact.
    ditto -c -k --keepParent "$APP" "$ZIP_PATH"
    (cd "$ROOT/dist" && shasum -a 256 DiskMark.zip > DiskMark.zip.sha256)
    echo "    $(cat "$ZIP_PATH.sha256")"
fi

if [[ $DMG == 1 ]]; then
    echo "==> Making disk image"
    DMG_PATH="$ROOT/dist/DiskMark.dmg"
    STAGE="$(mktemp -d)"
    trap 'rm -rf "$STAGE"' EXIT
    rm -f "$DMG_PATH" "$DMG_PATH.sha256"
    # The app next to a link to /Applications, so it can be dragged across.
    ditto "$APP" "$STAGE/DiskMark.app"
    ln -s /Applications "$STAGE/Applications"
    VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
    hdiutil create -quiet -volname "DiskMark $VERSION" -srcfolder "$STAGE" \
        -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$DMG_PATH"
    (cd "$ROOT/dist" && shasum -a 256 DiskMark.dmg > DiskMark.dmg.sha256)
    echo "    $(cat "$DMG_PATH.sha256")"
fi

echo "==> Done: $APP"
