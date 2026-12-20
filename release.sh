#!/bin/bash
# Prepare a release locally: bump the version everywhere, verify, commit, tag.
# Publishing is done by GitHub Actions when the tag is pushed (see docs/RELEASING.md).
#
#   ./release.sh 1.2.3            explicit version
#   ./release.sh patch|minor|major
#
# This script never deletes or overwrites an existing tag and never pushes.
set -euo pipefail

RED='\033[0;31m'; GREEN='\033[0;32m'; NC='\033[0m'
die() { echo -e "${RED}Error: $*${NC}" >&2; exit 1; }
step() { echo -e "${GREEN}→ $*${NC}"; }

[ $# -eq 1 ] || die "usage: ./release.sh <x.y.z|patch|minor|major>"

branch=$(git rev-parse --abbrev-ref HEAD)
case "$branch" in
  main|release/*) ;;
  *) die "releases are cut from 'main' or a 'release/*' branch (currently on '$branch')" ;;
esac
git diff --quiet && git diff --cached --quiet || die "working tree has uncommitted changes"

version=$(node scripts/set-version.mjs "$1")
tag="v${version}"

if git rev-parse -q --verify "refs/tags/${tag}" >/dev/null; then
  git checkout -- . && die "tag ${tag} already exists locally; refusing to reuse a version"
fi
if git ls-remote --exit-code --tags origin "refs/tags/${tag}" >/dev/null 2>&1; then
  git checkout -- . && die "tag ${tag} already exists on origin; refusing to reuse a version"
fi

step "Refreshing Cargo.lock"
cargo update --manifest-path src-tauri/Cargo.toml -p rew13 --offline >/dev/null 2>&1 \
  || cargo check --manifest-path src-tauri/Cargo.toml >/dev/null

step "Verifying version consistency"
node scripts/check-version.mjs

step "Running tests"
npm test

step "Committing and tagging ${tag}"
git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
git commit -m "chore(release): ${tag}"
git tag -a "${tag}" -m "13rew ${tag}"

echo
echo "Done. Review, then publish with:"
echo "  git push origin ${branch} && git push origin ${tag}"
