#!/usr/bin/env bash
# A nightly's or a test release's notes, which the Release workflow (.github/workflows/release.yml) writes
# itself, with nothing added by hand: a line saying what such a build is and the commit it was made
# from, a line saying it is not stable, then a line linking to the commits since the release before
# it (the newest earlier tag, of any kind; the first of all links to every commit up to it).
#
# Usage: packaging/nightly-notes.sh <tag> [<commit>]   (prints the notes; the commit is the tag's
# when left out; GITHUB_SERVER_URL and GITHUB_REPOSITORY name the repository, as a workflow run
# has them. Needs the history and the tags: in CI checkout's fetch-depth 0.)
set -euo pipefail
tag="${1:?usage: nightly-notes.sh <tag> [<commit>]}"
commit="${2:-$tag}"
url="${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:?set GITHUB_REPOSITORY to owner/repo}"

# the nearest release tag the commit's history holds, other than this one
previous="$(git describe --tags --abbrev=0 --match 'v[0-9]*' --match 'test-release-[0-9]*' --exclude "$tag" "$commit" 2>/dev/null || true)"
full="$(git rev-parse "$commit^{commit}")"
case "$tag" in
  test-release-*) what="in-development builds, to test fixes and features before a first major release" kind="Test releases" ;;
  *) what="in-development builds between releases, to test fixes and features that might be implemented for major releases" kind="Nightly builds" ;;
esac
echo "These are $what; feedback is welcome. Source: [${full:0:7}]($url/commit/$full)"
echo
echo "$kind are (not stable)."
echo
if [ -n "$previous" ]; then
  echo "A full list of changes from the previous release ($previous) is available through the [Git commit log between the releases]($url/compare/$previous...$tag)."
else
  echo "A full list of changes is available through the [Git commit log]($url/commits/$tag)."
fi
