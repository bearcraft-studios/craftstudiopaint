#!/usr/bin/env bash
# The names the Release workflow (.github/workflows/release.yml) gives a test build, appended to
# the file named (the job's $GITHUB_OUTPUT) as key=value lines:
#
#   stem=      the files' stem: craftstudiopaint-test-<commit date>-<commit>
#   version=   the desktop packages' version: <version>-test.<commit time, UTC, YYYYMMDDHHMM>, so
#              each test build's installer (.msi) and .deb replace the one before
#
# <version> is craftstudiopaint.version in android/gradle.properties, the one place the version
# comes from (the Android app's version name, the desktop app's, the Mac app's).
#
# Usage: packaging/build-name.sh <file>   (GITHUB_SHA as a workflow run has it, else HEAD)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:?usage: build-name.sh <file to append the names to>}"

version="$(sed -n 's/^craftstudiopaint\.version=//p' "$ROOT/android/gradle.properties" | tr -d '\r' | head -n 1)"
SEMVER='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'
if ! printf '%s' "$version" | grep -Eq "$SEMVER"; then
  echo "::error::android/gradle.properties says craftstudiopaint.version=$version, not a version like 1.2.3 or 1.2.3-beta"
  exit 1
fi
commit="${GITHUB_SHA:-$(git -C "$ROOT" rev-parse HEAD)}"
{
  echo "stem=craftstudiopaint-test-$(git -C "$ROOT" log -1 --format=%cs "$commit")-${commit::7}"
  echo "version=$version-test.$(TZ=UTC git -C "$ROOT" log -1 --date=format-local:%Y%m%d%H%M --format=%cd "$commit")"
} >>"$OUT"
echo "Craft Studio Paint $version: test build of ${commit::7}"
