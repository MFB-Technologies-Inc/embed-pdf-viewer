# CU-C2 decisions

Decisions made while setting up (CU-C0), merging upstream viewer `2011f746d` into
`research/catchup-2026-11-30-plugins` and measuring the start state (CU-C2).

## CU-C2-D1. The branch starts at the plan tip, not at plugins

Decision: `research/catchup-2026-11-30-plugins` was created from `research/catchup-2026-11-30-plan`
at `85e7e86e5`, two doc commits on top of plugins `4fd07c5f4`, and the merge sits on that.
Reason: the brief says so, so the moved plans and the agent brief travel with the work. The plan's
CU-C2 line still says "from `4fd07c5f4`"; the brief, written later, overrides it.
Cost: the catch-up branch carries the plan's doc commits; a later fast-forward of plugins brings
them along, which is intended.
Reverse: rebase the merge onto `4fd07c5f4`.

## CU-C2-D2. The merge ran in the container, with the runtime merge fetched from the bundle first

Decision: `scripts/sync-upstream.sh --from catchup/upstream-2011f746d --runtime-commit 571ae44f4…`
ran in the container worktree `/workspaces/wt/CU-C2`, without `--push`. Before it, the worktree's
`runtime-src` clone fetched `a0b1daa34` from embedpdf/runtime and `571ae44f4` from
`/workspaces/bundles/runtime-catchup-2026-11-30.bundle`. The script then moved that clone's local
`research/multi-platform-rust-core` from the fork's `9472117ed` to `571ae44f4` (a fast-forward,
since the merge's first parent is the fork tip), set the pointer, and committed the viewer merge
`3c5a595f5` with the submodule as the only conflict.
Reason: the brief wants commits made in the container. A direct fetch from `/workspaces/runtime`
failed: a blobless clone can't serve the objects it never downloaded ("could not fetch … from
promisor remote").
Cost: the submodule branch in `/workspaces/wt/CU-C2` names a commit only this machine has, as on
2026-11-27 (CU-C2-D2 there). The script's closing note says payload `1670ede6829b10ef` is not
published; that waits for the push D-4 holds for the user.
Reverse: reset the submodule clone's branch to `9472117ed`.

## CU-C2-D3. `pnpm-lock.yaml` stays as merged; no re-resolve commit

Decision: the merge commit's lockfile is the lockfile.
Reason: git merged upstream's 3 added lines (the `@embedpdf/plugin-i18n` link in
`packages/plugin/form`) with no conflict, and `pnpm install --frozen-lockfile` at the merge reports
"Lockfile is up to date, resolution step is skipped" (`/workspaces/logs/CU-C2/prep-head.log`).
Cost: none.
Reverse: run `pnpm install --no-frozen-lockfile` in the container and commit what changes.

## CU-C2-D4. The image is reused; the clang shim stays on `PATH`

Decision: `embedpdf-dev:latest` (`a3b58f11b8e0`, `embedpdf-dev:20261127-d670a1cbfb10`) is used
without a rebuild, and `scripts/clang-shim.sh` is installed as `/workspaces/bin/clang` as in the
2026-11-27 and 27b runs.
Reason: `python3 .devcontainer/check-pins.py` exits 0 at `85e7e86e5` ("Development image pins match
the repository."), and neither the plan commits nor upstream's range touch `.devcontainer/`.
Cost: the generator bug behind the shim is still not fixed.
Reverse: as 2026-11-27 CU-C2-D4.

## CU-C2-D5. Each checkout gets its own wasm32-eh archive through `WASM32_EH_PIN`

Decision: `scripts/prep.sh` reads the pin file from `WASM32_EH_PIN` (default
`/workspaces/wasm32-eh-pin.json`). The baseline used `/workspaces/wasm32-eh-pin-9472117ed.json`
(2026-11-27b's pin, unchanged) over a copy of
`/Users/andrew/repos/embed-pdf-runtime-builds/c1127-9472117ed/libembedpdf-runtime-wasm32-eh-9472117ed.tar.gz`
(sha256 `a59c31a2…`, checked against its `SHA256SUMS`); the merge uses CU-C1's `571ae44f4` archive.
The merge's prep ran before CU-C1's build finished, so its wasm32-eh step printed "skipped
wasm32-eh" and `fetch-libpdfium.sh wasm32-eh` ran on its own afterwards
(`fetch-wasm32-eh-head.log`).
Reason: the two checkouts pin different runtimes, and the old script read one fixed path.
Cost: one more variable in the prep script.
Reverse: run prep once per checkout with the fixed path rewritten in between.

## CU-C2-D6. The `4fd07c5f4` baseline is measured fresh

Decision: the baseline columns come from a run at `4fd07c5f4` in `/workspaces/wt/base`, same
scripts and container as the head run, on its own PDFium (`7f399f838` linux-arm64, `9472117ed`
wasm32-eh) and its published wasm32 payload `b56d4368ce580390`. The merge has no published payload
and builds wasm32 without the Rust core.
Reason: no earlier record measures `4fd07c5f4` in this image on this date, and date-sensitive
tests (the expired OCSP fixtures) change with the day.
Cost: one suite run of container time and a second target dir, deleted after the run.
Reverse: none needed.
