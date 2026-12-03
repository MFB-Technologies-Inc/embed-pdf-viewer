#!/usr/bin/env bash
# Run from the monorepo checkout to export its consumer Swift package.
# Usage: publish-swift-package.sh <version> <read-url> <push-url|--preview>
set -euo pipefail

fail() { echo "::error::$*" >&2; exit 1; }

version=$1
read_url=$2
push_url=$3
if [[ "$push_url" == --preview ]]; then
  push_url=
fi
[[ "$version" =~ ^0\.0\.0-swift\.(0|[1-9][0-9]*)$ ]] || fail "Invalid Swift release version: $version"

source_sha=$(git rev-parse HEAD)
apple_package=platforms/apple/EmbedPDF
source_dir="$apple_package/Sources"
package_paths=(Package.swift LICENSE)
for target in EmbedPDF EmbedPDFModels EmbedPDFUI; do
  package_paths+=("$source_dir/$target")
done
notes="docs/releases/$version.md"

distribution=$(mktemp -d)
trap 'rm -rf "$distribution"' EXIT
git archive "$source_sha" "${package_paths[@]}" "$apple_package/Snippets" | tar -xf - -C "$distribution"
mv "$distribution/$apple_package/Snippets" "$distribution/Snippets"
if [[ -z "$push_url" ]]; then
  # The release summary previews the engine pin before the train commits it.
  cp Package.swift "$distribution/"
fi
package_paths+=(LICENSING.md Snippets)
cat > "$distribution/LICENSING.md" <<'LICENSE'
# Licensing

The Swift package in this repository is licensed under the [Apache License 2.0](LICENSE).
LICENSE
if git cat-file -e "$source_sha:$notes" 2>/dev/null; then
  git show "$source_sha:$notes" > "$distribution/RELEASE_NOTES.md"
fi
if [[ -n "$push_url" && ! -s "$distribution/RELEASE_NOTES.md" ]]; then
  fail "Missing release notes: $notes"
fi
cd "$distribution"

git init -q -b main
git fetch -q "$read_url" 'refs/heads/*:refs/remotes/distribution/*' 'refs/tags/*:refs/tags/*'
git add --force -- .
tag_ref="refs/tags/$version"
main_ref=refs/remotes/distribution/main
if git show-ref --verify --quiet "$tag_ref"; then
  git diff --cached --quiet "$tag_ref" -- "${package_paths[@]}" ||
    fail "Swift tag $version already exists with different package content"
  echo "Swift package $version is already published."
  exit 0
fi

if git show-ref --verify --quiet "$main_ref"; then
  if git diff --cached --quiet "$main_ref" -- "${package_paths[@]}"; then
    echo "Swift package is unchanged. Skip $version."
    exit 0
  fi
  git update-ref refs/heads/main "$main_ref"
fi

if [[ -z "$push_url" ]]; then
  echo "Would publish Swift package $version from $source_sha."
  git diff --cached --stat
  exit 0
fi

git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit -qm "Release $version" -m "Source: $source_sha"
git tag "$version"
git push --atomic "$push_url" refs/heads/main "$tag_ref"
