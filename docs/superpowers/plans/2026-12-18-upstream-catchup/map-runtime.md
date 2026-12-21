# Runtime map: fork `97f36fbb2` + upstream runtime `2efde111cd`

Repo: `packages/engine/runtime/runtime-src` (origin is the runtime fork).
Viewer tree read: the plugins tip as of this plan, `01b647558e` (prefix `W:` below).
Merge base of `origin/research/multi-platform-rust-core` (97f36fbb2) and `2efde111cd`: `4e1acb1cf`.

Upstream range `4e1acb1cf..2efde111cd` (first parent): #157 (`1be23fc67`, %%EOF without line ending),
#159 (`6a080e7b9`, the fork's own wasm32-eh PR, branch commit `0ca907efc`), #161 (`28b5baf88`, S23 sync
to PDFium `fb13be4ab`, includes `e469786aa` libpng removal and `8d5c0188b` FPDF_SetEntropySource),
#162 (`2efde111cd`, `f0df13639` %%EOF follow-up).

PR #160 (static Apple, head `81b77f62e`, stacked on `0ca907efc`) is NOT in upstream: `gh pr view 160 -R
embedpdf/runtime` says OPEN, `git merge-base --is-ancestor 81b77f62e 2efde111cd` fails. It adds new
target names (`ios-static-arm64`, `ios-sim-static-arm64`, `darwin-static-*`) and merges onto
`2efde111cd` with no conflict. The fork keeps its own static iOS/Android/darwin-static arms this time.
Upstream's release `runtime-2efde111cd...` exists (published 2026-12-20T17:36:57Z, 16 assets).

## 1. Conflicts

An earlier probe listed 4 files. `git merge-tree --write-tree origin/research/multi-platform-rust-core
2efde111cd` (tree `fcf645b8a`) reports 9, and one silent duplicate outside the markers. Line numbers
below are in the merge-tree output (`git show fcf645b8a:<path>`), so they match what `git merge`
leaves on disk.

Root cause for 8 of 9: the fork carried an earlier version of wasm32-eh (`9d1838407` "Pin the emsdk
version per wasm target" and its follow-ups) and upstream merged the reworded #159 version. General
rule: take upstream's text for everything #159 introduced (it is the fork's own PR in its accepted
shape, so the fork delta shrinks), keep the fork's static-mobile code.

| File | Fork side | Upstream side | Resolution |
|---|---|---|---|
| `docs/embedpdf/fork-ledger.md:736-773` | new rule `### mobile-static` (fork tip `docs/embedpdf/fork-ledger.md:724`) | new rule `### wasm-exceptions` (`2efde111cd:docs/embedpdf/fork-ledger.md:724`) | Both rules. Upstream's `wasm-exceptions` text verbatim first (keeps upstream's region identical), then the fork's `mobile-static`, then `release-contents`. The rest of the ledger auto-merges (upstream's `save-security`, `rust-free-build`, `mobile-targets` edits). |
| `patches/embedpdf-runtime/wasm/config-eh.gn` (add/add, 2 blocks: `:3-22`, `:34-52`) | long header comment; `-sWASM_LEGACY_EXCEPTIONS=0` in cflags and an explicit ldflags list with it (fork `config-eh.gn:24-40`) | short header; cflags `-fwasm-exceptions -sSUPPORT_LONGJMP=wasm`; `ldflags = cflags` (`2efde111cd:patches/embedpdf-runtime/wasm/config-eh.gn:15-19`) | Take upstream's whole file (`git checkout 2efde111cd -- patches/embedpdf-runtime/wasm/config-eh.gn`). The only behavioural difference: archive objects are legacy-EH encoded; upstream's ledger rule says the program's link translates them with `-sWASM_LEGACY_EXCEPTIONS=0`. The viewer's link already passes that flag (`W:packages/engine/runtime/build/compile.esm.sh:42`). Cost: the wasm32-eh archive bytes change and the standard-EH output must be re-proved (see verification). Also update the comment at `W:packages/engine/runtime/build/compile.esm.sh:33-36` ("All three flags are the fork's, in config-eh.gn"): after this, config-eh.gn carries two of them. Fallback if the EH check fails: keep the fork's file and note it in the ledger. |
| `scripts/embedpdf-runtime/apply-patches.sh:84-87` | empty | one comment line in the `wasm32-eh)` arm | Upstream's (adds the comment). Same code both sides. |
| `scripts/embedpdf-runtime/build-target.sh:23-33` | `EMSDK_VERSION_SH` var, `--check`, `EMSDK_VERSION=$(...)` | one `--check` call with upstream's comment | Upstream's hunk, AND delete the fork's now-dead `emsdk-version.txt` write at merged `build-target.sh:66-71`. Keep the fork's `if ! GN_ARGS=...; then exit 1; fi` at `:17-19` (no conflict). |
| `scripts/embedpdf-runtime/emsdk-version.sh` (add/add, 3 blocks: `:4-31`, `:37-69`, `:76-136`) | functions `emsdk_pin`, `emsdk_active`, `usage` | flat `case` | Upstream's whole file. Same pins (wasm32 3.1.72, wasm32-eh 4.0.0), same interface (`<target>`, `--check <target>`). |
| `scripts/embedpdf-runtime/tests/emsdk-version.test.sh` (add/add, `:5-166`) | also asserts build-target.sh checks emsdk before `ensure-deps.sh`, `apply-patches.sh`, `gn gen` (fork `:72-83`) | targets read from target-args.sh, no ordering check | Upstream's whole file. Cost: the ordering assertion is lost; upstream's `build-target.sh` still puts the check before `ensure-deps.sh`. If wanted, move that assertion into the fork-only `tests/fork-targets.test.sh`. |
| `scripts/embedpdf-runtime/package-target.sh:44-53` | `linuxmusl-*\|wasm32)` (fork already moved `android-*` to the static arm at `:32`) | upstream's shared `android-*` arm + `linuxmusl-*\|wasm32*)` | `linuxmusl-*\|wasm32*)` only; drop upstream's shared `android-*` arm (the fork's `darwin-static-* \| ios-* \| android-*` arm at `:32` matches first anyway). Android stays static: the 2026-12-17 Android-dynamic decision is not implemented on plugins `b4a7ff6d73` (`W:.github/workflows/release-fork-slices.yml:53-54` and `W:.github/workflows/release-runtime.yml:88` still take static `android-*` slices). |
| `package-target.sh` silent duplicate (no markers) | `EMSDK_METADATA` from `$OUT/emsdk-version.txt`, merged `:72-80` | `EMSDK_METADATA` from `emsdk-version.sh`, merged `:102-107` | Delete the fork's block `:72-80` (it would fail with "missing emsdk-version.txt" once build-target.sh stops writing it). Keep upstream's `:102-107`. Keep the fork's comment `:82-84` on skipped export checks. |
| `scripts/embedpdf-runtime/target-args.sh:29-34` | empty | 3-line comment in `wasm32 \| wasm32-eh)` arm | Upstream's comment; keep the fork's libyuv/emsdk comment that follows (`:41-44`). |
| `scripts/embedpdf-runtime/target-args.sh:168-176` | comment "everywhere except wasm ... prefix match" | comment "native server targets" | Fork's comment (it is true for the fork, which enables TLS globals on mobile too). Code line `[[ "$TARGET" != wasm32* ]]` is the same both sides. |
| `scripts/embedpdf-runtime/unapply-patches.sh:49-57` | comment | comment | Upstream's. |
| `scripts/embedpdf-runtime/unapply-patches.sh:68-74` | inline `echo; rm; rmdir` | `remove_copied_file "$src" "$dst"` | Upstream's (same effect, uses the existing helper). |

Auto-merged, check by eye: `.github/workflows/release-libpdfium.yml` (fork's `upstream-gate` repo guard
plus upstream's wasm32-eh row and emsdk install), `tests/target-args/wasm32-eh*.gn` (identical on both
sides), `patches/embedpdf-runtime/mac/build.patch` (upstream dropped its libc++abi hunk; the fork's
static targets don't apply it). Write `docs/embedpdf/syncs/<date>-2efde111c.md` as 12-14 wrote
`2026-12-14-4e1acb1cf.md`, and `check-fork-tags.py --base 2efde111cd --strict`.

## 2. Rust PNG (`e469786aa`)

No Rust toolchain is needed. Upstream runtime did not take the requirement: rule `rust-free-build`
(`2efde111cd:docs/embedpdf/fork-ledger.md:672-689`) keeps libpng (DEPS `checkout_libpng: True` at
`2efde111cd:DEPS:54`, libpng pinned at `0179a8074`, `2efde111cd:DEPS:195`), `sync-deps.sh` sets
`checkout_rust: False` (`2efde111cd:scripts/embedpdf-runtime/sync-deps.sh:38`), and the new upstream
Rust targets are gated on `enable_rust` (`2efde111cd:core/fxcodec/BUILD.gn:44-47`,
`2efde111cd:skia/BUILD.gn:59-62`, `:126`, `:406`; `testing/png_codec/BUILD.gn:11`). The sync report
`2efde111cd:docs/embedpdf/syncs/2026-12-19-fb13be4ab.md:7-9`, `:59-69` records the decision (dated
2026-12-19), and `:181-183` says release run 50633512089 built every upstream target without Rust,
wasm32-eh and musl included. Its "Proposed, not done" (`:230-232`) leaves a Rust plan for later and
says libpng security fixes now arrive only when we roll it ourselves.

Static Apple / duplicate Rust std: no new risk while `enable_rust` stays false, because the PDFium
archive then holds no Rust objects and only the fork engine's own Rust std is linked. The risk would
be real if `enable_rust` were ever turned on with `pdf_is_complete_lib=true`: Chromium's Rust std rlibs
(different rustc) would be absorbed into `libembedpdf.a` and collide with `epdf-uniffi`'s std
(`rust_begin_unwind`, `__rust_alloc*`, `rust_eh_personality`). The upstream fork's static targets (ios,
android, darwin-static) were NOT in run 50633512089 (upstream builds shared mobile), so the fork's
static gn args on the S23 tree are unproven until we build them.

Second Apple change in S23 (not Rust): buildtools `2ecc5e5` asserts Apple builds use the system
libc++abi (report `:133-139`). The fork's iOS and darwin-static args already set
`use_custom_libcxx=false`, so they use the SDK's libc++ and libc++abi; expected no effect, unverified.
The build roll (build `25b83e4e2` to `ea8025d38`, `DEPS:100`) may move
`build/toolchain/apple/toolchain.gni`, which the fork's `patches/embedpdf-runtime/mac/system-lto.patch`
edits; this was not checked (the new `build/` revision is not fetched locally).

Recommendation: keep `rust-free-build`, prove it per slice.

Verification. Dev container (use a throwaway linux/amd64 `debian:trixie` container as 12-14 did,
`W:docs/research/upstream-catchup-2026-12-14/scripts/build-c1214.sh`; whether Chromium's
toolchain runs on the arm64 dev container was not checked):
```
bash scripts/embedpdf-runtime/tests/target-args.test.sh
bash scripts/embedpdf-runtime/tests/fork-targets.test.sh
bash scripts/embedpdf-runtime/tests/emsdk-version.test.sh
python3 scripts/embedpdf-runtime/tests/write-manifest.test.py
python3 scripts/embedpdf-runtime/check-fork-tags.py --base 2efde111cd --strict
TARGETS="wasm32-eh wasm32 linux-arm64 android-arm64" scripts/build-c1214.sh   # copied, BRANCH updated
for t in wasm32-eh wasm32 linux-arm64 android-arm64; do
  gn args out/embedpdf-runtime/$t --list --short | grep -E '^(enable_rust|enable_rust_cxx|pdf_enable_rust_bmp|pdf_enable_rust_jpeg) '   # all false
  grep -c libpng_sources out/embedpdf-runtime/$t/.ninja_log                       # > 0
done
llvm-nm --defined-only out/embedpdf-runtime/android-arm64/obj/libembedpdf.a | grep -cE ' _?png_'      # > 0 (12-14: 320)
llvm-nm out/embedpdf-runtime/android-arm64/obj/libembedpdf.a | grep -E '__rust_|rust_begin_unwind|rust_eh_personality|_ZN3std|_ZN4core'   # empty
llvm-nm out/embedpdf-runtime/android-arm64/obj/libembedpdf.a | grep -c 'std::__Cr\|__Cr'               # 0
```
Mac (host-only): `ensure-deps.sh` then `apply-patches.sh darwin-static-arm64` (proves `system-lto.patch`
on the new `build/`), then build `ios-arm64`, `ios-sim-arm64`, `darwin-static-arm64` with
`W:docs/research/upstream-catchup-2026-12-14/scripts/ios-arm64-mac.sh` (copied, target param), the
same `gn args`/`nm` checks with the Rust toolchain's `llvm-nm`. Then the link proof: the 12-18 plan's
CU-C11 Step 1 (`scripts/cu-c9/framework.sh`, `EMBEDPDF_PREBUILT_ENGINE=local`, `EMBEDPDF_NM` set) with
`LIB_ROOT` pointing at the new slices instead of the release-fork-slices artifacts, then `swift test`
on iOS simulator, macOS arm64 and x86_64. A duplicate-symbol or libc++abi problem shows at that link.

## 3. Exports and the Rust side

`git diff 4e1acb1cf 2efde111cd -- public/` touches 3 headers. The fork has no own changes under
`public/` (`git diff --stat 4e1acb1cf origin/research/multi-platform-rust-core -- public/` is empty).
- `public/fpdfview.h`: adds `#include <stdint.h>`, typedef `FPDF_ENTROPY_SOURCE`, and export
  `FPDF_SetEntropySource(FPDF_ENTROPY_SOURCE)` with an `EmbedPDF(save-security)` note
  (`2efde111cd:public/fpdfview.h:368-400`). The only new export.
- `public/epdf_signature.h`: comment-only for `EPDFDoc_GetRevision` (`out_end` is past the line
  ending after `%%EOF`, or just past `%%EOF` when none follows) and for WHOLE_REVISION coverage.
- `public/fpdf_annot.h`: `FPDFAnnot_GetFormFieldFlags` reflowed onto one line, same prototype.

Expected export diff (`W:docs/research/upstream-catchup-2026-12-14/scripts/lib-exports.sh` old 12-14
archive vs new): added `FPDF_SetEntropySource`, removed none; FPDF 433 to 434, EPDF 605 unchanged.
Upstream's report: 1234 exports on darwin, C API check 605 functions in 24 headers (report `:149-159`).
Also run `runtime-verify.sh` and `header-proto.py` from the same scripts dir: one prototype added, none
changed.

How plugins picks exports up:
- `crates/pdfium-sys/build.rs:33-35` bindgen allowlists `^(FPDF|EPDF|FORM|PDFiumExt_).*` functions and
  `^(FPDF|...)` types, so `FPDF_SetEntropySource` and `FPDF_ENTROPY_SOURCE` appear automatically.
  `crates/build-support/src/lib.rs:342-353` only checks a floor of 600 functions. No Rust change needed.
- Wasm: `W:packages/engine/runtime/scripts/build-target.sh:13` runs `generate-functions.mjs`, whose
  list feeds `-sEXPORTED_FUNCTIONS` (`W:packages/engine/runtime/build/compile.esm.sh:110`) and
  `verify-wasm-abi.mjs` (`compile.esm.sh:140`). Automatic.
- `packages/engine/runtime/src/core/pdf-functions.generated.ts`: plugins' copy equals upstream
  `57832c36e4`'s; upstream `401af2f8db` adds `FPDF_SetEntropySource: (arg0: Ptr) => void` and its table
  row. The merge brings it with no conflict.
- PR #1215 (`1f7eea79ef`, `W:packages/engine/runtime/build/generate-functions.mjs:120-128` after
  merge): `uint64_t` resolved to `unsigned long` on LP64 Linux and was typed i32. Plugins' checked-in
  table already says `bigint` for the only by-value `uint64_t` parameters
  (`EPDFAttachment_ExtractFile`, `EPDFAttachment_ExtractFileToOwnedBuffer`,
  `W:packages/engine/runtime/src/core/pdf-functions.generated.ts:200-201`), so the fix changes nothing
  in the output; it makes regenerating in the Linux container give the same file. No fork change to
  that script (`git diff 57832c36e4 b4a7ff6d73 -- .../generate-functions.mjs` empty).
