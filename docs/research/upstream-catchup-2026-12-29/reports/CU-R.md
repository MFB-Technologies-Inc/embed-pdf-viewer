# CU-R: runtime merge of upstream 66a4f21c7

`R1229` = `50b3b31dedba443f698248e308c6040ebb5bbc55` ("Merge embedpdf/runtime 66a4f21c7 into
research/multi-platform-rust-core"), parents `e7735d392` and `66a4f21c7`. It is on branch
`catchup/2026-12-29-runtime` in the container clone `/workspaces/runtime` and, by bundle, in the
runtime clone that the Apple slices are built from. Nothing was pushed.

The six slices of the brief build and link, and each one's export difference from `e7735d392` is
`EPDFForm_CreateMergedField` added and nothing removed. Four more slices were built: android-arm64,
and the three that the Android and Apple wrapper builds also read (android-x64, linux-x64,
darwin-static-x64).

## Merge

`git merge --no-ff` had no conflicts. Both sides changed one file, `docs/embedpdf/fork-ledger.md`,
and git merged it: 53 rules, every rule heading of both parents present, upstream's new paragraph in
`own-appearance-generator`. The fork's delta against upstream is the same 22 files plus the new sync
record, `docs/embedpdf/syncs/2026-12-29-66a4f21c7.md`. `public/` is identical to upstream's.

The range is 21 commits: #143, #164, #165. Three functions behave differently with an
unchanged prototype, which later tasks may meet in tests:

- `EPDFForm_CreateField` gives a field its family's flags; a parent's `/Ff` no longer shows through.
- `EPDFForm_AttachWidget` refuses a widget that `/Fields` lists, even without an `/FT`
  (`IsUnattachedWidget`, `fpdfsdk/epdf_form.cpp:2673-2687`).
- `EPDFSig_Prepare` gives a signed box without `/Resources` a new appearance stream, so it can use
  one more object number. A document timestamp leaves its widget alone. New form field appearances
  all carry `/Resources`, so bytes and object contents differ from the old runtime's.

Script tests on the merge, all exit 0:

```
target-args.test.sh       16 targets on a Linux and a Mac host: ok
fork-targets.test.sh      all fork target assertions passed (79 ok)
emsdk-version.test.sh     16 targets: ok
write-manifest.test.py    8 cases
rerun-lost-jobs.test.py   all 17 records answer as expected
check-fork-tags.py --base 66a4f21c7 --strict   rules 53, change blocks 0, untagged 0
```

`runtime-verify.sh`: both parents are ancestors; prototypes 1084 to 1085, one added, none removed or
changed:

```c
FPDF_EXPORT FPDF_BOOL FPDF_CALLCONV EPDFForm_CreateMergedField(FPDF_DOCUMENT document, int family,
    FPDF_WIDESTRING full_name, uint32_t widget_objnum, FPDF_BYTESTRING on_state);
```

`DEPS` changes two revisions, code coverage and simdutf; `build/` and `third_party/skia`, which the
patches change, don't move. `ensure-deps.sh` passed in both containers and on the Mac.
`apply-patches.sh` passed for all ten targets built, `mac/system-lto.patch` included. The patches of
targets not built here (musl, win, shared darwin) were not applied.

## Slices

| Slice | Built in | Archive sha256 |
|---|---|---|
| wasm32-eh | `embedpdf-runtime-build-c1229`, linux/arm64 | `1fb9d72b6757e1249afcf8596f0de694f2000b68a649d4c15d267e29d37c5a9f` |
| wasm32 | `embedpdf-runtime-build-c1229`, linux/arm64 | `205db100236536843432dd426c1b2458d9ed098160297130a7e5d8c9727ec67e` |
| linux-arm64 | `embedpdf-runtime-build-c1229-amd64`, linux/amd64 | `26fa6345e5b77e9b6dbfee84a076d1b6a7bd12d4b5fd01e1db8d8667a6f2bf85` |
| linux-x64 | `embedpdf-runtime-build-c1229-amd64`, linux/amd64 | `040927da5b9680b399c1e9f1e4fa513da5b4b62ac7e4f8e870b0abfd84f1d589` |
| android-arm64 | `embedpdf-runtime-build-c1229-amd64`, linux/amd64 | `689b9e6d17ed690e02ba216a72b9be9a393e1ec810854516a98c9cbfa3c9dffd` |
| android-x64 | `embedpdf-runtime-build-c1229-amd64`, linux/amd64 | `6358dbc53bff2d760a55256a1982f0e78111653f49b8c563d377e3f4aa699a6f` |
| darwin-static-arm64 | Mac host | `b0246f33029ab3212cf2e1389c4f80a261296178b196a486eab2758b482ce3a4` |
| darwin-static-x64 | Mac host | `8851a9241b5e8676b3fbd951488150c1503f885cf051bcfbffb0b3d1f38504e4` |
| ios-arm64 | Mac host | `34c8368fbda669297598cc99ea2e13fba302eafa9b8095979c8ec3e365bace49` |
| ios-sim-arm64 | Mac host | `ec406a44959036ad6dbb438a7532d4dbe6a2db4560f0c2849ebd55a022eb692e` |

Why amd64: `build-linux-arm64` was tried in the arm64 container and stopped on its first compiles
with `rosetta error: failed to open elf at /lib64/ld-linux-x86-64.so.2`. The compiler that `DEPS`
fetches, `third_party/llvm-build/Release+Asserts/bin/clang`, is an x86-64 ELF there. The Android
slices use that same compiler, so they went straight to amd64 and were not tried on arm64.

Every slice has `enable_rust`, `enable_rust_cxx`, `pdf_enable_rust_bmp` and `pdf_enable_rust_jpeg`
false. Symbol counts, which match the last catch-up's: `png_` 382 (both wasm), 392 (android-arm64,
the arm64 Apple slices), 389 (darwin-static-x64); Rust symbols 0 and `__Cr` 0 in each of those.
linux-arm64 has 0 Rust symbols in its dynamic table. android-x64 and linux-x64 did not get the
symbol counts.

