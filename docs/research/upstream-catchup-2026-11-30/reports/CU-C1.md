# CU-C1: runtime fork merge and PDFium libraries

The runtime fork branch `catchup/2026-11-30-runtime` (`571ae44f46df1e02b06d0c2823e5370d4bd47521`)
merges upstream runtime `a0b1daa34` into `9472117ed` with no conflicts. It is a local branch in the
container's `/workspaces/runtime` and in `/Users/andrew/repos/embed-pdf-runtime`, and is not pushed.
Neither built library changes an export: both export diffs are empty, as the plan expected. Both
libraries load and answer in the `pdfium-sys` probe. Decisions are in
[`../decisions/CU-C1.md`](../decisions/CU-C1.md); the container is described in
[`CU-C2.md`](CU-C2.md#container-layout).

## Commits

| Repository | Branch | Commit | Summary |
|---|---|---|---|
| runtime fork | `catchup/2026-11-30-runtime` | `571ae44f4` | Merge embedpdf/runtime `a0b1daa34` into research/multi-platform-rust-core |
| viewer | `research/catchup-2026-11-30-plugins` | the commit that adds this file | CU-C1, CU-C2 and CU-C3 records and scripts |

## Runtime merge

`git merge --no-ff a0b1daa34` on `9472117ed`, in the container's blobless clone of the fork
(CU-C1-D1). Upstream brought 21 commits (14 non-merge) since `7f399f838`: embedpdf/runtime #134 to
#138. Git merged `docs/embedpdf/fork-ledger.md` on its own; upstream's #138 also adds
`docs/embedpdf/syncs/2026-11-30-31e80351ba.md`. `scripts/runtime-verify.sh` confirms both parents
are ancestors of the merge.

The fork delta is the same 27 files before and after (`7f399f838..9472117ed` and
`a0b1daa34..571ae44f4`), 1,305 insertions and 112 deletions both times, and the two diffs are
identical once `index` and `@@` lines are dropped. Upstream `a0b1daa34` still has no Android branch
in `core/fxcrt/epdf_secure_random.cpp`, so the fork's `IS_ANDROID` lines stay.
`check-fork-tags.py --base a0b1daa34` exits 0 and reports the same 2 untagged blocks as before
(lines 16 and 41 of that file). The fork's `tests/emsdk-version.test.sh` and
`tests/target-args.test.sh` pass, and their logs hash the same as 2026-11-27's (`4e11ce45`,
`d485a117`).

### Export diff

| Library | Old | New | `EPDF` | `FPDF` |
|---|---|---|---|---|
| linux-arm64 `.so` | upstream release `7f399f838` | upstream release `a0b1daa34` | 604 to 604 | 433 to 433 |
| wasm32-eh `.a` | fork build `9472117ed` | fork build `571ae44f4` | 604 to 604 | 433 to 433 |

`scripts/lib-exports.sh` lists nothing added and nothing removed for either library. The header
scan in `runtime-verify.sh` agrees: 636 `EPDF` and 477 `FPDF` names declared in `public/*.h` at all
four commits, none added or removed. The only `public/` change in the range is the comment in
`public/epdf_annot.h` describing #135 (every widget kind now gets a new appearance stream on
redraw). That is a behaviour change with no export change; CU-C5 meets it through the #1184 undo
vectors.

## PDFium libraries

| Target | Source | Archive sha256 | Container | Host copy |
|---|---|---|---|---|
| `linux-arm64` | upstream release `runtime-a0b1daa34cedf84be3253fff14bc665b5ff482a0` (CU-C1-D3) | `7b41163dfdb7d8374b3431dc016a0afd9c0eac1477f2c6fc6ec8dc538b18cf94`, the value upstream `2011f746d` pins in `packages/engine/runtime/engine-runtime-build.json` | `/workspaces/pdfium/archives/libembedpdf-runtime-linux-arm64-a0b1daa34.tar.gz` | none needed: the release is public |
| `wasm32-eh` | fork build of `571ae44f4`, emsdk 4.0.0 | `48291fa3a9c23657f3bf6cd1af06e61fa597ec26af23dc95ea2a06401ff3b8ee` | `/workspaces/pdfium/archives/libembedpdf-runtime-wasm32-eh-571ae44f4.tar.gz` | `/Users/andrew/repos/embed-pdf-runtime-builds/c1130-571ae44f4/` (with `SHA256SUMS`, build script and logs) |

