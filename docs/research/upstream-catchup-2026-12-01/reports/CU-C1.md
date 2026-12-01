# CU-C1: runtime fork merge and PDFium libraries

The runtime fork branch `catchup/2026-12-01-runtime` (`b1b66a3f957ba1f3a70130d5d5b7770a020be7d5`)
merges upstream runtime `42f70f654` into `571ae44f4` with no conflicts, to tree `84111413e`, the tree
the plan's probe predicted. It is a local branch in the container's `/workspaces/runtime` and in
`/Users/andrew/repos/embed-pdf-runtime`, and is not pushed. Both built libraries add exactly one
export, `EPDFForm_HasFieldValuesList`, and remove none. Both load and answer in the `pdfium-sys`
probe. Decisions are in [`../decisions/CU-C1.md`](../decisions/CU-C1.md); CU-C0 is in
[`CU-C0.md`](CU-C0.md).

The plan says nothing is removed or renamed, which holds, but it misses a changed prototype:
runtime#139 adds a parameter to an existing export.

```c
EPDFForm_AttachWidget(FPDF_DOCUMENT document, uint32_t field_objnum, uint32_t widget_objnum,
                      FPDF_BYTESTRING on_state, FPDF_WIDESTRING export_value, uint32_t split_objnum);
```

`export_value` is new, between `on_state` and `split_objnum`. A name diff can't see this, so
`scripts/public-protos.py` now compares every `FPDF_EXPORT` prototype in `public/*.h`: 1,082 before,
1,083 after, one added, this one changed. The Rust caller at
`crates/pdfium/src/form_write.rs:199` passes five arguments and will not compile against the new
bindings. CU-C2 has to pass a sixth (`ptr::null()` keeps the old meaning, as upstream's TS does in
`packages/engine/services/src/features/signature/internal/timestampField.ts:59` at `7b7201308`). The
TS side arrives with the merge: `pdf-functions.generated.ts` at `7b7201308` already has six
arguments.

## Commits

| Repository | Branch | Commit | Summary |
|---|---|---|---|
| runtime fork | `catchup/2026-12-01-runtime` | `b1b66a3f9` | Merge embedpdf/runtime 42f70f654 into research/multi-platform-rust-core |
| viewer | `research/catchup-2026-12-01-plugins` | the commit that adds this file | CU-C0 and CU-C1 records and scripts |

## Runtime merge

`git merge --no-ff 42f70f654` on `571ae44f4`, in the container's blobless clone of the fork
(CU-C1-D1). Upstream brought 4 commits (3 non-merge) since `a0b1daa34`, all runtime#139:
`d3eb3513d`, `ead95f3a8`, `7fb0b9631`. They touch 12 files, none of them among the fork's 27, and
the merge adds 874 lines and removes 37 against `571ae44f4`. `scripts/runtime-verify.sh` confirms
both parents are ancestors of the merge.

The fork delta is the same 27 files before and after (`a0b1daa34..571ae44f4` and
`42f70f654..b1b66a3f9`), 1,305 insertions and 112 deletions both times, and the two diffs are
identical once `index` and `@@` lines are dropped. Upstream still has no Android branch in
`core/fxcrt/epdf_secure_random.cpp`, so the fork's `IS_ANDROID` lines stay.
`check-fork-tags.py --base 42f70f654…` exits 0 and reports the same 2 untagged blocks as 2026-11-30
(lines 16 and 41 of that file). The fork's `tests/emsdk-version.test.sh` and
`tests/target-args.test.sh` pass, and their logs hash the same as 2026-11-30's (`4e11ce45`,
`d485a117`).

### Export diff

| Library | Old | New | `EPDF` | `FPDF` | Added | Removed |
|---|---|---|---|---|---|---|
| linux-arm64 `.so` | upstream release `a0b1daa34` | upstream release `42f70f654` | 604 to 605 | 433 to 433 | `EPDFForm_HasFieldValuesList` | none |
| wasm32-eh `.a` | fork build `571ae44f4` | fork build `b1b66a3f9` | 604 to 605 | 433 to 433 | `EPDFForm_HasFieldValuesList` | none |

