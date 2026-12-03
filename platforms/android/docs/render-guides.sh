#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 2 ]]; then
  echo "Usage: $0 <guide source directory> <site output directory>" >&2
  exit 64
fi

source_dir=$1
output_dir=$2
test -f "$source_dir/README.md"
mkdir -p "$output_dir"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

# Rewrite guide links in the Pandoc document tree so code samples and external URLs keep their text.
cat > "$scratch/guide-links.lua" <<'LUA'
function Link(link)
  local path, suffix = link.target:match("^([^?#]+)(.*)$")
  if path then
    path = path:gsub("^%./", "")
    if path:match("^[%w_-]+%.md$") then
      local page = path == "README.md" and "index.html" or path:gsub("%.md$", ".html")
      link.target = page .. suffix
      return link
    end
  end
end
LUA

cat > "$scratch/navigation.html" <<'HTML'
<nav aria-label="Android documentation">
  <a href="index.html">Android guides</a> · <a href="../">Kotlin API reference</a>
</nav>
HTML

for guide in "$source_dir"/*.md; do
  name=$(basename "$guide" .md)
  navigation=(--include-before-body="$scratch/navigation.html")
  if [[ "$name" == README ]]; then
    name=index
    navigation=()
  fi
  read -r title < "$guide"
  pandoc --from=gfm --to=html5 --standalone --metadata="pagetitle:${title#\# }" \
    --lua-filter="$scratch/guide-links.lua" "${navigation[@]}" \
    --output="$output_dir/$name.html" "$guide"
done
