# CU-C2 (with CU-C0): upstream merge, container, start state

`research/catchup-2026-11-30-plugins` merges upstream main `2011f746d` into the plan tip
`85e7e86e5` (plugins `4fd07c5f4` plus two doc commits), with `runtime-src` at CU-C1's fork merge
`571ae44f4`. Only the submodule pointer conflicted, as the probe said, and `sync-upstream.sh`
resolved it. No follow-up commit was needed: the lockfile installs frozen and `cargo build
--workspace --locked` is green. At the merge `cargo test --workspace` has 5 failures, all in
`epdf-engine`'s `change_ops` and all one object number off, which is runtime #135 writing one more
stream (below). 31 of 36 engine `:check` scripts and 1 of 4 plugin checks pass, against 36 of 36
and 4 of 4 at `4fd07c5f4`. Decisions are in [`../decisions/CU-C2.md`](../decisions/CU-C2.md).

## Commits

| Commit | Summary |
|---|---|
| `3c5a595f5` | Merge `catchup/upstream-2011f746d` (= `2011f746d`); `runtime-src` to `571ae44f4` |
| the commit that adds this file | CU-C1, CU-C2 and CU-C3 records and scripts |

On `research/catchup-2026-11-30-plugins`, made in the container worktree `/workspaces/wt/CU-C2`
with the container's git identity, and brought to the host as a bundle with CU-C3's commits.

## Merge

In the container, after the worktree's `runtime-src` clone fetched `a0b1daa34` and `571ae44f4`
(CU-C2-D2):

```
scripts/sync-upstream.sh --from catchup/upstream-2011f746d --runtime-commit 571ae44f46df1e02b06d0c2823e5370d4bd47521
```

The script fetched the fork's `research/multi-platform-rust-core` (`9472117ed`), fast-forwarded the
worktree's copy of it to `571ae44f4`, merged the viewer with `--no-commit`, set the pointer to
`571ae44f4`, found no conflict left, and committed `3c5a595f5`. It ran without `--push`; its closing
note says payload `1670ede6829b10ef` is not published.

The merge brings 740 files, 40,963 insertions and 3,225 deletions, the plan's count.
`pnpm-lock.yaml` gains upstream's 3 lines and `pnpm install --frozen-lockfile` accepts it
(CU-C2-D3). `packages/engine/runtime/engine-runtime-build.json` is upstream's, pinning the
`a0b1daa34` release.

## CU-C0: image, container, history