The header scan in `runtime-verify.sh` agrees: 636 `EPDF` names at `a0b1daa34` and `571ae44f4`, 637
at `42f70f654` and `b1b66a3f9`, 477 `FPDF` at all four. Besides the prototype above, `public/epdf_form.h`
documents two behaviour changes: `EPDFForm_AttachWidget` on a toggle field whose values come from
`/Opt` gives the new widget its own `/Opt` entry (an empty `export_value` fails), and
`EPDFForm_DetachWidget` drops the widget's entry so the widgets after it keep their values. CU-C3
meets both through the form vectors.

## PDFium libraries

| Target | Source | Archive sha256 | Container | Host copy |
|---|---|---|---|---|
| `linux-arm64` | upstream release `runtime-42f70f65428f01d2918dcdf6af188667cf33c3ab` (CU-C1-D3) | `90deed320e963acf644593b0806fb55089ec74dabace73233282b9b15afa1af8`, the value upstream `7b7201308` pins | `/workspaces/pdfium/archives/libembedpdf-runtime-linux-arm64-42f70f654.tar.gz` | none needed: the release is public |
| `wasm32-eh` | fork build of `b1b66a3f9`, emsdk 4.0.0 | `31dfdb8c852c2e4ba6edb7c5c7a7beb2d657fc5dd6306504eed4e080df3cce95` | `/workspaces/pdfium/archives/libembedpdf-runtime-wasm32-eh-b1b66a3f9.tar.gz` | `/Users/andrew/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/` (with `SHA256SUMS`, build script and logs) |
| `wasm32-eh`, previous | fork build of `571ae44f4`, emsdk 4.0.0 (CU-C1-D4) | `58e91b4ced82f5f927675e5040716b8d1f117650d10f8586cad1c5610dd36d9b` | `/workspaces/pdfium/archives/libembedpdf-runtime-wasm32-eh-571ae44f4.tar.gz` | same folder |
| `linux-arm64`, previous | upstream release `runtime-a0b1daa34…` | `7b41163dfdb7d8374b3431dc016a0afd9c0eac1477f2c6fc6ec8dc538b18cf94` | `/workspaces/pdfium/archives/libembedpdf-runtime-linux-arm64-a0b1daa34.tar.gz` | none needed |

Each wasm32-eh archive's `BUILD-METADATA.json` names its full commit and `emsdkVersion` `4.0.0`.
Both were built in `embedpdf-runtime-build-c1201` (`debian:trixie`, linux/amd64) by
`scripts/build-wasm32-eh.sh`, first attempt each. The merge: 98 s dependency sync, 173 s build, 1 s
packaging. The `571ae44f4` build ran next in the same tree, so ninja rebuilt only what the checkout
changed (6 s). Its archive hashes differ from 2026-11-30's `48291fa3…` for the same commit, because
`BUILD-METADATA.json` carries a `createdAt` time; the export list is what the diff compares.

The 2026-11-30 host copy `c1130-571ae44f4/` that report lists as kept is gone, which is why
`571ae44f4` was rebuilt (CU-C1-D4). `/workspaces/wasm32-eh-pin.json` (copy in
`scripts/wasm32-eh-pin.json`) points `fetch-libpdfium.sh wasm32-eh` at the merge's archive and
`/workspaces/wasm32-eh-pin-571ae44f4.json` at the previous one, for CU-C2's baseline worktree.

### Both libraries load

The probe crate `scripts/cu-c1-probe/` is 2026-11-30's with two calls added (CU-C1-D5): it loads a
form model from the new document (0 fields), asks `EPDFForm_HasFieldValuesList(model, 0)` (0), and
calls the six-argument `EPDFForm_AttachWidget` with object number 0 (0).

