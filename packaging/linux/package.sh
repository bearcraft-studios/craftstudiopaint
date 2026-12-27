#!/usr/bin/env bash
# Packages the desktop app for Linux into $DIST (default dist/), <arch> being this machine's:
#
#   <name>-linux-<arch>.AppImage   any distro with glibc as new as the build host's
#   <name>-linux-<arch>.deb        Debian, Ubuntu, Mint, Pop!_OS, ...
#   <name>-linux-<arch>.tar.gz     the plain tree (CraftStudioPaint/bin, CraftStudioPaint/share)
#
# Usage: packaging/linux/package.sh [--skip-build] [--formats "appimage deb tar"]
#
# NAME is the files' stem (default craftstudiopaint-<version>); VERSION the packages' version
# (default craftstudiopaint.version in android/gradle.properties). Needs cargo, nfpm for the .deb
# (https://nfpm.goreleaser.com) and appimagetool for the AppImage (downloaded into the target
# folder if missing). Build on an old distro (CI: Ubuntu 22.04) so the binary runs on newer ones.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/packaging/linux"
SKIP_BUILD=0
FORMATS="appimage deb tar"
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --formats) FORMATS="$2"; shift 2 ;;
    -h | --help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
VERSION="${VERSION:-$(sed -n 's/^craftstudiopaint\.version=//p' "$ROOT/android/gradle.properties" | tr -d '\r')}"
NAME="${NAME:-craftstudiopaint-$VERSION}"
DIST="$(mkdir -p "${DIST:-$ROOT/dist}" && cd "${DIST:-$ROOT/dist}" && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
ARCH="$(uname -m)"
case "$ARCH" in
  x86_64) DEB_ARCH=amd64 ;;
  aarch64 | arm64) ARCH=aarch64; DEB_ARCH=arm64 ;;
  *) echo "unsupported architecture $ARCH" >&2; exit 2 ;;
esac
BASENAME="$NAME-linux-$ARCH"
has() { case " $FORMATS " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }
echo "==> Craft Studio Paint $VERSION for Linux $ARCH ($FORMATS): $BASENAME"

if [ "$SKIP_BUILD" = 0 ]; then
  (cd "$ROOT" && cargo build --release --locked -p craftstudiopaint-desktop)
fi

# ---- the tree every format holds -----------------------------------------------------------------
WORK="$TARGET_DIR/linux-package"
STAGE="$WORK/root"
DOC="$STAGE/usr/share/doc/craftstudiopaint"
rm -rf "$WORK"
install -Dm755 "$TARGET_DIR/release/craftstudiopaint" "$STAGE/usr/bin/craftstudiopaint"
strip "$STAGE/usr/bin/craftstudiopaint" 2>/dev/null || true
install -Dm644 "$HERE/craftstudiopaint.desktop" "$STAGE/usr/share/applications/craftstudiopaint.desktop"
install -Dm644 "$HERE/craftstudiopaint-mime.xml" "$STAGE/usr/share/mime/packages/craftstudiopaint.xml"
# the app's icon at the sizes desktops look up (drawn by tools/icons/app_icon.py); an AppImage's
# .DirIcon is the 256 x 256 one
ICON="$STAGE/usr/share/icons/hicolor/256x256/apps/craftstudiopaint.png"
mkdir -p "$STAGE/usr/share/icons"
cp -R "$ROOT/assets/icons/app/hicolor" "$STAGE/usr/share/icons/"
[ -f "$ICON" ] || { echo "error: no app icon at $ICON: run tools/icons/app_icon.py" >&2; exit 1; }
# the licences, the notice, the attribution, the font's licence and each icon set's licence (as
# LICENSE-<set>.txt), in every format
for f in LICENSE-MIT LICENSE-APACHE NOTICE ATTRIBUTION.md assets/fonts/Inter-OFL.txt; do
  install -Dm644 "$ROOT/$f" "$DOC/$(basename "$f")"
done
for d in "$ROOT"/assets/icons/third_party/*/; do install -Dm644 "${d}LICENSE" "$DOC/LICENSE-$(basename "$d").txt"; done
if command -v desktop-file-validate >/dev/null; then
  desktop-file-validate "$STAGE/usr/share/applications/craftstudiopaint.desktop"
fi

# ---- .tar.gz -------------------------------------------------------------------------------------
if has tar; then
  mkdir -p "$WORK/tar"
  cp -R "$STAGE/usr" "$WORK/tar/CraftStudioPaint"
  tar -C "$WORK/tar" -czf "$DIST/$BASENAME.tar.gz" CraftStudioPaint
  echo "wrote $DIST/$BASENAME.tar.gz"
fi

# ---- .deb ----------------------------------------------------------------------------------------
if has deb; then
  command -v nfpm >/dev/null || { echo "error: nfpm not found (https://nfpm.goreleaser.com/install/)" >&2; exit 1; }
  export VERSION NFPM_ARCH="$DEB_ARCH"
  # nfpm expands variables in fields like `version`, but not in `contents[].src`
  sed "s|\${STAGE}|$STAGE|g" "$HERE/nfpm.yaml" >"$WORK/nfpm.yaml"
  (cd "$ROOT" && nfpm package -f "$WORK/nfpm.yaml" -p deb -t "$DIST/$BASENAME.deb")
fi

# ---- AppImage ------------------------------------------------------------------------------------
if has appimage; then
  APPDIR="$WORK/CraftStudioPaint.AppDir"
  cp -R "$STAGE" "$APPDIR"
  install -Dm755 "$HERE/AppRun" "$APPDIR/AppRun"
  cp "$HERE/craftstudiopaint.desktop" "$APPDIR/craftstudiopaint.desktop"
  cp "$ICON" "$APPDIR/craftstudiopaint.png"
  ln -s craftstudiopaint.png "$APPDIR/.DirIcon"
  TOOL="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
  if [ -z "$TOOL" ]; then
    TOOL="$TARGET_DIR/appimagetool-$ARCH.AppImage"
    if [ ! -x "$TOOL" ]; then
      curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
      chmod +x "$TOOL"
    fi
  fi
  # extracted and run, so it needs no FUSE (containers, CI)
  ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$APPDIR" "$DIST/$BASENAME.AppImage"
  echo "wrote $DIST/$BASENAME.AppImage"
fi

echo "==> done"
ls -l "$DIST"
