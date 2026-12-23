#!/usr/bin/env bash
# The names the Release workflow (.github/workflows/release.yml) builds under, appended to the file
# named (the job's $GITHUB_OUTPUT) as key=value lines:
#
#   stem=         the files' stem: craftstudiopaint-test-release-<n>, craftstudiopaint-<version>,
#                 or for a test build craftstudiopaint-test-<commit date>-<commit>
#   version=      the desktop packages' version: <version>-test.release.<n>, a v tag's, or for a
#                 test build <version>-test.<commit time, UTC, YYYYMMDDHHMM>, so each build's
#                 installer (.msi) and .deb replace the one before
#   app_version=  what the builds carry (the Android version name, About and the log):
#                 "<version>, test release <n>", a v tag's, or <version> for a test build
#   build=        the last two digits of Android's version code before the ABI's (app/build.gradle.kts):
#                 <n> for a test release, 0 for a test build, else 99
#   title=        the GitHub release's title: "test release #<n>", the tag, or
#                 "Craft Studio Paint <tag> (nightly)"
#   nightly=      true for a nightly, else false
#
# <version> is craftstudiopaint.version in android/gradle.properties, the one place the version
# comes from. A test release is a pushed tag test-release-<n> (1 to 98). A real release is a pushed
# tag v<version>, which must name that version; a nightly is v<version>-nightly.<YYYYMMDD>.<n> (the
# day it is built and that day's build number), gradle.properties staying as it is. Any other tag
# refuses. A run by hand on a branch is a test build.
#
# Usage: packaging/build-name.sh <file>   (GITHUB_REF_TYPE, GITHUB_REF_NAME and GITHUB_SHA as a
# workflow run has them)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:?usage: build-name.sh <file to append the names to>}"
fail() {
  echo "::error::$1"
  exit 1
}

listed="$(sed -n 's/^craftstudiopaint\.version=//p' "$ROOT/android/gradle.properties" | tr -d '\r' | head -n 1)"
SEMVER='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'
printf '%s' "$listed" | grep -Eq "$SEMVER" ||
  fail "android/gradle.properties says craftstudiopaint.version=$listed, not a version like 1.2.3 or 1.2.3-beta"
# what a nightly's tag adds to v<version>
NIGHTLY='^-nightly\.[0-9]{4}(0[1-9]|1[0-2])(0[1-9]|[12][0-9]|3[01])\.[1-9][0-9]*$'

nightly=false build=99
TEST_RELEASE='^test-release-([1-9]|[1-8][0-9]|9[0-8])$'
tag=""
[ "${GITHUB_REF_TYPE:-}" != tag ] || tag="${GITHUB_REF_NAME:-}"
if [ "${GITHUB_REF_TYPE:-}" = tag ] && [[ "$tag" =~ $TEST_RELEASE ]]; then
  build="${BASH_REMATCH[1]}"
  version="$listed-test.release.$build" app_version="$listed, test release $build"
  stem="craftstudiopaint-$tag" title="test release #$build"
elif [ "${GITHUB_REF_TYPE:-}" = tag ]; then
  rest="${tag#v"$listed"}"
  [ "$rest" != "$tag" ] ||
    fail "the tag is '$tag': a test release is tagged test-release-<n> (1 to 98), a release v$listed (android/gradle.properties' version)"
  title="$tag"
  if [ -n "$rest" ]; then
    printf '%s' "$rest" | grep -Eq "$NIGHTLY" ||
      fail "the tag is $tag but the version is $listed: a release is tagged v$listed, a nightly v$listed-nightly.<YYYYMMDD>.<n>"
    title="Craft Studio Paint $tag (nightly)" nightly=true
  fi
  version="$listed$rest" app_version="$listed$rest" stem="craftstudiopaint-$listed$rest"
else
  commit="${GITHUB_SHA:-$(git -C "$ROOT" rev-parse HEAD)}"
  stem="craftstudiopaint-test-$(git -C "$ROOT" log -1 --format=%cs "$commit")-${commit::7}"
  version="$listed-test.$(TZ=UTC git -C "$ROOT" log -1 --date=format-local:%Y%m%d%H%M --format=%cd "$commit")"
  app_version="$listed" title="v$listed" build=0
fi
{
  echo "stem=$stem"
  echo "version=$version"
  echo "app_version=$app_version"
  echo "build=$build"
  echo "title=$title"
  echo "nightly=$nightly"
} >>"$OUT"
echo "Craft Studio Paint $app_version: $stem"
