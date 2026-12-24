#!/usr/bin/env bash
# Makes the iPad's and iPhone's app as an unsigned .ipa in $DIST (default dist/), on a Mac (CI: a
# macOS runner):
#
#   <name>-ios-unsigned.ipa   iPadOS and iOS 17 or newer; whoever installs it signs it with their
#                             own account (a sideloading app does both)
#
# Usage: ios/build-ipa.sh
#
# NAME is the file's stem (default craftstudiopaint-<version>); VERSION the build's (default
# craftstudiopaint.version in android/gradle.properties). The app's own version is its numbers
# alone, its build number BUILD (default the commits counted), as the Mac app's
# (packaging/macos/package.sh). Needs Xcode, XcodeGen (brew install xcodegen) and Rust with the
# aarch64-apple-ios target; no Apple account, as nothing is signed (CODE_SIGNING_ALLOWED=NO).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-$(sed -n 's/^craftstudiopaint\.version=//p' "$ROOT/android/gradle.properties" | tr -d '\r')}"
[ -n "$VERSION" ] || { echo "no version: set VERSION or craftstudiopaint.version in android/gradle.properties" >&2; exit 2; }
NAME="${NAME:-craftstudiopaint-$VERSION}"
SHORT="${VERSION%%-*}"
BUILD="${BUILD:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 1)}"
DIST="$(mkdir -p "${DIST:-$ROOT/dist}" && cd "${DIST:-$ROOT/dist}" && pwd)"
WORK="${CARGO_TARGET_DIR:-$ROOT/target}/ios-package"
IPA="$DIST/$NAME-ios-unsigned.ipa"
echo "==> Craft Studio Paint $VERSION ($SHORT, build $BUILD) for iPadOS and iOS, unsigned: $IPA"

# the core and its bindings first: the project lists the files they make
bash "$ROOT/ios/build-rust.sh" iphoneos
(cd "$ROOT/ios" && xcodegen generate --spec project.yml)

rm -rf "$WORK"
xcodebuild -project "$ROOT/ios/CraftStudioPaint.xcodeproj" -scheme CraftStudioPaint -configuration Release \
  -sdk iphoneos -destination 'generic/platform=iOS' -archivePath "$WORK/CraftStudioPaint.xcarchive" archive \
  CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY="" CORE_BUILT=YES \
  MARKETING_VERSION="$SHORT" CURRENT_PROJECT_VERSION="$BUILD"

APP="$WORK/CraftStudioPaint.xcarchive/Products/Applications/CraftStudioPaint.app"
[ -d "$APP" ] || { echo "error: the archive has no CraftStudioPaint.app" >&2; exit 1; }
# an .ipa is the app in a Payload folder, zipped
STAGE="$WORK/ipa"
mkdir -p "$STAGE/Payload"
ditto "$APP" "$STAGE/Payload/CraftStudioPaint.app"
# (to sign it one day: put a provisioning profile in the app here as embedded.mobileprovision, then
# codesign it with the entitlements that profile gives, and leave "-unsigned" out of its name)
rm -f "$IPA"
(cd "$STAGE" && zip -qry "$IPA" Payload)
echo "wrote $IPA"
ls -l "$DIST"