## Exports

`lib-exports.sh` against the `e7735d392` slices (the `fork-slice-<target>` artifacts of run
51152245984, and the Mac's c1218 archives):

```
wasm32, wasm32-eh, linux-arm64, android-arm64, darwin-static-arm64, darwin-static-x64, ios-arm64,
ios-sim-arm64:  EPDF 605 -> 606, FPDF 434 -> 434, added EPDFForm_CreateMergedField, removed none
android-x64, linux-x64:  606 EPDF, EPDFForm_CreateMergedField present (no old slice compared)
```

## Link proofs

| Slice | Proof |
|---|---|
| linux-arm64 | `pdfium-sys-check.sh`: probe 1 passed, `ldd` names the new `.so` |
| wasm32-eh | `pdfium-sys-wasm32-eh-check.sh`: probe 1 passed under node, 1073 bindings. `wasm-payload.sh`: PDFium and the Rust core link, "all 1073 bound functions match their bindings" |
| wasm32 | C program linked with em++ 3.1.72, ran under node: `merged=1 widget=5 fields=1` |
| darwin-static-arm64, darwin-static-x64 | the same C program linked and ran, same output |
| ios-arm64, ios-sim-arm64 | the same C program linked; not run |
| android-arm64 | a smaller C program linked against API 29; not run |
| android-x64, linux-x64 | built and packaged only |

The Rust probe (`scripts/cu-r-probe`) makes a widget a checkbox field with
`EPDFForm_CreateMergedField`, finds one field with one widget under the widget's own object number,
and sees a second call on that widget refused.

Not run: the PDFium unit and embedder tests, the Apple framework and Swift suites, the browser
exception-encoding check. The brief didn't ask for them; upstream's S24 record covers the first for
the unforked code.

## Linking the viewer locally

In the dev container the archives are in `/workspaces/pdfium/archives-c1229` (with `SHA256SUMS`) and
extracted at `/workspaces/pdfium/lib/<target>/{include,lib}` for wasm32, wasm32-eh, linux-arm64,
linux-x64, android-arm64 and android-x64. On the Mac the four Apple archives are in
`~/repos/embed-pdf-runtime-builds/c1229-50b3b31de/apple/artifacts`, extracted at
`~/repos/embed-pdf-runtime-builds/c1229-50b3b31de/lib/<target>`.

Rust crates (`pdfium-sys` and everything above it):

```bash
export PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib
export LD_LIBRARY_PATH=/workspaces/pdfium/lib/linux-arm64/lib
cargo test -p <crate>
```

Wasm payload, run from a checkout that has these scripts (`CARGO_TARGET_DIR` is required):

```bash
CARGO_TARGET_DIR=/workspaces/target-<track> \
  bash docs/research/upstream-catchup-2026-12-29/scripts/wasm-payload.sh <checkout> [out-dir]
```

`compile.esm.sh` ignores `PDF_RUNTIME_LIB_DIR` and reads the checkout's `build/libpdfium`, so the
script fetches the slice there through a temporary pin file. The default out-dir is
`packages/engine/runtime/npm/wasm32/lib`, the payload the tests load. It also rewrites the tracked
`packages/engine/runtime/src/core/pdf-functions.generated.ts`, adding the lines for
`EPDFForm_CreateMergedField`: commit that with the merge or restore it. The run here wrote to a side
folder and was cleaned up, so no payload is left; the Rust core has to be rebuilt per checkout
anyway.

Android: set `PDF_RUNTIME_LIB_DIR` to the extracted folder and `build-aar.sh` skips its fetch. It
reads both `android-*` slices, and the Gradle host tests read `linux-x64` in an amd64 container.

Apple: `LIB_ROOT=~/repos/embed-pdf-runtime-builds/c1229-50b3b31de/lib bash
platforms/apple/build-xcframework.sh`. Not run here.

## Left behind

Volumes `embedpdf-runtime-build-c1229` (7.8 GB) and `embedpdf-runtime-build-c1229-amd64` (8.5 GB)
hold the synced trees and logs; both containers are removed. `/workspaces/pdfium/old-e7735d392` has
the old slices. On the Mac: the build folder above (4.5 GB, with a runtime worktree in
`apple/runtime`) and the branch in `~/repos/embed-pdf-runtime`. The container worktree is
`/workspaces/wt/runtime-docs`, branch `research/catchup-2026-12-29-runtime-docs`. CU-CLEAN can remove
all of them.

## Fixes after review

1. The sync record now names three functions, `EPDFForm_AttachWidget` among them. Docs-only runtime
   commit `6e4d9fffdb6079daa61789b36a8ff6d281db0498` on top of `50b3b31de`; `git diff --name-only
   50b3b31de HEAD` lists only `docs/embedpdf/syncs/2026-12-29-66a4f21c7.md`. The pin and every slice
   stay at `50b3b31de`. The Mac's branch has the commit too. This report's count is corrected above.
2. `wasm-payload.sh` resolves the out-dir before it changes folder, and `CARGO_TARGET_DIR` and
   `ARCHIVE` with it, which had the same fault.
3. `wasm-payload.sh` has no default for `CARGO_TARGET_DIR`.
4. The C probe is committed as `scripts/link-probe/probe.c`, with its commands in `link-probe.sh`. It
   is a rewrite: the first one was deleted, and did not check the refused second call.

`CARGO_TARGET_DIR` unset:

```
$ env -u CARGO_TARGET_DIR bash $N/wasm-payload.sh .
wasm-payload.sh: set CARGO_TARGET_DIR to this worktree's target folder, for example /workspaces/target-<track>
rc=1
```

A relative out-dir, run from `/tmp` with `CARGO_TARGET_DIR=/workspaces/target-runtime`:
`wasm-payload.sh /workspaces/wt/runtime-docs cur-out` exits 0, "all 1073 bound functions match their
bindings", and the payload is in `/tmp/cur-out`. The payload, the target folder and the regenerated
`pdf-functions.generated.ts` were removed or restored after.

The link probe, `link-probe.sh <lib-root> <target>`:

```
wasm32 (dev container, emcc 3.1.72, node)   links   first=1 second=0 widget=5 fields=1 widgets=1   rc=0
darwin-static-arm64 (Mac)                   links   first=1 second=0 widget=5 fields=1 widgets=1   rc=0
darwin-static-x64 (Mac, Rosetta)            links   first=1 second=0 widget=5 fields=1 widgets=1   rc=0
ios-arm64 (Mac)                             links   not run                                        rc=0
ios-sim-arm64 (Mac)                         links   not run                                        rc=0
```