No image rebuild. `embedpdf-dev:latest` is `a3b58f11b8e0` (`embedpdf-dev:20261127-d670a1cbfb10`),
and `python3 .devcontainer/check-pins.py` exits 0 at `85e7e86e5` ("Development image pins match
the repository.", log hash `41498074`, the same as the two earlier runs) (CU-C2-D4).

The viewer clone comes from a bundle of the host's `catchup/upstream-2011f746d`,
`research/catchup-2026-11-30-plan` and `research/multi-platform-rust-core-impl-plugins`. It is not
shallow (`git rev-parse --is-shallow-repository` is `false`), `cda9e82a4` is an ancestor of
`2011f746d` in it, and 3,548 commits are reachable from `2011f746d`.

Container `embed-pdf-catchup1130`, image `embedpdf-dev:latest` (`a3b58f11b8e0`), volume
`embedpdf-catchup1130` at `/workspaces`, `--init`, `sleep infinity`, user `node`, `NPM_TOKEN=""`.
Git identity `Andrew Roan <roanutil@users.noreply.github.com>` is set globally. Use
`docker exec embed-pdf-catchup1130 bash -c '…'`; `source /workspaces/scripts/env.sh <checkout>
<target-dir>` sets the cargo and PDFium variables.

| Path | Contents |
|---|---|
| `/workspaces/embed-pdf-viewer` | Viewer clone from the host bundle, detached at `4fd07c5f4`. Remotes: `hostbundle` (the bundle, deleted after the clone), `fork` and `upstream` on GitHub. Local branches `catchup/upstream-2011f746d`, `research/catchup-2026-11-30-plan`, `research/multi-platform-rust-core-impl-plugins`; `refs/remotes/upstream/2011f746d` names the target. |
| `/workspaces/runtime` | Runtime fork, blobless clone of `MFB-Technologies-Inc/embed-pdf-runtime` (remote `fork`), remote `upstream` (embedpdf/runtime) with tags `runtime-a0b1daa34…` and `runtime-7f399f838…`. Branch `catchup/2026-11-30-runtime` at `571ae44f4` checked out. |
| `/workspaces/wt/CU-C2` | Worktree on `research/catchup-2026-11-30-plugins`, prepped: dependencies, PDFium `a0b1daa34` linux-arm64, wasm32-eh `571ae44f4`, a wasm32 payload without the Rust core, the linux-arm64 addon, all package builds, FreeType source. Target `/workspaces/target`. |
| `/workspaces/wt/base` | Worktree detached at `4fd07c5f4`, prepped the same way on its own pins (linux-arm64 `7f399f838`, wasm32-eh `9472117ed`, published payload `b56d4368ce580390`). Its target dir was deleted after CU-C3. |
| `/workspaces/wt/CU-C1-probe` | The probe crate |
| `/workspaces/scripts/` | Every file of `scripts/` here |
| `/workspaces/bin/clang` | The clang shim (`scripts/clang-shim.sh`). Keep `/workspaces/bin` first on `PATH` for any prep or runtime build. |
| `/workspaces/pdfium/archives/` | linux-arm64 `a0b1daa34` and `7f399f838` (upstream releases), wasm32-eh `571ae44f4` and `9472117ed` (fork builds) |
| `/workspaces/pdfium/lib/{linux-arm64,wasm32-eh}`, `/workspaces/pdfium/prev/{linux-arm64,wasm32-eh}` | The new and previous pairs extracted. `PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib`. |
| `/workspaces/wasm32-eh-pin.json`, `/workspaces/wasm32-eh-pin-9472117ed.json` | Pins for the two local wasm32-eh archives (CU-C2-D5) |
| `/workspaces/freetype-src` | FreeType `2b01fa2d6` (2026-11-27b CU-C2-D6) |
| `/workspaces/logs/CU-C1/`, `/workspaces/logs/CU-C2/`, `/workspaces/logs/CU-C3/` | Logs; `CU-C2/head/` and `CU-C2/base/` hold the suite output |
| `/workspaces/bundles/` | `runtime-catchup-2026-11-30.bundle` (the runtime merge), the plugins bundle CU-C3 made |

Playwright's browsers are in `/home/node/.cache/ms-playwright` inside the container, not the
volume, so recreating the container loses them; `scripts/prep-extra.sh` puts them back.

## Start state

All in the container: `scripts/prep.sh` on each checkout, then `scripts/run-suites.sh`
(`prep-extra.sh` on both, `cargo build --workspace --locked` at the merge, `scripts/suite.sh` at the
merge and then at the baseline). Head `3c5a595f5`, baseline `4fd07c5f4`, each on the PDFium its
own pin names. The head's wasm32 payload reports "all 1070 bound functions match their bindings".

| Check | Baseline `4fd07c5f4` | Head `3c5a595f5` |
|---|---|---|
| `cargo build --workspace --locked` | (not run separately) | exit 0, one warning: unused dependency `uniffi` in `epdf-uniffi-bindgen-cs` |
| `cargo test --workspace --no-fail-fast` | 3,704 passed, 0 failed, 2 ignored | 3,699 passed, 5 failed, 2 ignored |
| engine `:check` scripts | 36 of 36 | 31 of 36 |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 1 of 4: `test:harness` passes |
| TS `turbo run test` over `packages/**` | 97 of 98 tasks; 9,369 passed, 2 failed, 15 skipped | 96 of 98 tasks; 10,929 passed, 3 failed, 22 skipped |

The TS counts sum vitest's per-package `Tests` lines (`scripts/ts-counts.py`). The head's third
failure is `@embedpdf/viewer` `test/fullscreen.test.ts` "fills the screen with the viewer's own box,
not the page, through a transform around it" (`active: true` where `false` was expected, after
4,094 ms). `pnpm --filter @embedpdf/viewer test` at the head, run alone afterwards, passed 607 of
607 (`head/viewer-rerun.log`), so we count it as a timing flake under the parallel turbo run, not a
merge regression.

### Failures by crate

Only `epdf-engine`, and only `tests/change_ops.rs`: `a_field_anyone_fills_in`,
`a_fields_purpose_and_format`, `a_new_field_is_in_no_group_unless_named`,
`a_push_button_holds_a_picture` and `forms_copy`. Each fails one replayed case on object numbers
alone, the Rust result one higher than the vector: in `forms_copy`
`an-undo-takes-the-copies-away`, the copied field is object 89 where the vector says 88 and its
widgets 90 and 93 where it says 89 and 92; in `a_field_anyone_fills_in` `a-copy-keeps-the-fact`,
84 and 85 for 83 and 84. The vectors were recorded on runtime `7f399f838` and the Rust replay now
runs on `a0b1daa34`, where #135 gives every widget kind a new appearance stream on redraw (one more
object). We expect regenerating the vectors on the new runtime to close all five, and CU-C3 checks
that.

### Engine `:check` failures at head

