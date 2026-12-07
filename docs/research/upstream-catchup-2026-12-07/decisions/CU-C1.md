# CU-C1 decisions

Decisions made while setting up the container (CU-C0), merging upstream runtime `d70edea37` into the
runtime fork and building the PDFium libraries (CU-C1). None is a Rust-only divergence.

## CU-C1-D1. Make the runtime merge on the host with `merge-tree` and `commit-tree`

Decision: `catchup/2026-12-07-runtime` (`756731b45`) was made in `~/repos/embed-pdf-runtime`
by `git -c core.commitGraph=false merge-tree --write-tree b1b66a3f9 d70edea37` (tree `61dfe800f`, the
plan's probe) and `git commit-tree` with both parents, author and committer the container git identity
(`roanutil@users.noreply.github.com`), the message in the style of `b1b66a3f9`. The container's
`/workspaces/runtime` (a blobless clone of the fork) got the commit from a 2,155-byte bundle.
Reason: the merge is clean, so there is nothing to resolve in a working tree, and this leaves the
host checkout (`embedpdf/main` at `47f0d9967`) untouched. The 2026-12-01 run merged in the
container and bundled back; this goes the other way and ends in the same place.
Cost: none found; both repositories hold the same commit.
Reverse: delete the branch in both places and merge again.

## CU-C1-D2. No fork ledger or sync note for this merge

Decision: `756731b45` adds no `docs/embedpdf/syncs/` note and leaves `docs/embedpdf/fork-ledger.md`
as the merge made it, as for `b1b66a3f9` (2026-12-01 CU-C1-D2).
Reason: the merge had no conflicts, and the fork delta is the same 27 files, 1,305 insertions and
112 deletions, before and after it (`scripts/runtime-verify.sh`). Its one textual difference is a
context line (see CU-C1.md, "Runtime merge").
Cost: the fork's own docs do not mention this merge; the commit message and this report do.
Reverse: add a note in a later commit on `catchup/2026-12-07-runtime`.

## CU-C1-D3. linux-arm64 PDFium from upstream's release, not a fork build

Decision: use `libembedpdf-runtime-linux-arm64-d70edea37.tar.gz` from upstream release
`runtime-d70edea379fbd6e40cd4748d0ee7029e72bbe00e` (sha256
`2398efb8ac02a7d81f2f60c75af148af2377675c063c7b6e28d408b4ce394ba0`, the value upstream `00d5eaf190`
pins in `packages/engine/runtime/engine-runtime-build.json`), with `42f70f654`'s release archive
(`90deed32…`) as the old side of the diff.
Reason: the plan says so, and none of the fork's 27 delta files changes a linux-arm64 library
(2026-11-18 CU-C1-D3).
Cost: the linux-arm64 library is built from `d70edea37`, not from the merge.
Reverse: build linux-arm64 from `756731b45` with the fork's `build-target.sh`.

## CU-C1-D4. Build wasm32-eh twice, the merge and its fork parent

Decision: `scripts/build-wasm32-eh.sh` (2026-12-01's with this run's branch and upstream tag) ran
for `catchup/2026-12-07-runtime` and then, in the same build container, for `b1b66a3f9`.
Reason: the 2026-12-01 host copy `c1201-b1b66a3f9/` no longer exists, and no release carries a
wasm32-eh archive for `b1b66a3f9`. The export diff and CU-C2's baseline worktree need one.
Cost: one more build, 159 s of dependency sync (the DEPS differ) and 168 s of compile.
Reverse: delete the `b1b66a3f9` archive and the pin that names it.

## CU-C1-D5. The probe saves twice

Decision: `scripts/cu-c1-probe/tests/load.rs` keeps 2026-12-01's calls and adds two
`EPDF_SaveDocumentToOwnedBuffer` calls on the same document, which must both succeed and differ.
Reason: runtime#140 makes every save draw the new half of `/ID` from the secure random source, in
wasm through the `EM_JS` function `EPDF_FillFromHostCrypto`. Under node the wasm32-eh save only
succeeds if that body survived the emcc link.
Cost: natively, and in wasm before runtime#140, two saves already differed (the old `FX_Random`
`/ID`), so the "differ" half proves nothing new. Upstream's no-crypto test is the discriminating
check.
Reverse: drop the save block from `load.rs`.

