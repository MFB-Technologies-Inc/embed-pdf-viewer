# CU-C1: runtime fork merge and PDFium libraries

The runtime fork branch `catchup/2026-12-07-runtime` merges upstream runtime `d70edea37` into
`b1b66a3f9` with no conflicts, to tree `61dfe800f`, the tree the plan's probe predicted (merge commit
`756731b45`). One fix commit sits on top: `15ef16e5f`, a fork patch without which no `ios-*` target
gets past `gn gen` after S21 (CU-C1-D8). The branch is local in `~/repos/embed-pdf-runtime`
and in the container's `/workspaces/runtime`, and is not pushed.

No export is added or removed: the linux-arm64 and wasm32-eh diffs are both empty, and the
android-arm64 and ios-arm64 smoke builds export the same 605 `EPDF` and 433 `FPDF` names as the
wasm32-eh build. All four libraries build. linux-arm64 and wasm32-eh load and answer in the
`pdfium-sys` probe. Upstream's `wasm-no-web-crypto.test.mjs` passes against the wasm32-eh build (1
pass, 0 fail, 0 skipped) and fails against the `b1b66a3f9` build, as it should. Decisions are in
[`../decisions/CU-C1.md`](../decisions/CU-C1.md); CU-C0 is in [`CU-C0.md`](CU-C0.md).

## Commits

| Repository | Branch | Commit | Summary |
|---|---|---|---|
| runtime fork | `catchup/2026-12-07-runtime` | `756731b45` | Merge embedpdf/runtime d70edea37 into research/multi-platform-rust-core |
| runtime fork | `catchup/2026-12-07-runtime` | `15ef16e5f` | Drop framework_dirs from the iOS swift tool |
| viewer | `research/catchup-2026-12-07-plugins` | the commit that adds this file | CU-C0 and CU-C1 records and scripts |

## Runtime merge

`git -c core.commitGraph=false merge-tree --write-tree b1b66a3f9 d70edea37` and `git commit-tree`
with both parents, on the host (CU-C1-D1). Upstream brought 22 commits since `42f70f654` (18
non-merge, 4 merges, 3 on the first-parent line): runtime#140, #141 and #142. The plan's 21 was off
by one. They touch 35 files, 1,268 insertions and 945 deletions, and two of them are also fork files:
`core/fxcrt/epdf_secure_random.cpp` and `docs/embedpdf/fork-ledger.md`. Both merged cleanly.
`scripts/runtime-verify.sh` confirms both parents are ancestors of the merge.

The fork delta is 27 files, 1,305 insertions and 112 deletions, both before (`42f70f654..b1b66a3f9`)
and after (`d70edea37..756731b45`). The script reports the two diffs as different, but the only
difference is one context line in the `epdf_secure_random.cpp` hunk: upstream replaced
`#include <unistd.h>` with `#include <emscripten/em_js.h>` beside the fork's line. The fork's change
is still its two `|| BUILDFLAG(IS_ANDROID)` additions, now next to upstream's new `EM_JS` function
`EPDF_FillFromHostCrypto` (Android keeps `arc4random_buf`, wasm uses the host's
`crypto.getRandomValues`). A second file, `docs/embedpdf/fork-ledger.md`, also shows new blob ids
(`ec965b8ea` to `37d825e1e` before, `3b7b06e7e` to `08d329e9f` after), but only because upstream
edited the ledger outside the fork's hunks: the fork's two hunks change the same lines in both
diffs. `check-fork-tags.py --base d70edea37…` exits 0 and reports the same 2 untagged blocks as 2026-12-01, now at lines 16 and 61 of that file because upstream's insertions
moved the second one. The fork's `tests/emsdk-version.test.sh` and `tests/target-args.test.sh` pass,
at `756731b45` with the same log hashes as 2026-12-01 (`4e11ce45`, `d485a117`), and pass again at
`15ef16e5f`.

The header scan finds 637 `EPDF` and 477 `FPDF` names at all four commits, and `public-protos.py`
finds 1,083 prototypes before and after with none added, removed or changed. The only `public/`
change is the comment on `EPDFSig_SaveCandidateToOwnedBuffer` in `public/epdf_signature.h`, as the
plan says.

