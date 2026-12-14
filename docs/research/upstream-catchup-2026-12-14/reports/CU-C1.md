# CU-C1: runtime fork merge and PDFium libraries

The runtime fork branch `catchup/2026-12-14-runtime` merges upstream runtime `4e1acb1cf` into
`15ef16e5f` as merge commit `84c80b866`, with the six conflicts the plan's probe found and one it
didn't (CU-C1-D1). Fix commit `97f36fbb2` on top keeps the fork's release path working with static
mobile archives (CU-C1-D5). The branch tip is `97f36fbb2`. It is local in the container's `/workspaces/runtime` and in
`~/repos/embed-pdf-runtime`, and is not pushed.

No export is added or removed, and the one prototype that changed is the canonical export's: the
built headers of all four libraries declare `EPDFDoc_ExportDictCanonicalToOwnedBuffer` with six
parameters, `skip_metadata_strings` before `out_size`. All four libraries build: wasm32-eh,
linux-x64 and android-arm64 in a linux/amd64 container, ios-arm64 on the Mac. None uses Rust: every
build resolves `enable_rust`, `pdf_enable_rust_png` and `pdf_enable_rust_bmp` to `false` and
compiles libpng. `pdfium-sys` builds against linux-x64 and wasm32-eh, and the probe loads both,
calls the six-argument export on a layer and passes (1 passed, 0 failed each). Decisions are in
[`../decisions.md`](../decisions.md).

## Commits

| Repository | Branch | Commit | Summary |
|---|---|---|---|
| runtime fork | `catchup/2026-12-14-runtime` | `84c80b866` | Merge embedpdf/runtime 4e1acb1cf into research/multi-platform-rust-core |
| runtime fork | `catchup/2026-12-14-runtime` | `97f36fbb2` | Keep the release paths working with static mobile archives |
| viewer | `research/catchup-2026-12-14-plan` | `ef0365ce2b` | CU-C1 record and scripts |
| viewer | `research/catchup-2026-12-14-plan` | the commit that updates this file | CU-C1 fix round 1 record |

## Runtime merge

`git merge --no-ff upstream/4e1acb1cf8` on `15ef16e5f` in `/workspaces/runtime`. Upstream brought
86 commits since `d70edea37` (74 non-merge, 11 first-parent, as the plan says). The fork delta goes
from 28 files (1,331 insertions, 112 deletions) at `15ef16e5f` to 23 files (1,033 insertions, 53
deletions) at `84c80b866`: upstream took over the Android random source, the Skia gate and the
Apple build changes the fork carried. `check-fork-tags.py --base 4e1acb1cf8 --strict` finds 0 change
blocks. The merge writes `docs/embedpdf/syncs/2026-12-14-4e1acb1cf.md` in the runtime repo with the
same resolutions.

| File | Resolution |
|---|---|
| `scripts/embedpdf-runtime/target-args.sh` (add/add) | Upstream's layout and its `IOS_DEPLOYMENT_TARGET`, `ANDROID_API_LEVEL`, `MAC_DEPLOYMENT_TARGET`. The fork's `wasm32 \| wasm32-eh` and `darwin-static-*` arms and its `wasm32*` prefix match for thread-local globals. iOS and Android take upstream's combined arms and floors but stay static (`pdf_is_complete_lib` keeps its `true` default) with `use_custom_libcxx=false`, `use_clang_modules=false` and the fork's comments (D-2). |
| `scripts/embedpdf-runtime/tests/target-args.test.sh` (add/add) | Upstream's harness. The iOS and Android goldens in `tests/target-args/` are regenerated from the resolved script; `wasm32-eh.gn`, `wasm32-eh.mac-host.gn`, `darwin-static-arm64.gn` and `darwin-static-x64.gn` are new, since the harness requires a golden per target. The fork's old `tests/args-golden/` is deleted and its assertions move to the new `tests/fork-targets.test.sh` (CU-C1-D2). |
| `scripts/embedpdf-runtime/build-target.sh` | The fork's emsdk check and `emsdk-version.txt`, upstream's comment and its Android host sysroot step, one `GN_TARGET_OS`/`GN_TARGET_CPU` extraction. |
| `scripts/embedpdf-runtime/package-target.sh` | `darwin-static-* \| ios-* \| android-*` package `obj/libembedpdf.a` and skip `install_name_tool`; upstream's shared `android-*` arm, `check-exports.py` and `check-android-library.py` calls are left out, since they check shared libraries. The fork's `emsdkVersion` metadata stays. |
| `skia/BUILD.gn` | Upstream's file, which now holds the fork's expat gate and `:skia_opts` change under `EmbedPDF(standalone-gn)` plus S22's removal of SkOpts from `:redaction_pathops`. |
| `core/fxcrt/epdf_secure_random.cpp` | Upstream's file: it took the fork's Android `arc4random_buf` branch and added a comment. `docs/embedpdf/syncs/2026-11-08-android-secure-random.md` asked to be deleted at this point and is. |
| `scripts/embedpdf-runtime/apply-patches.sh`, `unapply-patches.sh` (no conflict) | See CU-C1-D1: one arm per target, iOS and Android static, upstream's `ios/build.patch`; the fork's `patches/embedpdf-runtime/apple/` is deleted. |

