# CU-C1 decisions

Decisions made while merging upstream runtime `a0b1daa34` into the runtime fork and preparing the
PDFium libraries, in the job that ran CU-C0 to CU-C3 on `research/catchup-2026-11-30-plugins`.

## CU-C1-D1. Make the runtime merge in the container's clone, then bundle it to the host

Decision: `catchup/2026-11-30-runtime` was created from `9472117ed` in `/workspaces/runtime`, a
blobless clone of `MFB-Technologies-Inc/embed-pdf-runtime` inside `embed-pdf-catchup1130`, and
`git merge --no-ff a0b1daa34` ran there with the container's git identity. The merge alone went to
the host as `runtime-catchup-2026-11-30.bundle` and was fetched into
`/Users/andrew/repos/embed-pdf-runtime` as a local branch of the same name.
Reason: the brief puts every job but Swift in the container and brings branches back as bundles.
2026-11-27 (its CU-C1-D1) made the merge in a host scratch worktree instead.
Cost: none; the host clone gained one branch and no worktree.
Reverse: delete the branch in both places and merge again.

## CU-C1-D2. No fork ledger or sync note for this merge

Decision: the merge commit `571ae44f4` adds no fork-side `docs/embedpdf/syncs/` note and leaves
`docs/embedpdf/fork-ledger.md` as git merged it, as for `9472117ed` (2026-11-27 CU-C1-D2).
Reason: the merge had no conflicts and the fork delta is the same 27 files, byte for byte, before
and after it. Upstream's own ledger edit and its `syncs/2026-11-30-31e80351ba.md` arrive with the
merge.
Cost: the fork's own docs do not mention this merge; the commit message and the report do.
Reverse: add a note in a later commit on `catchup/2026-11-30-runtime`.

## CU-C1-D3. linux-arm64 PDFium from upstream's release, not a fork build

Decision: use `libembedpdf-runtime-linux-arm64-a0b1daa34.tar.gz` from upstream release
`runtime-a0b1daa34cedf84be3253fff14bc665b5ff482a0` (sha256
`7b41163dfdb7d8374b3431dc016a0afd9c0eac1477f2c6fc6ec8dc538b18cf94`, the value upstream viewer
`2011f746d` pins).
Reason: the release exists (checked with `gh release view` before use), and none of the fork's 27
delta files changes a linux-arm64 library (2026-11-18 CU-C1-D3).
Cost: the linux-arm64 library is built from `a0b1daa34`, not from the merge.
Reverse: build linux-arm64 from `571ae44f4` with the fork's `build-target.sh`.

## CU-C1-D4. wasm32-eh build from a merge-only bundle, cloning the fork

Decision: `scripts/build-wasm32-eh.sh` is 2026-11-27's with two values changed: branch
`catchup/2026-11-30-runtime` and upstream tag `runtime-a0b1daa34cedf84be3253fff14bc665b5ff482a0`.
The bundle holds only `571ae44f4`; its parents come from GitHub.
Reason: `9472117ed` is the fork's `research/multi-platform-rust-core` on GitHub and `a0b1daa34` is
behind upstream's release tag.
Cost: the build needs network access to both repositories.
Reverse: bundle the whole range and drop the upstream fetch.

## CU-C1-D5. The probe keeps 2026-11-27's calls

Decision: `scripts/cu-c1-probe/tests/load.rs` calls the same exports as 2026-11-27's probe, with a
new comment and test name (`library_loads_and_the_fork_exports_answer`).
Reason: no export was added, renamed or removed, so there is no new name to call. The probe now
stands for "the library loads and the fork's exports still answer".
Cost: the probe does not exercise #135's new appearance streams. CU-C5's undo vectors do.
Reverse: add a widget redraw to the probe.