- .NET parity pins the sha256 of `pdf-functions.generated.ts`
  (`W:tooling/dotnet-parity/run.mjs:362-366`, `W:tooling/dotnet-parity/fixtures/generate.mjs:153-154`):
  regenerate the parity fixtures after the merge.

`FPDF_SetEntropySource`: no Rust change required. No Rust code calls `FX_Random` or sets a source;
with no source set, the fork's `EPDF_FillSecureRandom` behaves as before (OS source), per
`save-security` (`2efde111cd:docs/embedpdf/fork-ledger.md:218-244`). Optional: a `pdfium` safe wrapper
is not needed for parity (upstream viewer TS does not call it; `git diff 57832c36e4 401af2f8db` only
adds the generated table entry). `crates/plugin-conformance/src/scenario.rs:559-600` "case entropy" is
the UUID source, unrelated.

`EPDFDoc_GetRevision` %%EOF change. Rust users: `crates/pdfium/src/signature.rs:86-93` (wrapper,
returns `(end, xref)` as-is, no assumption), `crates/pdfium/tests/signature.rs:30-32` (only checks
`[0,end)` starts with `%PDF-`). Must change:
- `crates/plugins/signature/src/ffi/records.rs:201` doc comment "just past the revision's `%%EOF` line
  ending" becomes "just past the line ending after `%%EOF`, or just past `%%EOF` when the file ends
  there" (UniFFI doc, so it reaches Swift/Kotlin/.NET docs).