| Library | How it ran | Result |
|---|---|---|
| linux-arm64 | native test binary; `ldd` resolves `libembedpdf.so` to `/workspaces/pdfium/lib/linux-arm64/lib/` | 1 passed |
| wasm32-eh | `pdfium-sys` built for `wasm32-unknown-emscripten`, probe linked with emcc 4.0.0 (`/opt/emsdk-eh`) against `libembedpdf.a` with `-fwasm-exceptions`, run under node | 1 passed |
| wasm32-eh `571ae44f4`, negative control | the same probe linked against the previous `libembedpdf.a` | link fails, exit 101: `function signature mismatch: EPDFForm_AttachWidget` and `undefined symbol: EPDFForm_HasFieldValuesList` |

`pdfium-sys`'s generated bindings have 1,071 functions, one more than 2026-11-30's 1,070, for both
targets. They come from the archive's headers, so `EPDFForm_HasFieldValuesList` and the new
`EPDFForm_AttachWidget` prototype are already in them; nothing in `crates/pdfium-sys` needed a
change for this check. `pdfium-sys` itself still has 0 tests.

## Container

What CU-C0 and CU-C1 left in `embed-pdf-catchup1201` (volume `embedpdf-catchup1201` at `/workspaces`):

| Path | Contents |
|---|---|
| `/workspaces/embed-pdf-viewer` | Viewer clone (CU-C0), detached at `8981b9b5d`; branches `catchup/upstream-7b7201308`, `research/catchup-2026-12-01-plan`, `research/multi-platform-rust-core-impl-plugins`, `research/catchup-2026-12-01-plugins` |
| `/workspaces/wt/CU-C2` | Worktree on `research/catchup-2026-12-01-plugins`, at the records commit. Not prepped: no `pnpm install`, no PDFium fetched into the checkout. |
| `/workspaces/runtime` | Runtime fork, blobless clone of `https://github.com/MFB-Technologies-Inc/embed-pdf-runtime.git` (remote `fork`), remote `upstream` (embedpdf/runtime) with tags `runtime-42f70f654…` and `runtime-a0b1daa34…`. Branch `catchup/2026-12-01-runtime` at `b1b66a3f9` checked out. |
| `/workspaces/wt/CU-C1-probe` | The probe crate |
| `/workspaces/scripts/` | Every CU-C1 file of `scripts/` here. The clang shim and the prep scripts are not copied yet; CU-C2 brings them. |
| `/workspaces/pdfium/archives/` | The four archives in the table above |
| `/workspaces/pdfium/lib/{linux-arm64,wasm32-eh}`, `/workspaces/pdfium/prev/{linux-arm64,wasm32-eh}` | The new and previous pairs extracted. `PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib`. |
| `/workspaces/wasm32-eh-pin.json`, `/workspaces/wasm32-eh-pin-571ae44f4.json` | Pins for the two local wasm32-eh archives |
| `/workspaces/target` | The one `CARGO_TARGET_DIR`, holding only the `pdfium-sys` and probe builds |
| `/workspaces/logs/CU-C0/`, `/workspaces/logs/CU-C1/` | Logs |
| `/workspaces/bundles/` | `runtime-catchup-2026-12-01.bundle` (the merge commit alone, 766 bytes), `catchup-2026-12-01-plugins-records.bundle` (this commit) |

## Evidence

