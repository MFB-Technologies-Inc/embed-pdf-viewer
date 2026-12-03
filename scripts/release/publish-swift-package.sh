#!/usr/bin/env bash
# Run from the monorepo checkout to export its consumer Swift package.
# Usage: publish-swift-package.sh <version> <read-url> <push-url|--preview>
# DRY_RUN=true downgrades tag conflicts to warnings in the preview.
set -euo pipefail

fail() { echo "::error::$*" >&2; exit 1; }

tag_conflict() {
  local reason=$1
  if [[ -z "$push_url" && "${DRY_RUN:-false}" == true ]]; then
    echo "::warning::Swift tag $version already exists with $reason. Skip $version."
    exit 0
  fi
  fail "Swift tag $version already exists with $reason"
}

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
package_paths=(Package.swift LICENSE NOTICE)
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
    tag_conflict "different package content"
  git diff --cached --quiet "$tag_ref" -- RELEASE_NOTES.md ||
    tag_conflict "different release notes"
  echo "Swift package $version is already published."
  exit 0
fi

expected_main=
if git show-ref --verify --quiet "$main_ref"; then
  if git diff --cached --quiet "$main_ref" -- "${package_paths[@]}"; then
    echo "Swift package is unchanged. Skip $version."
    exit 0
  fi

  # Seed the index from main, then replace only the paths owned by the export.
  # Reuse the staged blobs so destination attributes cannot transform them.
  expected_main=$(git rev-parse "$main_ref")
  git ls-files --stage -z > .git/swift-export
  git update-ref refs/heads/main "$expected_main"
  git read-tree "$main_ref"
  git rm -rq --cached --ignore-unmatch -- "${package_paths[@]}" RELEASE_NOTES.md
  git update-index -z --index-info < .git/swift-export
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
# Reject resets and deletions since the fetch as well as new commits.
git push --atomic --force-with-lease="refs/heads/main:$expected_main" \
  "$push_url" refs/heads/main "$tag_ref"
