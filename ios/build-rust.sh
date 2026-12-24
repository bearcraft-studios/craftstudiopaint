#!/usr/bin/env bash
# Builds the core (crates/core, with the feature that paints the interface) for the iPad's and
# iPhone's app as a static library, with its Swift bindings, the app's icon and the licences, into
# ios/Generated:
#
#   lib/<platform>/libcraftstudiopaint_core.a   the core for the devices (iphoneos) or the simulator
#                                               (iphonesimulator), always optimized (a debug engine
#                                               is too slow to paint with)
#   CraftStudioPaintCore.swift                  the bindings, compiled into the app
#   include/CraftStudioPaintCoreFFI.h           their C half, a module on the Swift import path
#   include/module.modulemap
#   Assets.xcassets                             the app icon (assets/icons/app/craftstudiopaint-ios.png)
#   Licences/                                   as every desktop build carries them
#
# Usage: ios/build-rust.sh [iphoneos | iphonesimulator]
#
# Xcode runs it before each build (PLATFORM_NAME says which); build-ipa.sh runs it before making
# the project. Needs Rust with the aarch64-apple-ios and aarch64-apple-ios-sim targets (on an Intel
# Mac x86_64-apple-ios for the simulator). The static
# library comes from the same crate as Android's .so (`cargo rustc --crate-type staticlib`), so its
# Cargo.toml is left as it is. CRAFTSTUDIOPAINT_APP_VERSION names the build in About and the log, as
# on the other platforms (default: craftstudiopaint.version in android/gradle.properties).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/ios/Generated"
PLATFORM="${1:-${PLATFORM_NAME:-iphoneos}}"
case "$PLATFORM" in
  iphoneos) TARGET=aarch64-apple-ios ;;
  # (the simulator runs programs of the Mac's own kind)
  iphonesimulator) if [ "$(uname -m)" = x86_64 ]; then TARGET=x86_64-apple-ios; else TARGET=aarch64-apple-ios-sim; fi ;;
  *) echo "unknown platform: $PLATFORM" >&2; exit 2 ;;
esac
# cargo as the user's shell has it; Xcode's settings are the app's, not those of cargo's host tools
# (an SDKROOT of the iPad's would have the build scripts linked for it), which link with the Mac's
export PATH="$HOME/.cargo/bin:$PATH"
unset SDKROOT
if [ -n "${DEVELOPER_SDK_DIR:-}" ]; then
  export LIBRARY_PATH="$DEVELOPER_SDK_DIR/MacOSX.sdk/usr/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
fi
export IPHONEOS_DEPLOYMENT_TARGET=17.0
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"

cd "$ROOT"
echo "==> the core for $PLATFORM ($TARGET)"
cargo rustc --locked --release --target "$TARGET" -p craftstudiopaint-core --features paint --lib --crate-type staticlib
mkdir -p "$OUT/lib/$PLATFORM" "$OUT/include"
cp "$TARGET_DIR/$TARGET/release/libcraftstudiopaint_core.a" "$OUT/lib/$PLATFORM/libcraftstudiopaint_core.a"

echo "==> its Swift bindings"
BINDINGS="$OUT/bindings"
rm -rf "$BINDINGS"
cargo run --quiet --locked -p craftstudiopaint-bindgen -- generate "$OUT/lib/$PLATFORM/libcraftstudiopaint_core.a" \
  --language swift --out-dir "$BINDINGS" --no-format
# written only when changed, so Xcode doesn't compile them again for nothing
update() { cmp -s "$1" "$2" || cp "$1" "$2"; }
update "$BINDINGS/CraftStudioPaintCore.swift" "$OUT/CraftStudioPaintCore.swift"
update "$BINDINGS/CraftStudioPaintCoreFFI.h" "$OUT/include/CraftStudioPaintCoreFFI.h"
update "$BINDINGS/CraftStudioPaintCoreFFI.modulemap" "$OUT/include/module.modulemap"
rm -rf "$BINDINGS"

echo "==> the app icon"
ASSETS="$OUT/Assets.xcassets"
mkdir -p "$ASSETS/AppIcon.appiconset" "$ASSETS/LaunchBackground.colorset"
printf '{"info":{"author":"xcode","version":1}}\n' >"$ASSETS/Contents.json"
cat >"$ASSETS/AppIcon.appiconset/Contents.json" <<'JSON'
{
  "images": [{ "filename": "AppIcon.png", "idiom": "universal", "platform": "ios", "size": "1024x1024" }],
  "info": { "author": "xcode", "version": 1 }
}
JSON
update "$ROOT/assets/icons/app/craftstudiopaint-ios.png" "$ASSETS/AppIcon.appiconset/AppIcon.png"
# black behind the app until it shows, as on the other tablets
cat >"$ASSETS/LaunchBackground.colorset/Contents.json" <<'JSON'
{
  "colors": [{
    "idiom": "universal",
    "color": { "color-space": "srgb", "components": { "red": "0", "green": "0", "blue": "0", "alpha": "1" } }
  }],
  "info": { "author": "xcode", "version": 1 }
}
JSON

echo "==> the licences"
rm -rf "$OUT/Licences"
mkdir -p "$OUT/Licences"
for f in LICENSE-MIT LICENSE-APACHE NOTICE ATTRIBUTION.md assets/fonts/Inter-OFL.txt; do
  cp "$ROOT/$f" "$OUT/Licences/$(basename "$f")"
done
for d in "$ROOT"/assets/icons/third_party/*/; do cp "${d}LICENSE" "$OUT/Licences/LICENSE-$(basename "$d").txt"; done