## CU-C1-D6. Run the no-crypto test in a worktree of upstream `00d5eaf190`, unmodified

Decision: `scripts/no-web-crypto.sh` builds `@embedpdf/engine-runtime` in
`/workspaces/wt/CU-C1-nocrypto` (detached at `00d5eaf190`) with the wasm32-eh archive in place of
the wasm32 one: the function table regenerated from the archive's headers, `build/compile.esm.sh`
run with `PDF_RUNTIME_TARGET=wasm32-eh` and `EMCC_CFLAGS=-fwasm-exceptions` under `/opt/emsdk-eh`
(emcc 4.0.0), then the package's own `rollup` build. The test file runs as upstream wrote it.
Reason: the test imports `../dist/index.node.js`, whose wasm loader resolves
`@embedpdf/engine-runtime-wasm32` to `packages/engine/runtime/npm/wasm32`; putting the wasm32-eh
link there is the loader-path change, and it needs no edit to the test or to any script.
Cost: the module under test is upstream's TS runtime over the fork's library, not the Rust payload
(`scripts/publish-engine-payload.mjs`), which CU-C2 onward builds. The runtime's `EM_JS` code path
is the same in both.
Reverse: delete the worktree.

## CU-C1-D7. Records on the catch-up branch in the container

Decision: `research/catchup-2026-12-07-plugins` was created from `295b2efb1` in the container's
viewer clone, checked out at `/workspaces/wt/CU-C2`, and the CU-C0 and CU-C1 records are committed
there, then fetched into the host repository from a bundle as a local branch of the same name.
Reason: the probe's path dependency names that worktree, and CU-C2 continues on the same branch.
Cost: CU-C2 starts its merge from the records commit, not from `295b2efb1`.
Reverse: reset the branch to `295b2efb1`; the records live on in the bundle.

## CU-C1-D8. A fork patch so `gn gen` works for iOS again

Decision: runtime commit `15ef16e5f` on `catchup/2026-12-07-runtime` adds
`patches/embedpdf-runtime/apple/build.patch`, applied to `build/` for `ios-*` targets by
`apply-patches.sh` and reversed by `unapply-patches.sh`. It removes `{{framework_dirs}}` from the
`swiftc` arguments in `build/toolchain/apple/toolchain.gni`.
Reason: the first `ios-arm64` build stopped in `gn gen` with "You used the pattern
{{framework_dirs}} which is not valid for this variable" at `build/toolchain/apple/toolchain.gni:928`.
S21 rolls Chromium's `build` to `25b83e4e2`, which passes that pattern to the `swift` tool, while
`DEPS` still pins gn `98f6dd2be85d` (2612), which rejects it there. Only toolchains with
`current_os == "ios"` define the `swift` tool, so upstream's own targets (darwin, linux, musl,
win, wasm) never meet it, and PDFium compiles no Swift. It is not the brotli move or the mac and
musl `build.patch` changes the plan named.
Cost: one more fork patch to carry, which a later `build` roll can break (`apply_patch_file` fails
loudly if it no longer applies), and which becomes dead weight once `DEPS` pins a gn that knows the
pattern. Bumping `gn_version` in the fork's `DEPS` instead would conflict with every upstream sync.
Reverse: revert `15ef16e5f`.

## CU-C1-D9. wasm32-eh and android-arm64 come from the merge, not the fix commit

Decision: the wasm32-eh and android-arm64 archives name `756731b45`; only the ios-arm64 archive was
rebuilt at `15ef16e5f`. The runtime branch tip, and the `runtime-src` pin CU-C2 commits, is
`15ef16e5f`.
Reason: `15ef16e5f` changes only what `apply-patches.sh` does for `ios-*`, so a wasm32-eh or
android build of it compiles the same sources with the same patches.
Cost: CU-C2's local wasm32-eh pin (`/workspaces/wasm32-eh-pin.json`) names `756731b45`, a commit
one behind the runtime pin.
Reverse: rebuild both at `15ef16e5f` with `scripts/build-wasm32-eh.sh` and `scripts/slices/`.
