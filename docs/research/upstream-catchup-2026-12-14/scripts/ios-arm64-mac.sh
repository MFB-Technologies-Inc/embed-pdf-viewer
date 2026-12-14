#!/usr/bin/env bash
# CU-C1 (2026-12-14): 2026-12-07's with this run's branch, a git worktree of the host runtime repo in
# place of a clone (its checkout stays as it is), and the gn args the build resolved.
# CU-C1 (2026-12-07), new. Run on the Mac host (Xcode). Smoke build of the fork's ios-arm64 slice
# of catchup/2026-12-14-runtime: a worktree of the host runtime repo under
# $B/ios/runtime (sync-deps.sh writes .gclient one level up), ensure-deps for target_os ios,
# build-target.sh, package-target.sh. Not for release.
# Each step logs to ios/logs/<step>.log and appends rc/secs to ios/logs/status.
set -uo pipefail
BRANCH=${BRANCH:-catchup/2026-12-14-runtime}
B=${B:?set B to the build folder}
R=${EMBEDPDF_RUNTIME_REPO:?set EMBEDPDF_RUNTIME_REPO}
W=$B/ios; L=$W/logs; mkdir -p "$L" "$W/artifacts"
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
export PATH="$HOME/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0 PDF_RUNTIME_TARGET_OS_LIST=ios
cd "$W/runtime"
step sync scripts/embedpdf-runtime/ensure-deps.sh
step build-ios-arm64 scripts/embedpdf-runtime/build-target.sh ios-arm64
step gn-args-ios-arm64 bash -c "gn args out/embedpdf-runtime/ios-arm64 --list --short | grep -E '^(pdf_enable_rust_png|pdf_enable_rust_bmp|enable_rust|enable_rust_cxx|use_custom_libcxx|use_clang_modules|pdf_is_complete_lib|ios_deployment_target) '"
step package-ios-arm64 env PDF_RUNTIME_ARTIFACT_DIR="$W/artifacts" scripts/embedpdf-runtime/package-target.sh ios-arm64
(cd "$W/artifacts" && shasum -a 256 ./*.tar.gz | tee SHA256SUMS)
echo ALL DONE