### The iOS fix

The first ios-arm64 build stopped in `gn gen`:

```
ERROR at //build/toolchain/apple/toolchain.gni:928:21: Pattern not valid here.
          command = "$_env_vars $python_path $_tool $_swiftc_args"
You used the pattern {{framework_dirs}} which is not valid
for this variable.
```

S21 rolls Chromium's `build` to `25b83e4e2`, whose `swift` tool passes `{{framework_dirs}}`, while
`DEPS` keeps gn at `98f6dd2be85d` (2612), which rejects the pattern on that tool. Only toolchains with
`current_os == "ios"` define a `swift` tool, so no upstream target meets it. This is not one of the
risks the plan named (brotli's headers, the mac and musl `build.patch`): neither reaches `ios-*` or
`android-*`, which apply neither patch. `15ef16e5f` adds `patches/embedpdf-runtime/apple/build.patch`
(drop the pattern from `_swiftc_args`, with a comment), applies it to `build/` for `ios-*` in
`scripts/embedpdf-runtime/apply-patches.sh` and reverses it in `unapply-patches.sh`. A `gn gen` with
the edit made by hand succeeded (711 targets) before the patch was written; the rebuild then
compiled all 1,286 steps.

### Export diff

| Library | Old | New | `EPDF` | `FPDF` | Added | Removed |
|---|---|---|---|---|---|---|
| linux-arm64 `.so` | upstream release `42f70f654` | upstream release `d70edea37` | 605 to 605 | 433 to 433 | none | none |
| wasm32-eh `.a` | fork build `b1b66a3f9` | fork build `756731b45` | 605 to 605 | 433 to 433 | none | none |
| android-arm64 `.a`, against wasm32-eh `756731b45` | | fork build `756731b45` | 605 | 433 | none | none |
| ios-arm64 `.a`, against wasm32-eh `756731b45` | | fork build `15ef16e5f` | 605 | 433 | none | none |

## PDFium libraries

| Target | Source | Archive sha256 | Result |
|---|---|---|---|
| `linux-arm64` | upstream release `runtime-d70edea379fbd6e40cd4748d0ee7029e72bbe00e` (CU-C1-D3) | `2398efb8ac02a7d81f2f60c75af148af2377675c063c7b6e28d408b4ce394ba0`, the value upstream `00d5eaf190` pins | downloaded, hash matches |
| `wasm32-eh` | fork build of `756731b45`, emsdk 4.0.0 | `b2dbacf54e560da2126f5cd9e873a9d49b70031708fc159623f65261396a229a` | built first attempt: 72 s sync, 167 s compile |
| `android-arm64` | fork build of `756731b45`, smoke test | `44667dbea6b4e5c62ccef8437901fc824638ba6fd6f1cc7ed6ebf662c50cb1ba` | built first attempt, 212 s including the Android sync |
| `ios-arm64` | fork build of `15ef16e5f` on the Mac (Xcode 27.2), smoke test | `974947f7cac9407395779cc3e3073e2d665c8c8a192889cfa6eb836dc4ddfeca` | failed at `756731b45` in `gn gen`; built after `15ef16e5f` (99 s sync, 46 s compile) |
| `wasm32-eh`, previous | fork build of `b1b66a3f9`, emsdk 4.0.0 (CU-C1-D4) | `8a1e84d6d9c423ce12dfcf7a650c0032102f083dc34f13d066890035bbbadbeb` | built first attempt: 159 s sync, 168 s compile |
| `linux-arm64`, previous | upstream release `runtime-42f70f654…` | `90deed320e963acf644593b0806fb55089ec74dabace73233282b9b15afa1af8` | downloaded, hash matches 2026-12-01's |

The wasm32-eh pair was built in `embedpdf-runtime-build-c1207` (`debian:trixie`, linux/amd64) by
`scripts/build-wasm32-eh.sh`, android-arm64 in a throwaway linux/amd64 `debian:trixie` container by
`scripts/slices/slices-run.sh` (2026-12-01 CU-C7's, android-arm64 only), and ios-arm64 by
`scripts/ios-arm64-mac.sh` in a local clone of the host runtime repository. Each archive's
`BUILD-METADATA.json` names its full commit, and both wasm32-eh archives `emsdkVersion` `4.0.0`.
The ios-arm64 archive from the uncommitted fix (`3d4c508a…`, metadata `756731b45`) is kept in
`ios/try2-uncommitted/`; the one above was packaged again after the commit (ninja had 3 steps left).
Host copies, with `SHA256SUMS` and logs: `~/repos/embed-pdf-runtime-builds/c1207-756731b45/`
(wasm32-eh at the top, `android/`, `ios/artifacts/`). All three `SHA256SUMS` check out with
`shasum -a 256 -c`.

`/workspaces/wasm32-eh-pin.json` (copy in `scripts/wasm32-eh-pin.json`) points
`fetch-libpdfium.sh wasm32-eh` at the `756731b45` archive and `/workspaces/wasm32-eh-pin-b1b66a3f9.json`
at the previous one, for CU-C2's baseline worktree (CU-C1-D9).

### linux-arm64 and wasm32-eh load

The probe crate `scripts/cu-c1-probe/` is 2026-12-01's with a save block added (CU-C1-D5): two
`EPDF_SaveDocumentToOwnedBuffer` calls on the same document, both non-null, 633 bytes each, and
different.

| Library | How it ran | Result |
|---|---|---|
| linux-arm64 | native test binary; `ldd` resolves `libembedpdf.so` to `/workspaces/pdfium/lib/linux-arm64/lib/` | 1 passed |
| wasm32-eh | `pdfium-sys` built for `wasm32-unknown-emscripten`, probe linked with emcc 4.0.0 (`/opt/emsdk-eh`) against `libembedpdf.a` with `-fwasm-exceptions`, run under node | 1 passed |

`pdfium-sys`'s generated bindings have 1,071 functions for both targets, the 2026-12-01 count.
`pdfium-sys` itself still has 0 tests.

### No Web Crypto

`scripts/no-web-crypto.sh` runs upstream's `packages/engine/runtime/test/wasm-no-web-crypto.test.mjs`
in `/workspaces/wt/CU-C1-nocrypto`, a worktree detached at `00d5eaf190` (CU-C1-D6). It puts the
wasm32-eh archive in `packages/engine/runtime/build/libpdfium/wasm32-eh`, regenerates the function
table from its headers (1,071 functions, no diff against the committed
`src/core/pdf-functions.generated.ts`), links it with `build/compile.esm.sh` under
`PDF_RUNTIME_TARGET=wasm32-eh` and `EMCC_CFLAGS=-fwasm-exceptions` (emcc 4.0.0) into
`npm/wasm32/lib`, where `@embedpdf/engine-runtime-wasm32` resolves, and runs the package's own build.
The test file is not edited: its `../dist/index.node.js` import reaches that build, so the loader
path change is where the wasm comes from, not what the test imports. The two fixtures come from
`/workspaces/runtime/testing/resources` at `15ef16e5f`.

| Library | `embedpdf.wasm` sha256 | Result |
|---|---|---|
| wasm32-eh `756731b45` | `9a517409…`, the same in two runs | 1 pass, 0 fail, 0 skipped |
| wasm32-eh `b1b66a3f9`, negative control | `8fec0ced…` | 1 fail: "a plain save fails without Web Crypto", `true !== false` |

Before runtime#140 a plain save drew its `/ID` from `FX_Random` and succeeded with no
`globalThis.crypto`; now it fails as a save and the module goes on rendering, which is Review Focus
4 for the library. The Rust payload's own link (`scripts/publish-engine-payload.mjs`) is CU-C2's.

## Container

What CU-C0 and CU-C1 left in `embed-pdf-catchup1207` (volume `embedpdf-catchup1207` at `/workspaces`):

| Path | Contents |
|---|---|
| `/workspaces/embed-pdf-viewer` | Viewer clone (CU-C0), detached at `30d1e2535`; branches `catchup/upstream-00d5eaf190`, `research/catchup-2026-12-07-plan`, `research/multi-platform-rust-core-impl-plugins`, `research/catchup-2026-12-07-plugins` |
| `/workspaces/wt/CU-C2` | Worktree on `research/catchup-2026-12-07-plugins`, at the records commit. Not prepped: no `pnpm install`, no PDFium fetched into the checkout. |
| `/workspaces/wt/CU-C1-nocrypto` | Worktree detached at `00d5eaf190`, `@embedpdf/engine-runtime` and its dependencies installed and built over the wasm32-eh `756731b45` library |
| `/workspaces/wt/CU-C1-probe` | The probe crate |
| `/workspaces/runtime` | Runtime fork, blobless clone of `https://github.com/MFB-Technologies-Inc/embed-pdf-runtime.git` (remote `fork`), remote `upstream` (embedpdf/runtime) with tags `runtime-d70edea37…` and `runtime-42f70f654…`. Branch `catchup/2026-12-07-runtime` at `15ef16e5f` checked out. |
| `/workspaces/scripts/` | Every file of `scripts/` here |
| `/workspaces/bin/clang` | The clang shim (2026-12-01 `scripts/clang-shim.sh`). Keep `/workspaces/bin` first on `PATH` for any prep or runtime build. |
| `/workspaces/pdfium/archives/` | linux-arm64 `d70edea37` and `42f70f654` (upstream releases), wasm32-eh `756731b45` and `b1b66a3f9`, android-arm64 `756731b45`, ios-arm64 `15ef16e5f` |
| `/workspaces/pdfium/lib/{linux-arm64,wasm32-eh}`, `/workspaces/pdfium/prev/{linux-arm64,wasm32-eh}` | The new and previous pairs extracted. `PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib`. |
| `/workspaces/wasm32-eh-pin.json`, `/workspaces/wasm32-eh-pin-b1b66a3f9.json` | Pins for the two local wasm32-eh archives |
| `/workspaces/target` | The one `CARGO_TARGET_DIR` (2.9 GB): the CU-C0 workspace build, `pdfium-sys` and the probe |
| `/workspaces/logs/CU-C0/`, `/workspaces/logs/CU-C1/` | Logs |
| `/workspaces/bundles/` | `viewer-1207.bundle` (the CU-C0 clone source), `runtime-catchup-2026-12-07.bundle` (`756731b45` and `15ef16e5f`, 4,438 bytes), `catchup-2026-12-07-plugins-records.bundle` (this commit) |

## Evidence

Logs are in `/workspaces/logs/CU-C1/` in the container unless a host path is given. Hashes are
sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Ancestry, fork delta, Android branch, header exports, prototypes | `bash scripts/runtime-verify.sh` in `/workspaces/runtime` at `756731b45` | 0 | `CU-C1-runtime-verify.log` | `2b3387af` |
| emsdk pin test | `bash scripts/embedpdf-runtime/tests/emsdk-version.test.sh` | 0 | `CU-C1-emsdk-version.test.log` | `4e11ce45` |
| target args test | `bash scripts/embedpdf-runtime/tests/target-args.test.sh` | 0 | `CU-C1-target-args.test.log` | `d485a117` |
| Fork tag check | `python3 scripts/embedpdf-runtime/check-fork-tags.py --base d70edea37…` | 0 | `CU-C1-check-fork-tags.log` | `8a121dcf` |
| linux-arm64 export diff | `bash scripts/lib-exports.sh <42f70f654 .so> <d70edea37 .so>` | 0 | `CU-C1-exports-linux-arm64.log` | `4c9b10a6` |
| wasm32-eh export diff | `bash scripts/lib-exports.sh <b1b66a3f9 .a> <756731b45 .a>` | 0 | `CU-C1-exports-wasm32-eh.log` | `66461c2b` |
| android-arm64 exports | `bash scripts/lib-exports.sh <wasm32-eh 756731b45 .a> <android .a>` | 0 | `CU-C1-exports-android-arm64-vs-wasm32-eh.log` | `4f81bacb` |
| ios-arm64 exports | `bash scripts/lib-exports.sh <wasm32-eh 756731b45 .a> <ios .a>` | 0 | `CU-C1-exports-ios-arm64-vs-wasm32-eh.log` | `c8b9abfc` |
| wasm32-eh build, merge | `heavy-build.sh CU-C1-wasm32eh -- docker exec embedpdf-runtime-build-c1207 bash /work/in/build.sh` | 0 | host `wasm32-eh-run.out`, `logs/` | |
| wasm32-eh build, `b1b66a3f9` | the same with `BRANCH=b1b66a3f9… LOGDIR=/work/logs-b1b66a3f9` | 0 | host `wasm32-eh-run-b1b66a3f9.out`, `logs-b1b66a3f9/` | |
| android-arm64 build | `heavy-build.sh CU-C1-android -- bash slices-scripts/slices-run.sh` | 0 | host `android-logs/build-android-arm64.log` | `7c8a0c44` |
| ios-arm64 build, `756731b45` | `heavy-build.sh CU-C1-ios -- bash ios-arm64-mac.sh` | 1 | host `ios/logs/build-ios-arm64.try1.log` | `2f647dd2` |
| ios-arm64 build, `15ef16e5f` | the same | 0 | host `ios/logs/build-ios-arm64.log`, `build-ios-arm64.try2.log` | |
| `pdfium-sys` and probe, linux-arm64 | `bash scripts/pdfium-sys-check.sh /workspaces/wt/CU-C2 /workspaces/wt/CU-C1-probe` | 0 | `CU-C1-pdfium-sys-linux-arm64.log` | `2f25aeeb` |
| `pdfium-sys` and probe, wasm32-eh | `bash scripts/pdfium-sys-wasm32-eh-check.sh /workspaces/wt/CU-C2 /workspaces/wt/CU-C1-probe` | 0 | `CU-C1-pdfium-sys-wasm32-eh.log` | `a4faf5ef` |
| No Web Crypto, `756731b45` | `bash scripts/no-web-crypto.sh /workspaces/wt/CU-C1-nocrypto <756731b45 archive> /workspaces/runtime` | 0 | `CU-C1-no-web-crypto.log` | `6abfb850` |
| No Web Crypto, `b1b66a3f9` | the same with the `b1b66a3f9` archive | 1, as intended | `CU-C1-no-web-crypto-negative-b1b66a3f9.log` | `17c5c21d` |
| Host archives | `shasum -a 256 -c SHA256SUMS` in the three host folders | 0 | (output `OK` four times) | |

Host paths are under `~/repos/embed-pdf-runtime-builds/c1207-756731b45/`.

## Scripts

`scripts/` holds 2026-12-01's `lib-exports.sh`, `pdfium-sys-check.sh`, `pdfium-sys-wasm32-eh-check.sh`,
`env.sh` and `public-protos.py` with only a header line added; `runtime-verify.sh` and
`build-wasm32-eh.sh` with this run's commits, branch and tag; the probe with its save block;
`slices/` (2026-12-01 CU-C7's android scripts, android-arm64 only, this run's branch, folder and
volume); and three new files: `ios-arm64-mac.sh`, `no-web-crypto.sh` and the two pin files.

## Known gaps

The runtime branch is local only, so a `runtime-src` pin at `15ef16e5f` names a commit GitHub does not
have until the user allows the push (D-3). linux-arm64 comes from upstream's release, not the merge
(CU-C1-D3). The wasm32 (non-EH) library comes from upstream's release through the checkout's pin.
The android-arm64 and ios-arm64 archives are smoke builds: nobody linked or ran them, and no other
Android or Apple slice (android-x64, ios-sim-arm64, the darwin targets) was built. ios-sim-arm64
goes through the same `ios-*` patch case, so it should get past `gn gen` too, but that is untested.

## Cleanup

Removed: container `embedpdf-runtime-build-c1207` and volume `embedpdf-runtime-build-c1207-work`,
volume `cu-c1207-android`, after `docker ps -a --filter volume=` showed no other user and the host
copies passed `shasum -c`; the build input folder; the iOS build checkout (4.4 GB with its synced
dependencies) and its gclient state; the 317 MB viewer bundle in the session scratchpad. Kept: the
`debian:trixie` image and `~/repos/embed-pdf-runtime-builds/c1207-756731b45/` (42 MB).
No worktree was added to `~/repos/embed-pdf-runtime`; its checkout (`embedpdf/main`) was
not switched.
