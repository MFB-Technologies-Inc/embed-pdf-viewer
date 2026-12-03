#!/usr/bin/env bash
# Builds the DocFX site for the EmbedPDF .NET packages into
# platforms/dotnet/docs/_site, with every DocFX warning (an unresolved
# xref, a missing file) failing the run.
#
# Before DocFX it builds samples/EmbedPDF.Docs.Samples, so a snippet that no
# longer compiles fails the docs build, and runs check-regions.py (its own
# self-test first), because DocFX renders an include of a missing #region as
# an empty block with no warning.
#
# Usage: platforms/dotnet/docs/build.sh [extra docfx arguments]
#
# Run platforms/dotnet/generate-bindings.sh first: DocFX loads the
# EmbedPDF.Viewer project, which compiles the generated bindings.
set -euo pipefail

DOTNET_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ ! -f "$DOTNET_DIR/EmbedPDF.Viewer/Generated/epdf_viewer_host.cs" ]]; then
  echo "generated bindings are missing; run platforms/dotnet/generate-bindings.sh first" >&2
  exit 66
fi

cd "$DOTNET_DIR"
# The tool manifest is platforms/dotnet/.config/dotnet-tools.json.
dotnet tool restore
dotnet restore EmbedPDF.sln
dotnet build samples/EmbedPDF.Docs.Samples/EmbedPDF.Docs.Samples.csproj --no-restore
python3 -I docs/check-regions.py --self-test
python3 -I docs/check-regions.py docs
python3 -I docs/check-quick-start.py
rm -rf docs/api docs/_site
dotnet docfx docs/docfx.json --warningsAsErrors "$@"