The wasm32-eh archive's `BUILD-METADATA.json` names `571ae44f46df1e02b06d0c2823e5370d4bd47521`
and `emsdkVersion` `4.0.0`. It was built in `embedpdf-runtime-build-c1130` (`debian:trixie`,
linux/amd64) by `scripts/build-wasm32-eh.sh` (CU-C1-D4), first attempt: 142 s dependency sync, 246 s
build, 1 s packaging. `/workspaces/wasm32-eh-pin.json` (copy in `scripts/wasm32-eh-pin.json`)
points `fetch-libpdfium.sh wasm32-eh` at the local archive. The previous pair (linux-arm64
`7f399f838`, wasm32-eh `9472117ed`, the latter copied from
`/Users/andrew/repos/embed-pdf-runtime-builds/c1127-9472117ed/`) is under `/workspaces/pdfium/prev/`
for the diff and the baseline.

### Both libraries load

The probe crate `scripts/cu-c1-probe/` is 2026-11-27's with a new comment and test name (CU-C1-D5).
Its one test makes a document and a page, reads `EPDFDoc_GetDrawings` (0), makes a stamp and reads
`EPDFAnnot_GetDrawing`, `EPDFAnnot_HasMKIcon`, `EPDFAnnot_GetMKIcon` and `EPDFAnnot_ClearMKIcon` (all
0), then calls `EPDFText_GetPageGeometry` on an empty text page (0).

| Library | How it ran | Result |
|---|---|---|
| linux-arm64 | native test binary; `ldd` resolves `libembedpdf.so` to `/workspaces/pdfium/lib/linux-arm64/lib/` | 1 passed |
| wasm32-eh | `pdfium-sys` built for `wasm32-unknown-emscripten`, probe linked with emcc 4.0.0 (`/opt/emsdk-eh`) against `libembedpdf.a` with `-fwasm-exceptions`, run under node | 1 passed |

`pdfium-sys`'s generated bindings have 1,070 functions, as at 2026-11-27. `pdfium-sys` itself still
has 0 tests.

## Evidence

Logs are in `/workspaces/logs/CU-C1/` in the container; the build's own logs are in the host copy
folder above. Hashes are sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Ancestry, fork delta, Android branch, header exports | `bash scripts/runtime-verify.sh` in `/workspaces/runtime` | 0 | `CU-C1-runtime-verify.log` | `45f371f2` |
| emsdk pin test | `bash scripts/embedpdf-runtime/tests/emsdk-version.test.sh` | 0 | `CU-C1-emsdk-version.test.log` | `4e11ce45` |
| target args test | `bash scripts/embedpdf-runtime/tests/target-args.test.sh` | 0 | `CU-C1-target-args.test.log` | `d485a117` |
| Fork tag check | `python3 scripts/embedpdf-runtime/check-fork-tags.py --base a0b1daa34…` | 0 | `CU-C1-check-fork-tags.log` | `344f6f28` |
| linux-arm64 export diff | `bash scripts/lib-exports.sh <7f399f838 .so> <a0b1daa34 .so>` | 0 | `CU-C1-exports-linux-arm64.log` | `08a17f2e` |
| wasm32-eh export diff | `bash scripts/lib-exports.sh <9472117ed .a> <571ae44f4 .a>` | 0 | `CU-C1-exports-wasm32-eh.log` | `728feed4` |
| wasm32-eh build | `heavy-build.sh CU-C1-wasm32eh -- docker exec embedpdf-runtime-build-c1130 bash /work/in/build.sh` | 0 | host `c1130-571ae44f4/wasm32-eh-run.out` | |
| `pdfium-sys` and probe, linux-arm64 | `bash scripts/pdfium-sys-check.sh /workspaces/wt/CU-C2 /workspaces/wt/CU-C1-probe` | 0 | `CU-C1-pdfium-sys-linux-arm64.log` | `747d3b0c` |
| `pdfium-sys` and probe, wasm32-eh | `bash scripts/pdfium-sys-wasm32-eh-check.sh /workspaces/wt/CU-C2 /workspaces/wt/CU-C1-probe` | 0 | `CU-C1-pdfium-sys-wasm32-eh.log` | `e4172c3c` |
| Host copy of the archive | `shasum -a 256 -c SHA256SUMS` | 0 | (output `OK`) | |

## Known gaps

The runtime branch is local only, so `runtime-src` at `571ae44f4` names a commit GitHub doesn't
have until the push the plan's D-4 holds for the user. linux-arm64 comes from upstream's release,
not the merge (CU-C1-D3). The wasm32 (non-EH) library comes from upstream's release through the
checkout's pin.

## Cleanup

Removed: container `embedpdf-runtime-build-c1130` and volume `embedpdf-runtime-build-c1130-work`,
after `docker inspect` showed only that volume and the read-only input folder mounted and the host
copy passed `shasum -c`; the input folder and the viewer bundle in the session scratchpad. Kept: the
`debian:trixie` image, `/Users/andrew/repos/embed-pdf-runtime-builds/c1130-571ae44f4/`, and
`/workspaces/bundles/runtime-catchup-2026-11-30.bundle` (the merge commit alone, 2 KB). No worktree
was added to `/Users/andrew/repos/embed-pdf-runtime`; its checkout was not switched.
