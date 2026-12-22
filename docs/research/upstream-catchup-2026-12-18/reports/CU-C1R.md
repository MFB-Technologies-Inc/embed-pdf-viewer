# CU-C1R: runtime merge of upstream 2efde111cd

The runtime fork's branch `catchup/2026-12-18-runtime` holds the merge `R1218` =
`e7735d39292448b5ab725bf468625a9ec4eeb2da` ("Merge embedpdf/runtime 2efde111cd into
research/multi-platform-rust-core"), parents `97f36fbb2` and `2efde111cd`. It exists in the
container clone `/workspaces/runtime` and, by bundle, in the Mac runtime repo
(`$EMBEDPDF_RUNTIME_REPO` = `~/repos/embed-pdf-runtime`). Nothing was pushed.

All eight slices built without Rust. The export diff shows only `FPDF_SetEntropySource`. Both
`pdfium-sys` probes load. The wasm32-eh payload uses only the standard exception encoding and passes
in Playwright Chromium and Firefox. The Apple engine linked with no duplicate symbol and no libc++abi
error, and the three Swift runs match swift.20's counts. One iOS UI test failed once on the first run
and passed on six reruns (see "Swift").

## Merge (Steps 1 to 4)

`git merge --no-ff 2efde111cd` on `catchup/2026-12-18-runtime` (from `97f36fbb2`) left exactly the nine
conflicts map-runtime §1 lists. Resolutions, as §1 says:

| File | Resolution |
|---|---|
| `docs/embedpdf/fork-ledger.md` | Upstream's `### wasm-exceptions` verbatim first, a blank line, the fork's `### mobile-static`, then `release-contents` |
| `patches/embedpdf-runtime/wasm/config-eh.gn` | `git checkout 2efde111cd --` (Step 8 proves it; the fallback was not needed) |
| `scripts/embedpdf-runtime/apply-patches.sh` | Upstream's (the comment in the `wasm32-eh)` arm) |
| `scripts/embedpdf-runtime/build-target.sh` | Upstream's `--check` hunk; the fork's `if ! GN_ARGS=...; then exit 1; fi` kept; the fork's `emsdk-version.txt` write deleted. The blank line after `printf ... > "$OUT/args.gn"` stays as upstream has it, so the file differs from `2efde111cd` only by the `GN_ARGS` guard |
| `scripts/embedpdf-runtime/emsdk-version.sh` | `git checkout 2efde111cd --` |
| `scripts/embedpdf-runtime/tests/emsdk-version.test.sh` | `git checkout 2efde111cd --`; the fork's ordering assertion moved to `tests/fork-targets.test.sh` as one check ("build-target.sh checks emsdk before ensure-deps.sh, apply-patches.sh and gn gen") |
| `scripts/embedpdf-runtime/package-target.sh` | `linuxmusl-*\|wasm32*)` only, upstream's shared `android-*` arm dropped (T-4); the fork's unmarked `EMSDK_METADATA` block (read `emsdk-version.txt`) deleted, upstream's kept, the fork's skipped-checks comment kept |
| `scripts/embedpdf-runtime/target-args.sh` | Upstream's comment in the `wasm32 \| wasm32-eh` arm, then the fork's libyuv/emsdk comment; the fork's TLS-globals comment |
| `scripts/embedpdf-runtime/unapply-patches.sh` | Upstream's comment and `remove_copied_file "$src" "$dst"` |

Read by eye, auto-merged: `.github/workflows/release-libpdfium.yml` against `2efde111cd` differs only
by the fork's `upstream-gate` guard (`if: github.repository == 'embedpdf/runtime'`), and against
`97f36fbb2` gains upstream's emsdk test step, the `wasm32-eh` matrix row, the per-target emsdk install
and drops the global `EMSDK_VERSION: 3.1.72`. `tests/target-args/wasm32-eh.gn` and
`wasm32-eh.mac-host.gn` are identical on both sides. `patches/embedpdf-runtime/mac/build.patch` loses
its 18-line libc++abi hunk (upstream's), which the fork's static targets never apply.

Script tests on the merge, all exit 0:

```
target-args.test.sh       target-args: 16 targets on a Linux and a Mac host: ok
fork-targets.test.sh      all fork target assertions passed (79 ok)
emsdk-version.test.sh     emsdk-version: 16 targets: ok
write-manifest.test.py    write-manifest.sh lists only files of its commit: 8 cases
rerun-lost-jobs.test.py   all 17 records answer as expected
check-fork-tags.py --base 2efde111cd --strict   rules 53, change blocks 0, untagged 0
```

The `fork-targets.test.sh` count: 77 at `84c80b866`, 78 at `97f36fbb2` (one check added after
`84c80b866`), 79 now. The brief expected 78 from a base of 77; the extra one predates this task.

Sync note: `docs/embedpdf/syncs/2026-12-21-2efde111c.md` (range #157, #159, #161, #162, the conflict
table, the `rust-free-build` call). `runtime-verify.sh` on the merge: fork tip and upstream both
ancestors, 80 upstream commits (75 non-merge, 4 first-parent); fork delta 26 files before, 22 after;
merge's `public/` identical to upstream's; one prototype added
(`FPDF_EXPORT void FPDF_CALLCONV FPDF_SetEntropySource(FPDF_ENTROPY_SOURCE source);`), none changed.

## Slices (Steps 5 and 9)

| Slice | Built in | Archive sha256 |
|---|---|---|
| wasm32-eh | `embedpdf-runtime-build-c1218`, linux/arm64 | `9357abcccd3083c2876e9ea9738562454f5080296dbe02b9557a34b89bcc11fd` |
| wasm32 | `embedpdf-runtime-build-c1218`, linux/arm64 | `392bd50bc6f182b5d7b44b951db46d529a91c25812acf6a2558810ecabd6057e` |
| linux-arm64 | `embedpdf-runtime-build-c1218-amd64`, linux/amd64 | `79c1d8d3403630133b230e9262ee01a87cf1b712812fe52c4e055a423237b0b6` |
| android-arm64 | `embedpdf-runtime-build-c1218-amd64`, linux/amd64 | `338abb3d70723fcbcb2bf4c93966b5406ffc1cda53f2c78f4c39616ac85468d5` |
| darwin-static-arm64 | Mac host | `c85704c6ca04b147f4f75a9919216362762cf41190834dfc45733bcbcce7d14c` |
| ios-arm64 | Mac host | `7298d4c38845f1935824f24b602fba1ffee346677d04558a10c99335f5b88655` |
| ios-sim-arm64 | Mac host | `23b7a6182ec359ededb2bc4b867d44c74b6c0b442e56719c735ac760a9b8ac57` |
| darwin-static-x64 | Mac host | `a0b051617115f4764f9bcd31f4af6a75a73e24d9cfd082215e8e518e778933d1` |

The arm64 container synced (87 s), installed both emsdks and built both wasm slices (61 s and 52 s).
`build-linux-arm64` then failed on the first native compile, a host-toolchain failure:
Chromium's `third_party/llvm-build/Release+Asserts/bin/clang` is an x86-64 ELF (gn and ninja are
aarch64), and every compile stopped with `rosetta error: failed to open elf at
/lib64/ld-linux-x86-64.so.2` (log `/work/logs/build-linux-arm64.log` in volume
`embedpdf-runtime-build-c1218`). `android-arm64` failed the same way on its first compile. So the two
native slices were built in the amd64 container (linux-arm64 378 s, android-arm64 167 s); the wasm
slices stayed arm64-built.

`build-c1218.sh` differs from `build-c1214.sh` in one way that matters: emsdk unpacks every release
into the same `third_party/emsdk/upstream`, so installing 3.1.72 and 4.0.0 up front left only 4.0.0
and `emsdk activate 3.1.72` failed. Each wasm target now installs and activates its own emsdk right
before its build.

Checks, every slice:

| Slice | `enable_rust`, `enable_rust_cxx`, `pdf_enable_rust_bmp`, `pdf_enable_rust_jpeg` | `libpng_sources` in `.ninja_log` | defined `png_` | Rust symbols | `__Cr` |
|---|---|---|---|---|---|
| wasm32-eh | all false | 15 | 382 | 0 | 0 |
| wasm32 | all false | 15 | 382 | 0 | 0 |
| linux-arm64 | all false | 18 | n/a (`.so`: 0 Rust in dynamic table) | 0 | n/a |
| android-arm64 | all false | 18 | 392 | none printed | 0 |
| darwin-static-arm64 | all false | 18 | 392 | 0 | 0 |
| ios-arm64 | all false | 18 | 392 | 0 | 0 |
| ios-sim-arm64 | all false | 18 | 392 | 0 | 0 |
| darwin-static-x64 | all false | 17 | 389 | 0 | 0 |

Apple `nm` is the Rust 1.100.0 toolchain's `llvm-nm`. The static Apple and Android slices also show
`pdf_is_complete_lib = true`, `use_custom_libcxx = false`, `use_clang_modules = false`; iOS
`ios_deployment_target = "17.0"`, darwin-static `mac_deployment_target = "14.0"`, Android
`android_ndk_api_level = 29`. `apply-patches.sh darwin-static-arm64` applied
`patches/embedpdf-runtime/mac/system-lto.patch` on the rolled `build/` (`ea8025d38`), and the
darwin-static-x64 build applied it again. Mac `ensure-deps.sh` for `ios mac` took 143 s; the four
builds 112 s, 50 s, 55 s and 64 s.

## Exports (Step 6)

Old archives are the `fork-slice-<target>` artifacts of run 50393513902 (the brief's `slices-runtime`
and `slices-eh` names do not exist in that run).

```
android-arm64 .a  EPDF 605 -> 605, FPDF 433 -> 434, added FPDF_SetEntropySource, removed none
wasm32-eh .a      EPDF 605 -> 605, FPDF 433 -> 434, added FPDF_SetEntropySource, removed none
linux-arm64 .so   EPDF 605 -> 605, FPDF 433 -> 434, added FPDF_SetEntropySource, removed none
wasm32 .a         EPDF 605 -> 605, FPDF 433 -> 434, added FPDF_SetEntropySource, removed none
header-proto.py   fpdfview.h: FPDF_EXPORT void FPDF_CALLCONV FPDF_SetEntropySource(FPDF_ENTROPY_SOURCE source); parameters: 1
```

## pdfium-sys probes (Step 7)

Worktree `/workspaces/wt/CU-C1R` at `7bcf39bb9`, new archives under `/workspaces/pdfium/lib`. The probe
gained an entropy block: it sets a source, saves, and puts the OS source back with `None`.

```
linux-arm64:  pdfium-sys rc=0; probe 1 passed; libembedpdf.so => /workspaces/pdfium/lib/linux-arm64/lib/libembedpdf.so
              "entropy source called 1 times during a save"
wasm32-eh:    pdfium-sys wasm32 rc=0 (bindings 1072 pub fn); probe 1 passed under node
```

## Standard exception handling (Step 8)

`eh-proof.sh` builds the module as `tooling/engine-conformance/README.md:314-325` does, with
`PDF_RUNTIME_WASM_OUT_DIR=/tmp/eh-1218`. The first link failed in `verify-wasm-abi`:
`EPDFAttachment_ExtractFile: the runtime passes 5 arguments, the export takes 6` (and
`...ToOwnedBuffer`). That is the starting tip's `generate-functions.mjs` typing `uint64_t` as i32 on
LP64 Linux, which upstream #1215 (`1f7eea79ef`) fixes and CU-C1's merge brings; it is not a runtime
change. The script takes `1f7eea79ef`'s generator for the run and restores both files after.

Module sha256 `95a8fb5093e6f86afd9d8a670d3d8a9acaa114f5c8b4475a82c1a7bc9a69ace4`. Opcode counts:

```
  38153 try_table
  24051 throw_ref
  29870 catch_all_ref
   8258 catch_all
     25 catch
      0 try, delegate, rethrow
```

The brief's "no `catch`, `catch_all`" is too strict for the grep: every one of the 8283 `catch` and
`catch_all` tokens is a clause inside a `try_table` line (for example `try_table (catch_all 0)`), and
no line has a standalone legacy `try`, `catch`, `catch_all`, `delegate` or `rethrow` instruction. The
encoding is standard. The fallback to the fork's `config-eh.gn` was not needed.

Browsers: Playwright Chromium 153.0.8010.12 and Firefox 155.0, 6 of 6 passed (`--project=
playwright-chromium --project=playwright-firefox`). The container's cached Playwright Firefox was an
x86-64 build that would not start under arm64; `playwright install --force firefox` replaced it with
the aarch64 build. `chrome-release` and `firefox-release` need browsers the container doesn't have,
and `playwright-webkit` crashes there; none were expected.

## Swift (Step 10)

Host worktree `.claude/worktrees/cu-c1r-swift` at `7bcf39bb9`, `cu-c9/framework.sh` with `LIB_ROOT` at
the Step 9 staging dir and `EMBEDPDF_NM` the Rust 1.100.0 `llvm-nm`. `build-xcframework.sh` exit 0 in
846 s with 0 `duplicate symbol` and no libc++abi line; `package-engine-framework.sh` wrote a
124707411-byte zip, sha256 `1680ac954ecc33b6662aaf8eedefb8c65895884e3de831e86b8c7afb87b45e76`. The
first `framework.sh` run failed in `cargo metadata` because it was started outside the checkout;
rerun from the checkout.

`cu-c9/swift-tests.sh ... local`, simulator iPhone 17 (iOS 27.3), Xcode 27.3:

| Run | Result | swift.20 (run 50393513902) |
|---|---|---|
| iOS, first run | exit 65: 159 tests, 1 issue; 658 passed; 353 passed | 159 / 658 / 353 passed |
| iOS, rerun | exit 0: 159 / 658 / 353 passed | |
| macOS arm64 | exit 0: 154 / 658 / 353 passed | 154 / 658 / 353 passed |
| macOS x86_64 | exit 0: 154 / 658 / 353 passed | 154 / 658 / 353 passed |

The one issue: `StagePageLayersTests.theTilesCoverThePartOfThePageOnScreen(turn:)`, turn 0.0,
`Expectation failed: try isRed(image, at: page.localPoint(opposite, info: info), scale: scale)`
(`platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/StagePageLayersTests.swift:53`). It passed in 5
isolated reruns of the suite and in a full iOS rerun. It looks like a race between the whole-page
image and the snapshot on a cold first run, not a rendering change, but it was not proved against the
`97f36fbb2` slices.

## Left behind

Volumes `embedpdf-runtime-build-c1218` (arm64 build, logs, wasm outputs) and
`embedpdf-runtime-build-c1218-amd64` (native builds); both containers removed. Archives in
`/workspaces/pdfium/archives-c1218`, extracted under `/workspaces/pdfium/lib/<target>`; the old
`4e1acb1cf` library at `/workspaces/pdfium/lib-4e1acb1cf`; the `97f36fbb2` artifacts at
`/workspaces/pdfium/old-97f36fbb2`; `/tmp/eh-1218` in the dev container. Container worktree
`/workspaces/wt/CU-C1R` (detached, with `node_modules` and a `target/`). On the Mac: build folder
`~/repos/embed-pdf-runtime-builds/c1218-e7735d392` (runtime worktree `apple/runtime`, slices, logs),
host viewer worktree `.claude/worktrees/cu-c1r-swift` (detached, with the built framework and
`target/`), and branch `catchup/2026-12-18-runtime` in `~/repos/embed-pdf-runtime`. CU-C13 removes them.

The viewer comment at `packages/engine/runtime/build/compile.esm.sh:33-36` ("All three flags are the
fork's, in config-eh.gn") is now wrong, map-runtime §1 says; that is CU-C1's to change.