- Port upstream `16fe0402d5` (#1272): two new cases in `packages/engine/core/src/conformance/
  runSignatureConformance.ts` ("sign: a file that ends at "%%EOF" with no line ending is signed",
  "sign: a saved edit of such a file keeps its revisions, and is signed after") into
  `crates/epdf-engine/tests/signature_sign.rs`, which mirrors that suite (`signature_sign.rs:8`).
  Upstream also added `cloudpdf/engine/test/signatures-cloud.test.ts` (not ported).
- No Rust code or test found that assumes a byte after `%%EOF`: every fixture writer emits
  `%%EOF\n` (e.g. `crates/pdfium/src/page_list.rs:251`, `crates/plugins/stamp/src/blank_library.rs:25`,
  `crates/epdf-capi/tests/common/mod.rs:141`, many `crates/epdf-engine/tests/*.rs`), which keeps
  the old `end`. `crates/plugins/signature-core/src/judgement.rs:375` `whole_revision` compares
  ByteRange ends to revision ends from the runtime, so a ByteRange ending at `%%EOF` now judges
  whole-revision through the runtime; no Rust edit, covered by the ported tests.

## 4. Release steps (copy of the 12-14 runtime job, adapted)

12-18 plan says "no runtime job" (`W:docs/superpowers/plans/2026-12-18-upstream-catchup.md:53-54`);
that changes. 12-14 shape: `W:docs/superpowers/plans/2026-12-14-upstream-catchup.md:155` (branch row),
`:166-174` (CU-C1 runtime), `:245-250` (Swift slices), `:257-263` (pushes/release), `:267-270`
(cleanup); record in `W:docs/research/upstream-catchup-2026-12-14/reports/CU-C1.md`.

- Runtime task (new, before the viewer merge): branch `catchup/2026-12-18-runtime` from `97f36fbb2` in
  a container clone; `git merge --no-ff 2efde111cd`; resolve per section 1; sync note; script tests;
  smoke builds per section 2 (container: wasm32-eh, wasm32, linux-arm64, android-arm64; Mac: ios-arm64,
  darwin-static-arm64); export diff per section 3; `pdfium-sys` probe on linux and wasm32-eh
  (`pdfium-sys-check.sh`, `pdfium-sys-wasm32-eh-check.sh` from the 12-14 scripts dir); prove standard EH
  on the wasm32-eh payload (`tooling/wasm-eh-check`, Firefox included). Bring to host by bundle.
- Viewer merge: `scripts/sync-upstream.sh --from upstream-401af2f8db --runtime-commit <runtime merge>`
  (replaces `--runtime-commit 97f36fbb2` in 12-18 CU-C1 Step 1).
  `packages/engine/runtime/engine-runtime-build.json` takes upstream's (it names embedpdf/runtime's
  `2efde111cd` shared archives for the Node desktop packages); plugins already lives with that sha
  differing from its gitlink (it said `4e1acb1cf` while the gitlink was `97f36fbb2`).
- Payloads rebuilt by the train, nothing published by hand: fork slices via `release-fork-slices.yml`,
  cached per runtime-src commit, so all rebuild: `slices-apple` (ios-arm64, ios-sim-arm64,
  darwin-static-arm64, darwin-static-x64), `slices-eh` (wasm32-eh), `slices-runtime` (linux-arm64,
  android-arm64, android-x64, wasm32) (`W:.github/workflows/release-train.yml:323-339`); then the
  runtime manifest of exactly five targets (`W:.github/workflows/release-runtime.yml:88`, `:208`), the
  wasm payload (`release-payload.yml`), the Apple engine (`release-apple.yml`), Android
  (`release-android.yml`), .NET (`release-dotnet.yml`). Every engine hash changes with the gitlink, so
  CU-C12 re-pins .NET and Android until `check-dotnet-engine.sh` and `check-android-engine.sh` exit 0
  (as 12-14 CU-C10).
- Push order (on go-ahead only, D-5): runtime branch to `origin/research/multi-platform-rust-core`
  first (a fast-forward of `97f36fbb2`; no force push), because `release-fork-slices.yml:139-150`
  fetches runtime-src at the gitlink; then plugins to `fork`; then the train.
- Cleanup: add `catchup/2026-12-18-runtime` and the runtime build container/volume to CU-C13.

## 5. Estimate

Runtime merge and resolution 2 h; container gclient sync for the S23 DEPS roll plus four smoke builds
3 to 4 h; Mac ios-arm64 and darwin-static builds plus patch check 1.5 h; Apple engine link and three
Swift runs 2 h (partly overlaps CU-C11); Rust side (doc comment, two ported signature tests, parity
fixture regen) 2 h; EH proof 1 h. About 1.5 days added to the 18-day plan. Risk that grows it:
`system-lto.patch` not applying on the rolled `build/`, or a fork static slice failing on S23's
toolchain roll, each about half a day.

## Not verified

- Whether `mac/system-lto.patch` applies on `build` `ea8025d38` (not fetched locally).
- Whether buildtools `2ecc5e5`'s libc++abi assert passes `gn gen` with the fork's static Apple args.
- Whether the fork's static ios/android/darwin-static targets build on the S23 tree (upstream CI built
  only its shared mobile targets).
- Whether upstream's legacy-encoded wasm32-eh archive, linked with `-sWASM_LEGACY_EXCEPTIONS=0`, gives
  a payload with no legacy `try` (upstream's ledger says so; not run here).
- Whether Chromium's toolchain builds in the arm64 dev container (12-14 used amd64).
- No build or test was run; all of the above is from git objects and file reads.