Logs are in `/workspaces/logs/CU-C1/` in the container; the builds' own logs are in the host copy
folder above. Hashes are sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Ancestry, fork delta, Android branch, header exports, prototypes | `bash scripts/runtime-verify.sh` in `/workspaces/runtime` | 0 | `CU-C1-runtime-verify.log` | `e91870ee` |
| emsdk pin test | `bash scripts/embedpdf-runtime/tests/emsdk-version.test.sh` | 0 | `CU-C1-emsdk-version.test.log` | `4e11ce45` |
| target args test | `bash scripts/embedpdf-runtime/tests/target-args.test.sh` | 0 | `CU-C1-target-args.test.log` | `d485a117` |
| Fork tag check | `python3 scripts/embedpdf-runtime/check-fork-tags.py --base 42f70f654…` | 0 | `CU-C1-check-fork-tags.log` | `0e9a9696` |
| linux-arm64 export diff | `bash scripts/lib-exports.sh <a0b1daa34 .so> <42f70f654 .so>` | 0 | `CU-C1-exports-linux-arm64.log` | `972a6f8e` |
| wasm32-eh export diff | `bash scripts/lib-exports.sh <571ae44f4 .a> <b1b66a3f9 .a>` | 0 | `CU-C1-exports-wasm32-eh.log` | `76f6c2c1` |
| wasm32-eh build, merge | `heavy-build.sh CU-C1-wasm32eh -- docker exec embedpdf-runtime-build-c1201 bash /work/in/build.sh` | 0 | host `c1201-b1b66a3f9/wasm32-eh-run.out` | |
| wasm32-eh build, `571ae44f4` | the same with `BRANCH=571ae44f4… LOGDIR=/work/logs-571ae44f4` | 0 | host `c1201-b1b66a3f9/wasm32-eh-run-571ae44f4.out` | |
| `pdfium-sys` and probe, linux-arm64 | `bash scripts/pdfium-sys-check.sh /workspaces/wt/CU-C2 /workspaces/wt/CU-C1-probe` | 0 | `CU-C1-pdfium-sys-linux-arm64.log` | `c17f3587` |
| `pdfium-sys` and probe, wasm32-eh | `bash scripts/pdfium-sys-wasm32-eh-check.sh /workspaces/wt/CU-C2 /workspaces/wt/CU-C1-probe` | 0 | `CU-C1-pdfium-sys-wasm32-eh.log` | `d2724663` |
| Probe against the `571ae44f4` `.a` | `cargo test --target wasm32-unknown-emscripten --test load`, `RUSTFLAGS` naming `prev/wasm32-eh` | 101, as intended | `CU-C1-probe-negative-571ae44f4.log` | `172bf2b2` |
| Host copy of the archives | `shasum -a 256 -c SHA256SUMS` | 0 | (output `OK` twice) | |

## Scripts

`scripts/` holds 2026-11-30's `lib-exports.sh`, `pdfium-sys-check.sh` and `env.sh` with only their
header comment changed; `runtime-verify.sh` with this run's commits and a prototype step;
`build-wasm32-eh.sh` with this run's branch and tag and a `LOGDIR` variable;
`pdfium-sys-wasm32-eh-check.sh` counting the new export and counting with `grep -o`, because
bindgen wrote `bindings.rs` as one line and 2026-11-30's `grep -c` would count 1; the new
`public-protos.py`; the probe; and `wasm32-eh-pin.json`.

## Known gaps

The runtime branch is local only, so `runtime-src` at `b1b66a3f9` will name a commit GitHub doesn't
have until the user allows the push (D-3). linux-arm64 comes from upstream's release, not the merge
(CU-C1-D3). The wasm32 (non-EH) library comes from upstream's release through the checkout's pin.

## Cleanup

Removed: container `embedpdf-runtime-build-c1201` and volume `embedpdf-runtime-build-c1201-work`,
after `docker inspect` showed only that volume and the read-only input folder mounted and the host
copy passed `shasum -c`; the input folder and the 321 MB viewer bundle in the session scratchpad;
`/workspaces/target-negctl`, the negative control's target dir. Kept: the `debian:trixie` image,
`/Users/andrew/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/`, and both bundles under
`/workspaces/bundles/`. No worktree was added to `/Users/andrew/repos/embed-pdf-runtime`; its
checkout was not switched. Host free space: 692 GiB at the start, 681 GB at the end.
