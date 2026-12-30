#!/usr/bin/env bash
# CU-R (2026-12-29): copied from ../../upstream-catchup-2026-12-18/scripts/apple-slice-mac.sh, with this run's branch.
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/ios-arm64-mac.sh, with the
# target as $1 (ios-arm64, ios-sim-arm64, darwin-static-arm64 or darwin-static-x64), this run's
# branch, one shared worktree and sync for every target, and the Rust and libpng checks of the
# container slices. Run on the Mac host (Xcode). Smoke build of the fork's Apple slices of
# $BRANCH: a worktree of the host runtime repo under $B/apple/runtime (sync-deps.sh writes .gclient
# one level up), ensure-deps for target_os ios and mac, build-target.sh, package-target.sh. Not for
# release. Each step logs to apple/logs/<step>.log and appends rc/secs to apple/logs/status.
# CU-C1 (2026-12-14): 2026-12-07's with this run's branch, a git worktree of the host runtime repo in
# place of a clone (its checkout stays as it is), and the gn args the build resolved.
set -uo pipefail
T=${1:?usage: apple-slice-mac.sh <target>}
BRANCH=${BRANCH:-catchup/2026-12-29-runtime}
B=${B:?set B to the build folder}
R=${EMBEDPDF_RUNTIME_REPO:?set EMBEDPDF_RUNTIME_REPO}
NM=${EMBEDPDF_NM:-$(xcrun --find llvm-nm 2>/dev/null || echo nm)}
W=$B/apple; L=$W/logs; mkdir -p "$L" "$W/artifacts"
step() {
  local name=$1; shift
  if grep -q "^$name rc=0" "$L/status" 2>/dev/null; then echo "skip $name"; return 0; fi
  local t0=$SECONDS
  "$@" > "$L/$name.log" 2>&1
  local rc=$?
  echo "$name rc=$rc secs=$((SECONDS - t0))" | tee -a "$L/status"
  [ $rc -eq 0 ] || exit $rc
}
step worktree bash -c "[ -e '$W/runtime/.git' ] || git -C '$R' worktree add --detach '$W/runtime' '$BRANCH'; git -C '$W/runtime' log --oneline -1"
export PATH="$HOME/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0 PDF_RUNTIME_TARGET_OS_LIST="ios mac"
cd "$W/runtime"
step sync scripts/embedpdf-runtime/ensure-deps.sh
step "build-$T" scripts/embedpdf-runtime/build-target.sh "$T"
step "gn-args-$T" bash -c "gn args out/embedpdf-runtime/$T --list --short | grep -E '^(pdf_enable_rust_png|pdf_enable_rust_bmp|pdf_enable_rust_jpeg|enable_rust|enable_rust_cxx|use_custom_libcxx|use_clang_modules|pdf_is_complete_lib|ios_deployment_target|mac_deployment_target) '"
step "checks-$T" bash -c "
  A=out/embedpdf-runtime/$T/obj/libembedpdf.a
  echo libpng_sources in .ninja_log: \$(grep -c libpng_sources out/embedpdf-runtime/$T/.ninja_log)
  echo defined png_: \$('$NM' --defined-only \$A 2>/dev/null | grep -cE ' _?png_')
  echo rust symbols: \$('$NM' \$A 2>/dev/null | grep -cE '__rust_|rust_begin_unwind|rust_eh_personality|_ZN3std|_ZN4core')
  echo __Cr symbols: \$('$NM' \$A 2>/dev/null | grep -c '__Cr')"
step "package-$T" env PDF_RUNTIME_ARTIFACT_DIR="$W/artifacts" scripts/embedpdf-runtime/package-target.sh "$T"
(cd "$W/artifacts" && shasum -a 256 ./*.tar.gz | tee SHA256SUMS)
echo ALL DONE