Compared with the fork's own `target-args.sh` at `15ef16e5f` (sorted lines), 12 of 16 targets print
the same arguments. The other four gain one stated line each from upstream:
`mac_deployment_target="13.0"` on `darwin-arm64` and `darwin-x64`, and `android_ndk_api_level=29`
on both Android targets. The second changes nothing: `default_min_sdk_version` is 29 in the pinned
`build/config/android/config.gni` (`25b83e4e2`), and the built android-arm64 resolves
`android_ndk_api_level = 29` either way. Against upstream's goldens, only the four mobile targets
differ, and only in `pdf_is_complete_lib=true` and the two libc++ lines.

Script tests at `84c80b866`, all exit 0: `target-args.test.sh` ("16 targets on a Linux and a Mac
host: ok"), `fork-targets.test.sh` (77 checks), `emsdk-version.test.sh`, `write-manifest.test.py`
(6 cases) and `rerun-lost-jobs.test.py` (17 records).

### Exports and the prototype

`scripts/runtime-verify.sh` reads `public/*.h` at `d70edea37`, `15ef16e5f`, `4e1acb1cf` and
`84c80b866`: 637 `EPDF` and 477 `FPDF` names at each, none added or removed, and 1,083 prototypes
with one changed, the same in `d70edea37..4e1acb1cf` and `15ef16e5f..84c80b866`:

```
old EPDFDoc_ExportDictCanonicalToOwnedBuffer(FPDF_DOCUMENT document, uint32_t objnum, FPDF_BYTESTRING deep_keys, FPDF_BYTESTRING skip_keys, unsigned long* out_size);
new EPDFDoc_ExportDictCanonicalToOwnedBuffer(FPDF_DOCUMENT document, uint32_t objnum, FPDF_BYTESTRING deep_keys, FPDF_BYTESTRING skip_keys, FPDF_BYTESTRING skip_metadata_strings, unsigned long* out_size);
```

The merge's `public/` is identical to upstream's. `scripts/header-proto.py` finds that six-parameter
declaration in the `include/` of each of the four built archives, and five parameters in the
`15ef16e5f` wasm32-eh archive.

| Library | Old | New | `EPDF` | `FPDF` | Added | Removed |
|---|---|---|---|---|---|---|
| wasm32-eh `.a` | fork `15ef16e5f` (release-train slice) | fork `84c80b866` | 605 to 605 | 433 to 433 | none | none |
| linux-x64 `.so` | upstream release `d70edea37` | fork `84c80b866` | 605 to 605 | 433 to 433 | none | none |
| linux-x64 `.so` | upstream release `4e1acb1cf` | fork `84c80b866` | 605 to 605 | 433 to 433 | none | none |
| android-arm64 `.a` | fork `15ef16e5f` | fork `84c80b866` | 605 to 605 | 433 to 433 | none | none |
| ios-arm64 `.a` | fork `15ef16e5f` | fork `84c80b866` | 605 to 605 | 433 to 433 | none | none |

android-arm64 and ios-arm64 also export the same names as the new wasm32-eh. The fork's linux-x64
`args.gn` is byte-identical to upstream's release archive, whose sha256 `36a99996…` is the one
upstream viewer `5c27704b47` pins.

## Fix round 1: release paths

Upstream's `78fbfc5a0`, part of the merge, made `scripts/embedpdf-runtime/write-manifest.sh` exit 1
when `EmbedPDFRuntime.xcframework.zip` is missing (`84c80b866`, lines 87 to 93). The fork builds no
XCFramework, because `package-xcframework.sh` wants the shared `lib/libembedpdf.dylib`, and the
viewer's `.github/workflows/release-runtime.yml` ("Write the manifest") hands the script five archives:
android-arm64, android-x64, linux-arm64, wasm32 and wasm32-eh. The first train on this runtime would
have stopped there. The merged `release-libpdfium.yml` also gained upstream's ios and android build
rows and its apple job, none of which can take static archives.

`97f36fbb2` changes three things in the runtime, each tagged `EmbedPDF(mobile-static)`.
`write-manifest.sh` lists the XCFramework when it is there and asks for it only when the release
holds an `ios-*` archive, which upstream's own release always does, so its refusal stands there.
`release-libpdfium.yml` gets `if: github.repository == 'embedpdf/runtime'` on `upstream-gate`, which
every other job needs, so nothing in it runs on the fork; the fork has never registered the workflow
(the API answers 404 on its default branch). `docs/embedpdf/fork-ledger.md` gets a rule
`mobile-static` naming the static archives, the skipped `check-exports.py` and
`check-android-library.py`, and both changes. The runtime sync note now says `ios/build.patch` makes
the same one-line change as the fork's `apple/build.patch`.

`tests/write-manifest.test.py` has two new cases: the viewer's five archives without an XCFramework
give a manifest of exactly those five targets and no `xcframework` key, and an archive set with
`ios-arm64` and no XCFramework is refused with upstream's message. `tests/fork-targets.test.sh`
checks the guard and that every other job needs `upstream-gate`. In the container at `97f36fbb2`:

| Test | Exit | Last line | sha256 |
|---|---|---|---|
| `write-manifest.test.py` | 0 | "write-manifest.sh lists only files of its commit: 8 cases" | `bd33609b` |
| `target-args.test.sh` | 0 | "target-args: 16 targets on a Linux and a Mac host: ok" | `3de5101a` |
| `fork-targets.test.sh` | 0 | "all fork target assertions passed" (78 checks) | `6c40d2a0` |
| `emsdk-version.test.sh` | 0 | "all emsdk-version assertions passed" | `4e11ce45` |
| `write-manifest.test.py` with `84c80b866`'s script | 1, as intended | the fork-release case fails with "no EmbedPDFRuntime.xcframework.zip …" | |
| `fork-targets.test.sh` with the guard deleted | 1, as intended | "FAIL: release-libpdfium.yml can run on the fork" | |

`check-fork-tags.py --base 4e1acb1cf8 --strict` still finds 0 change blocks, with 52 ledger rules.
No library changes: the fix touches only release scripts, a workflow, docs and tests, so the
`84c80b866` archives below stand for `97f36fbb2` as well. The commit reached the host repo by a
bundle of `84c80b866..97f36fbb2` (`/workspaces/bundles/runtime-c1214-fix1.bundle`).

## PDFium libraries

| Target | Where built | Archive sha256 | Result |
|---|---|---|---|
| `wasm32-eh` | container, emsdk 4.0.0 | `05c145f883752fa81e09764bc24e0d0d432548a0c6ae592d9ebd8bde84b68a79` | first attempt, 184 s, 1,211 steps |
| `linux-x64` | container | `90174f4d2848a367a91f0df2a1addde0affe27edc930204cd101310589d1938e` | first attempt, 337 s, 1,440 steps |
| `android-arm64` | container, smoke test | `85b4a2fd83ba270df1d93e6fc6c7785b9a9c62e717ba31f7f40a4f41a39fc51a` | first attempt, 130 s, 1,296 steps |
| `ios-arm64` | Mac (Xcode 27.2), smoke test | `30156954e1b944d1259d176fd1be1d13ae2943638b0d3a809c0edc999bee2353` | first attempt, 50 s; `gn gen` 711 targets |

The container builds ran in a throwaway linux/amd64 `debian:trixie` container
(`embedpdf-runtime-build-c1214`), cloned from `/workspaces/runtime` on the dev volume, with one
gclient sync for linux, android and emscripten (83 s), by `scripts/build-c1214.sh` (CU-C1-D3).
ios-arm64 ran in a detached git worktree of `~/repos/embed-pdf-runtime` by
`scripts/ios-arm64-mac.sh`; the repo's checkout (`embedpdf/main`) was not touched, and the worktree
was removed by its exact path afterwards. Each archive's `BUILD-METADATA.json` names `84c80b866…`,
and wasm32-eh's `emsdkVersion` is `4.0.0`.

Rust: `gn args --list` in each build folder gives `enable_rust = false`, `enable_rust_cxx = false`,
`pdf_enable_rust_png = false` and `pdf_enable_rust_bmp = false`, and each ninja log compiles
`third_party/libpng/libpng_sources`. The static archives define 312 (wasm32-eh), 320 (android-arm64)
and 320 (ios-arm64) `png_` functions; linux-x64's symbol table holds 197 `png_` names. The only
symbols with "Rust" in them are abseil's demangler. No Rust toolchain was installed or fetched
(`sync-deps.sh` sets `checkout_rust: False`). The static mobile archives reference no `std::__Cr`
symbol, as before.

Where the artifacts are, for CU-C2 and CU-C9:

| Artifact | Container `embed-pdf-catchup1214` | Host |
|---|---|---|
| wasm32-eh | `/workspaces/pdfium/archives/libembedpdf-runtime-wasm32-eh-84c80b866.tar.gz`, extracted in `/workspaces/pdfium/lib/wasm32-eh`; pin `/workspaces/wasm32-eh-pin.json` (copy `scripts/wasm32-eh-pin.json`) | `~/repos/embed-pdf-runtime-builds/c1214-84c80b866/container/` |
| linux-x64 | `/workspaces/pdfium/archives/libembedpdf-runtime-linux-x64-84c80b866.tar.gz`, extracted in `/workspaces/pdfium/lib/linux-x64` | the same folder |
| android-arm64 | `/workspaces/pdfium/archives/…android-arm64-84c80b866.tar.gz`, in `/workspaces/pdfium/lib/android-arm64` | the same folder |
| ios-arm64 | `/workspaces/pdfium/archives/…ios-arm64-84c80b866.tar.gz`, in `/workspaces/pdfium/lib/ios-arm64` | `~/repos/embed-pdf-runtime-builds/c1214-84c80b866/ios-artifacts/` |
| previous | `/workspaces/pdfium/prev/{wasm32-eh,android-arm64,ios-arm64}` (`15ef16e5f`), `prev/linux-x64` (upstream `d70edea37`); upstream's `4e1acb1cf` linux-x64 in `/workspaces/pdfium/upstream-4e1acb1cf/` | `~/repos/embed-pdf-runtime-builds/c1207-15ef16e5f/` |

Both host `SHA256SUMS` files check out with `shasum -a 256 -c`. `/workspaces/pdfium/lib/linux-x64`
now holds the fork's `84c80b866` build, no longer CU-C0's `d70edea37` release (that is in
`prev/linux-x64`). For CU-C2, upstream's own `4e1acb1cf` linux-x64 release matches the viewer pin
and has the same args and export names.

### pdfium-sys

`scripts/pdfium-sys-check.sh` and `scripts/pdfium-sys-wasm32-eh-check.sh`, with
`CARGO_TARGET_DIR=/workspaces/target`, against the plugins worktree `/workspaces/wt/CU-C1` at
`237155ff0f` and the probe `/workspaces/wt/CU-C1-probe`. `pdfium-sys`'s generated bindings have
1,071 functions for both targets, and
`EPDFDoc_ExportDictCanonicalToOwnedBuffer(document, objnum, deep_keys, skip_keys, skip_metadata_strings, out_size)`.
`pdfium-sys` itself has 0 tests.

| Library | How it ran | Result |
|---|---|---|
| linux-x64 | native test binary; `ldd` resolves `libembedpdf.so` to `/workspaces/pdfium/lib/linux-x64/lib/` | 1 passed |
| wasm32-eh | probe linked with emcc 4.0.0 against `libembedpdf.a` with `-fwasm-exceptions`, run under node | 1 passed |

The probe (CU-C1-D4) now opens a fresh layer over its first save and exports the catalog
(object 1) with the six arguments: 73 bytes with and without `skip_metadata_strings="Title"`, NULL
for a missing object and for the plain document. The first linux run (`pdfium-sys-linux-x64.log`)
and the first wasm run (`pdfium-sys-wasm32-eh.log`) failed on an earlier probe that called the
export on the plain document, which the header says answers NULL; the passing runs are the
`.try2` logs.

## Evidence

Logs are in `/workspaces/logs/CU-C1/` in the container, copied to
`~/repos/embed-pdf-runtime-builds/c1214-84c80b866/container-logs-CU-C1/`. Hashes are sha256, first 8
hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Ancestry, fork delta, header exports, prototypes | `bash scripts/runtime-verify.sh` at `84c80b866` | 0 | `runtime-verify.log` | `0eed5349` |
| target args | `bash scripts/embedpdf-runtime/tests/target-args.test.sh` | 0 | `target-args.test.log` | `3de5101a` |
| fork targets | `bash scripts/embedpdf-runtime/tests/fork-targets.test.sh` | 0 | `fork-targets.test.log` | `7205d457` |
| emsdk pin | `bash scripts/embedpdf-runtime/tests/emsdk-version.test.sh` | 0 | `emsdk-version.test.log` | `4e11ce45` |
| manifest, lost jobs | `python3 scripts/embedpdf-runtime/tests/{write-manifest,rerun-lost-jobs}.test.py` | 0, 0 | `write-manifest.test.log`, `rerun-lost-jobs.test.log` | `2dd3e865`, `60c9ee9f` |
| Fork tags | `python3 scripts/embedpdf-runtime/check-fork-tags.py --base 4e1acb1cf8` (and `--strict`) | 0 | `check-fork-tags.log` | `54bf4627` |
| Container builds | `heavy-build.sh CU-C1-builds -- docker exec embedpdf-runtime-build-c1214 bash /in/build-c1214.sh` | 0 | host `container/logs/`, `container/builds-run1.out` | |
| ios-arm64 build | `heavy-build.sh CU-C1-ios -- bash ios-arm64-mac.sh` | 0 | host `ios-logs/` | |
| Export diffs | `bash scripts/lib-exports.sh <old> <new>` | 0 | `exports-*.log` (7 files) | wasm32-eh `66461c2b`, linux-x64 `206d0950` |
| Built-header prototypes | `python3 scripts/header-proto.py lib/<t>/include EPDFDoc_ExportDictCanonicalToOwnedBuffer` | 0 | `proto-built-headers.log` | `960a9544` |
| `pdfium-sys` and probe, linux-x64 | `heavy-build.sh CU-C1-pdfium-sys -- … pdfium-sys-check.sh` | 0 | `pdfium-sys-linux-x64.try2.log` | `5521bd6a` |
| `pdfium-sys` and probe, wasm32-eh | the same run, `pdfium-sys-wasm32-eh-check.sh` | 0 | `pdfium-sys-wasm32-eh.try2.log` | `b0ea092d` |

## Scripts

`scripts/` holds 2026-12-07's `lib-exports.sh`, `pdfium-sys-wasm32-eh-check.sh` and
`public-protos.py` with a header line added; `env.sh` and `pdfium-sys-check.sh` with linux-x64 for
linux-arm64; `runtime-verify.sh` with this run's commits; `ios-arm64-mac.sh` with a worktree in
place of a clone; the probe with the canonical export block; and two new files, `build-c1214.sh`
(the container builds) and `header-proto.py`, plus `wasm32-eh-pin.json`.

## Known gaps

The runtime branch is local only (D-3), so a `runtime-src` pin at `97f36fbb2` names a commit
GitHub does not have until the user allows the push. android-arm64 and ios-arm64 are smoke builds:
nobody linked them into the Rust engine or ran them, and android-x64, ios-sim-arm64 and the
darwin-static targets were not built. linux-x64 replaces the plan's linux-arm64 because the
container is amd64 (CU-C0). The fork's Android archives are compiled at API level 29 while the
AAR declares `minSdk = 24` (`platforms/android/embedpdf/bindings/build.gradle.kts`); that was true
of the `15ef16e5f` slices too and this merge does not change it.

## Cleanup

Removed: container `embedpdf-runtime-build-c1214` and volume `embedpdf-runtime-build-c1214-work`
(the archives and logs were copied first), the iOS worktree (4.0 GB with its synced dependencies;
9 MB of gclient state stays in `ios/`), and `/workspaces/wt/CU-C0`, which CU-C0 left for removal.
Not removed: `/workspaces/wt/CU-C1/target`, a second cargo target directory the first
`pdfium-sys` run made before `CARGO_TARGET_DIR` was set; the removal was refused by a safety check
and is left to the user. `/workspaces/bundles/runtime-c1214.bundle` (12 KB, `84c80b866` over
`15ef16e5f` and `4e1acb1cf`) stays for later jobs.
