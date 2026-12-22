#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/tools.sh, unchanged but for this line.
# 2026-12-14 (CU-C8). usage: tools.sh   in the dev container. What kotlin.sh's `context` row
# (platforms/android/test-command-context.sh) needs and the image lacks, in /workspaces/tools:
# kotlinc 2.2.21 (the release zip), JNA 5.19.1 from Maven Central, and the coroutines 1.10.2 jar
# the Android SDK's command-line tools carry. Each download's SHA-256 is printed for the record.
set -euo pipefail
T=/workspaces/tools; mkdir -p "$T/jars"; cd "$T"
if [[ ! -x kotlinc/bin/kotlinc ]]; then
  curl -fsSL -o kotlin-compiler-2.2.21.zip https://github.com/JetBrains/kotlin/releases/download/v2.2.21/kotlin-compiler-2.2.21.zip
  sha256sum kotlin-compiler-2.2.21.zip
  unzip -q kotlin-compiler-2.2.21.zip && rm kotlin-compiler-2.2.21.zip
fi
[[ -f jars/jna-5.19.1.jar ]] || curl -fsSL -o jars/jna-5.19.1.jar https://repo1.maven.org/maven2/net/java/dev/jna/jna/5.19.1/jna-5.19.1.jar
sha256sum jars/jna-5.19.1.jar
cp -n /opt/android-sdk/cmdline-tools/latest/lib/external/org/jetbrains/kotlinx/kotlinx-coroutines-core-jvm/1.10.2/kotlinx-coroutines-core-jvm-1.10.2.jar jars/
sha256sum jars/kotlinx-coroutines-core-jvm-1.10.2.jar
kotlinc/bin/kotlinc -version 2>&1 | tail -1
