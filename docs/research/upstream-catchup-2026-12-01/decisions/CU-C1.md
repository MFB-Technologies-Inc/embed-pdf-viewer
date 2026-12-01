# CU-C1 decisions

Decisions made while setting up the container (CU-C0), merging upstream runtime `42f70f654` into the
runtime fork and preparing the PDFium libraries (CU-C1). None is a Rust-only divergence.

## CU-C1-D1. Make the runtime merge in the container's clone, then bundle it to the host

Decision: `catchup/2026-12-01-runtime` was created from `571ae44f4` in `/workspaces/runtime`, a
blobless clone of `https://github.com/MFB-Technologies-Inc/embed-pdf-runtime.git`, and `git merge --no-ff 42f70f654` ran
there with the container's git identity. The merge alone (`runtime-catchup-2026-12-01.bundle`,
766 bytes) was fetched into `/Users/andrew/repos/embed-pdf-runtime` as a local branch of the same
name, as 2026-11-30 did (its CU-C1-D1).
Reason: the brief puts every job but Swift in the container and brings branches back as bundles.
Cost: none; the host clone gained one branch and no worktree, and its checkout was not switched.
Reverse: delete the branch in both places and merge again.

## CU-C1-D2. No fork ledger or sync note for this merge

Decision: the merge commit `b1b66a3f9` adds no `docs/embedpdf/syncs/` note and leaves
`docs/embedpdf/fork-ledger.md` as it was, as for `571ae44f4` (2026-11-30 CU-C1-D2).
Reason: the merge had no conflicts, upstream's 12 files do not overlap the fork's 27, and the fork
delta is the same before and after it (`runtime-verify.sh`).
Cost: the fork's own docs do not mention this merge; the commit message and this report do.
Reverse: add a note in a later commit on `catchup/2026-12-01-runtime`.

## CU-C1-D3. linux-arm64 PDFium from upstream's release, not a fork build

Decision: use `libembedpdf-runtime-linux-arm64-42f70f654.tar.gz` from upstream release
`runtime-42f70f65428f01d2918dcdf6af188667cf33c3ab` (sha256
`90deed320e963acf644593b0806fb55089ec74dabace73233282b9b15afa1af8`, the value upstream `7b7201308`
pins in `packages/engine/runtime/engine-runtime-build.json`), with `a0b1daa34`'s release archive
(`7b41163d…`) as the old side of the diff.
Reason: the release exists (`gh release view` listed its nine archives before use), and none of the
fork's 27 delta files changes a linux-arm64 library (2026-11-18 CU-C1-D3).
Cost: the linux-arm64 library is built from `42f70f654`, not from the merge.
Reverse: build linux-arm64 from `b1b66a3f9` with the fork's `build-target.sh`.

## CU-C1-D4. Build wasm32-eh twice, the merge and its fork parent

Decision: `scripts/build-wasm32-eh.sh` is 2026-11-30's with the branch, the upstream tag and a
`LOGDIR` variable changed. It ran once for `catchup/2026-12-01-runtime` and a second time, in the
same build container, for `571ae44f4`, to give the export diff and CU-C2's baseline worktree an old
wasm32-eh library.
Reason: 2026-11-30's report keeps the `571ae44f4` archive in
`/Users/andrew/repos/embed-pdf-runtime-builds/c1130-571ae44f4/`, but that folder no longer exists,
and neither the fork nor any other release carries a wasm32-eh archive for `571ae44f4` (the newest
is `af480d0ce`). Diffing against `9472117ed`'s archive, which still exists, would lean on
2026-11-30's finding that `9472117ed` and `571ae44f4` export the same names.
Cost: one more incremental build in the same container, a few minutes.
Reverse: delete the `571ae44f4` archive and diff against `c1127-9472117ed`.

## CU-C1-D5. The probe calls the new export and the changed prototype

Decision: `scripts/cu-c1-probe/tests/load.rs` keeps 2026-11-30's calls and adds
`EPDFForm_LoadModel`, `EPDFForm_CountFields`, `EPDFForm_HasFieldValuesList` and a six-argument
`EPDFForm_AttachWidget` with object number 0.
Reason: runtime#139 adds one export and gives `EPDFForm_AttachWidget` an `export_value` parameter.
Under wasm32 a library still on the five-argument prototype fails the link's signature check, so
the call proves the archive matches its headers.
Cost: natively the `AttachWidget` call only shows the symbol resolves; it returns before reading
the new argument. The behaviour change (each widget keeps its `/Opt` entry) is left to the CU-C3
vectors.
Reverse: drop the two blocks from `load.rs`.

## CU-C1-D6. Records on the catch-up branch in the container

Decision: `research/catchup-2026-12-01-plugins` was created from `d3a161233` in the container's
viewer clone, checked out at `/workspaces/wt/CU-C2` (the worktree 2026-11-30's CU-C2 used, and the
checkout the probe's path dependency names). The CU-C0 and CU-C1 records are committed there and
brought to the host as a bundle, fetched as a local branch of the same name.
Reason: the probe needs a plugins checkout in the container anyway, and CU-C2 continues on the
same branch and worktree.
Cost: CU-C2 must start its merge from this commit, not from `d3a161233`.
Reverse: reset the branch to `d3a161233`; the records live on in the bundle.
