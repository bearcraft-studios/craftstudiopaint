#!/usr/bin/env bash
# Packages the desktop app for macOS into $DIST (default dist/):
#
#   <name>-macos-universal.dmg   Craft Studio Paint.app for Apple silicon and Intel Macs (macOS 11+),
#                                beside a link to Applications to drag it onto
#
# Usage: packaging/macos/package.sh [--skip-build]
#
# NAME is the file's stem (default craftstudiopaint-<version>); VERSION the build's (default
# craftstudiopaint.version in android/gradle.properties). The app's own version is its numbers
# alone (a pre-release's suffix left out, as the MSI's), its build number BUILD (default the
# commits counted). Runs on a Mac with Xcode's command line tools (lipo, codesign, hdiutil) and
# Rust with the aarch64-apple-darwin and x86_64-apple-darwin targets. The icon is
# assets/icons/app/craftstudiopaint.icns (drawn by tools/icons/app_icon.py).
#
# Signing: ad hoc by default, which a Mac runs once the user allows it (System Settings › Privacy &
# Security › Open Anyway). APPLE_SIGN_IDENTITY names a "Developer ID Application" identity in the
# keychain to sign with instead (signing.sh --setup sets it on CI); with APPLE_API_KEY_PATH (an App
# Store Connect API key, .p8), APPLE_API_KEY_ID and APPLE_API_ISSUER_ID as well, the DMG is
# notarized and its ticket stapled.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/packaging/macos"
SKIP_BUILD=0
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    -h | --help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
VERSION="${VERSION:-$(sed -n 's/^craftstudiopaint\.version=//p' "$ROOT/android/gradle.properties" | tr -d '\r')}"
[ -n "$VERSION" ] || { echo "no version: set VERSION or craftstudiopaint.version in android/gradle.properties" >&2; exit 2; }
NAME="${NAME:-craftstudiopaint-$VERSION}"
# the bundle's own version is numbers only
SHORT="${VERSION%%-*}"
BUILD="${BUILD:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo "$SHORT")}"
DIST="$(mkdir -p "${DIST:-$ROOT/dist}" && cd "${DIST:-$ROOT/dist}" && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
TARGETS="aarch64-apple-darwin x86_64-apple-darwin"
DMG="$DIST/$NAME-macos-universal.dmg"
echo "==> Craft Studio Paint $VERSION ($SHORT, build $BUILD) for macOS, universal: $DMG"

# the oldest macOS the app runs on, as Info.plist says
export MACOSX_DEPLOYMENT_TARGET=11.0
if [ "$SKIP_BUILD" = 0 ]; then
  for target in $TARGETS; do
    (cd "$ROOT" && cargo build --release --locked -p craftstudiopaint-desktop --target "$target")
  done
fi

# ---- Craft Studio Paint.app ------------------------------------------------------------------------
WORK="$TARGET_DIR/macos-package"
APP="$WORK/Craft Studio Paint.app"
RES="$APP/Contents/Resources"
rm -rf "$WORK"
mkdir -p "$APP/Contents/MacOS" "$RES"
slices=()
for target in $TARGETS; do slices+=("$TARGET_DIR/$target/release/craftstudiopaint"); done
# one binary for both kinds of Mac
lipo -create -output "$APP/Contents/MacOS/craftstudiopaint" "${slices[@]}"
strip -x "$APP/Contents/MacOS/craftstudiopaint"
lipo -info "$APP/Contents/MacOS/craftstudiopaint"
sed -e "s|@VERSION@|$SHORT|g" -e "s|@BUILD@|$BUILD|g" "$HERE/Info.plist" >"$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
printf 'APPL????' >"$APP/Contents/PkgInfo"
cp "$ROOT/assets/icons/app/craftstudiopaint.icns" "$RES/craftstudiopaint.icns"
# the licences, the notice, the attribution, the font's licence and each icon set's licence (as
# LICENSE-<set>.txt)
for f in LICENSE-MIT LICENSE-APACHE NOTICE ATTRIBUTION.md assets/fonts/Inter-OFL.txt; do
  cp "$ROOT/$f" "$RES/$(basename "$f")"
done
for d in "$ROOT"/assets/icons/third_party/*/; do cp "${d}LICENSE" "$RES/LICENSE-$(basename "$d").txt"; done

# ---- signing -------------------------------------------------------------------------------------
if [ -n "${APPLE_SIGN_IDENTITY:-}" ]; then
  # the hardened runtime and a timestamp, as notarization wants
  codesign --force --options runtime --timestamp --sign "$APPLE_SIGN_IDENTITY" "$APP"
else
  # ad hoc: an Apple silicon Mac runs nothing unsigned
  codesign --force --sign - "$APP"
fi
codesign --verify --strict --verbose=2 "$APP"

# ---- .dmg ----------------------------------------------------------------------------------------
STAGE="$WORK/dmg"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/Craft Studio Paint.app"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
# hdiutil's own guess at the image's size can fall short of a large app (no space left on the
# device while copying), so it is given one: the stage's size and a fifth more, plus 20 MB
STAGE_MB=$(du -sm "$STAGE" | cut -f1)
DMG_MB=$((STAGE_MB + STAGE_MB / 5 + 20))
# hdiutil now and then finds its disk busy: tried again
for try in 1 2 3; do
  if hdiutil create -size "${DMG_MB}m" -volname "Craft Studio Paint" -srcfolder "$STAGE" -ov -format UDZO "$DMG"; then break; fi
  [ "$try" = 3 ] && { echo "error: hdiutil failed" >&2; exit 1; }
  sleep 5
done
if [ -n "${APPLE_SIGN_IDENTITY:-}" ]; then
  codesign --force --timestamp --sign "$APPLE_SIGN_IDENTITY" "$DMG"
fi

# ---- notarization --------------------------------------------------------------------------------
if [ -n "${APPLE_SIGN_IDENTITY:-}" ] && [ -n "${APPLE_API_KEY_PATH:-}" ]; then
  : "${APPLE_API_KEY_ID:?set APPLE_API_KEY_ID with APPLE_API_KEY_PATH}"
  : "${APPLE_API_ISSUER_ID:?set APPLE_API_ISSUER_ID with APPLE_API_KEY_PATH}"
  xcrun notarytool submit "$DMG" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" \
    --issuer "$APPLE_API_ISSUER_ID" --wait
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$DMG"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
fi

echo "wrote $DMG"
echo "==> done"
ls -l "$DIST"
