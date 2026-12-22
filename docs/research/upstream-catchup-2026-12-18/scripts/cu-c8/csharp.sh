#!/usr/bin/env bash
# CU-C8 (2026-12-18): the C# bindings build: release cdylib, generate-bindings.sh, dotnet build of EmbedPDF.Viewer. Sources env.sh as /tmp/cu-c8-env.sh.
source /tmp/cu-c8-env.sh
OUT=/tmp/cu-c8/csharp; mkdir -p $OUT; : > $OUT/all
cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib > $OUT/cdylib.log 2>&1; echo "cdylib exit=$?" >> $OUT/all
bash platforms/dotnet/generate-bindings.sh > $OUT/generate.log 2>&1; echo "generate exit=$?" >> $OUT/all; tail -2 $OUT/generate.log >> $OUT/all
dotnet build platforms/dotnet/EmbedPDF.Viewer/EmbedPDF.Viewer.csproj -f net10.0 > $OUT/build.log 2>&1; echo "dotnet build exit=$?" >> $OUT/all
grep -E "error CS|Warning\(s\)|Error\(s\)" $OUT/build.log | sort -u >> $OUT/all
echo CSHARP DONE >> $OUT/all