| Script | Output |
|---|---|
| `forms:check` | `DIFFERS forms/snapshot.json` |
| `form-write:check` | `STALE forms/write.json` |
| `form-field:check` | `STALE forms/field.json` |
| `form-apply:check` | `DIFFERS forms/apply.json` |
| `changes:check` | `SyntaxError`: `tooling/engine-conformance/src/generate-change-vectors.ts` imports `ANYONE_FIELDS_SINCE` from `packages/engine/core/src/wire/apiVersion.ts`, which upstream replaced with `FIELD_ASSIGNMENT_SINCE` and `FIELD_PLACEHOLDER_SINCE` (#1166, #1173) |

The first four are the field rows upstream reshaped (`assignment`, `lockedBy`, `placeholder`,
`takesImage`). The import is a generator break CU-C3 fixes.

### Plugin check failures at head

`vectors:check` reports 32 stale vectors: `core/annotation-{props,scene,update,view}` and
`plugins/{actions-script,annotation-api,annotation-comments,annotation-crud,annotation-grouping,annotation-hover,annotation-hydration,annotation-markup,annotation-pure,annotation-reconciliation,annotation-repository,annotation-tools,attachment,commands/lists,form-actions,form-core-lifecycle,form-core,form-design,form-fill,form-groups,form-scripting,link,measurement,outline,redaction,signature,stamp-api,stamp-placement}`.
`coverage:check` stops with "the generators failed under coverage; fix vectors:check first".
`typecheck` reports 9 errors: 8 in `tooling/plugin-conformance/src/suites/form-current-fixtures.ts`,
one per field kind, where the fixtures still carry `forAnyone` and lack `assignment` (and the push
button `takesImage`); and `tooling/plugin-conformance/src/suites/form-core.ts:192`, a `PageWidget`
without the new `hasMark`. The plugin checks left the tree clean: `crates/plugins/acrojs/prelude.js`
did not regenerate to a different file.

### Failures that are the environment, at both commits

`@embedpdf/core-signature` fails the same 2 tests at both commits as in the 2026-11-27 and 27b
runs: `answers another program made (certomancer) > OpenSSL reads the same answers the same way`
and `OpenSSL as the reader > the test authority's answers verify, and say what the checker reads in
them`, on "Status times invalid". The fixtures' OCSP answers expired `2026-11-25T00:00:00Z`
(`packages/core/signature/test/revocation/interop.test.ts:82`). It is a date bomb, not a
regression.

`tooling/engine-conformance`'s own `typecheck` (not one of the suite's checks) reports the same 2
errors at both commits, `TS2352` at `src/generate-change-vectors.ts:1433` and `:1545`.

## Evidence

Hashes are sha256, first 8 hex digits. Logs are in `/workspaces/logs/CU-C2/`.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Pin check | `python3 .devcontainer/check-pins.py` | 0 | `check-pins.log` | `41498074` |
| Merge | `scripts/sync-upstream.sh --from … --runtime-commit …` | 0 | `sync-upstream.log` | `451c0d19` |
| Prep | `WASM32_EH_PIN=… scripts/prep.sh` | 0, 0 | `prep-head.log`, `prep-base.log` | `5ea906fc`, `9c64cb3c` |
| Head wasm32-eh | `fetch-libpdfium.sh wasm32-eh` | 0 | `fetch-wasm32-eh-head.log` | `c93d0c1b` |
| Addon and browsers | `scripts/prep-extra.sh` | 0, 0 | `prep-extra-head.log`, `prep-extra-base.log` | `f07f9a34`, `540f5be8` |
| Workspace build | `cargo build --workspace --locked` | 0 | `cargo-build.log` | `e0aefa31` |
| cargo, head and base | `suite.sh … cargo` | 101, 0 | `head/cargo.log`, `base/cargo.log` | `5a8d475f`, `dc4c8745` |
| engine `:check` | `suite.sh … engconf` | | `head/engconf.all`, `base/engconf.all` | `2c1ec8c3`, `27a10bbd` |
| plugin checks | `suite.sh … plugconf` | | `head/plugconf.all`, `base/plugconf.all` | `f339e7c9`, `0778cdb1` |
| TS tests | `suite.sh … ts` | 1, 1 | `head/ts.log`, `base/ts.log` | `27f033fc`, `71ed0325` |
| viewer rerun | `pnpm --filter @embedpdf/viewer test` | 0 | `head/viewer-rerun.log` | `0c24f330` |

The baseline's `engconf.all` hashes `27a10bbd…`, the same as the 2026-11-27 and 27b baselines.

## Scripts

`scripts/` holds 2026-11-27b's `prep-extra.sh`, `suite.sh` and `freetype-src.sh` with only their
header comment changed, its `env.sh`, `clang-shim.sh` and `cargo-by-crate.py` unchanged; `prep.sh` with the
pin as a variable (CU-C2-D5); `run-suites.sh` with a workspace build added; and a new
`ts-counts.py`. CU-C1's scripts are listed in its report, CU-C3's in `scripts/cu-c3/`.

## Cleanup

Removed: the 318 MB viewer bundle in the host scratchpad, and, after CU-C3, `/workspaces/target-base`.
Kept: container `embed-pdf-catchup1130`, volume `embedpdf-catchup1130`, both worktrees prepped,
`/workspaces/target` and `/workspaces/freetype-src` for the jobs that follow. On the host: branch
`catchup/upstream-2011f746d` (a pointer to the upstream target, for the closing job to delete).
