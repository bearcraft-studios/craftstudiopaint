#!/usr/bin/env bash
# Checks packaging/build-name.sh: the names of a test release, a release, a nightly and a test
# build, and the tags it refuses. Run it from anywhere in a checkout: bash packaging/release-test.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
v="$(sed -n 's/^craftstudiopaint\.version=//p' "$HERE/../android/gradle.properties" | tr -d '\r' | head -n 1)"
out="$(mktemp)"
trap 'rm -f "$out"' EXIT
failed=0

# names <ref type> <ref name>: runs the script, its names in $out
names() {
  : >"$out"
  GITHUB_REF_TYPE="$1" GITHUB_REF_NAME="$2" GITHUB_SHA="" "$BASH" "$HERE/build-name.sh" "$out" >/dev/null
}
# has <what> <key=value>...: the last run wrote each of these lines
has() {
  local what="$1" line
  shift
  for line in "$@"; do
    grep -qxF -- "$line" "$out" || { echo "FAIL $what: no $line in: $(tr '\n' ' ' <"$out")"; failed=1; }
  done
}

for r in 1 12; do
  names tag "test-release-$r" || { echo "FAIL test release $r: refused"; failed=1; }
  has "test release $r" "stem=craftstudiopaint-test-release-$r" "version=$v-test.release.$r" \
    "app_version=$v, test release $r" "build=$r" "title=Test release #$r" "nightly=false"
done
names tag "v$v" || { echo "FAIL release: refused"; failed=1; }
has release "stem=craftstudiopaint-$v" "version=$v" "app_version=$v" "build=99" "title=v$v" "nightly=false"
n="$v-nightly.20261222.1"
names tag "v$n" || { echo "FAIL nightly: refused"; failed=1; }
has nightly "stem=craftstudiopaint-$n" "version=$n" "app_version=$n" "build=99" "title=Craft Studio Paint v$n (nightly)" "nightly=true"
# no tag: a run by hand
names branch main || { echo "FAIL test build: refused"; failed=1; }
has "test build" "app_version=$v" "build=0" "nightly=false"
grep -q '^stem=craftstudiopaint-test-20' "$out" && grep -q "^version=$v-test\.[0-9]\{12\}\$" "$out" ||
  { echo "FAIL test build: $(tr '\n' ' ' <"$out")"; failed=1; }
for t in "test-release-0" "test-release-01" "test-release-99" "test-release-" "test-release-1a" "test-release" "release-1" \
  "$v" "v$v.1" "v${v}x" "v$v-test.1" "v$v-nightly" "v$v-nightly.20261222" "v$v-nightly.20261322.1" \
  "v$v-nightly.20261222.0" "v9.9.9" "vv$v" ""; do
  if names tag "$t" || [ -s "$out" ]; then echo "FAIL tag '$t': taken"; failed=1; fi
done
[ "$failed" = 0 ] && echo "release names: all pass"
exit "$failed"
