# CU-C2: upstream merge and start state

`research/catchup-2026-12-01-plugins` merges upstream main `7b7201308` onto CU-C1's records commit
`6808164e3`, with `runtime-src` at CU-C1's fork merge `b1b66a3f9`. Only the submodule pointer
conflicted, as the plan's probe said, and `sync-upstream.sh` resolved it. One follow-up commit was
needed: runtime#139 gave `EPDFForm_AttachWidget` a sixth argument, and `486f1a7b1` passes it.
After that `cargo build --workspace --locked` is green and `cargo test --workspace` passes all
3,773 tests, as at `8981b9b5d`. 31 of 36 engine `:check` scripts and 1 of 4 plugin checks pass,
against 36 of 36 and 4 of 4 at the baseline; every failure is a member or an op upstream added,
which CU-C3 regenerates. Decisions are in [`../decisions/CU-C2.md`](../decisions/CU-C2.md).

## Commits

| Commit | Summary |
|---|---|
| `14cb72da6` | Merge `catchup/upstream-7b7201308` (= `7b7201308`); `runtime-src` to `b1b66a3f9` |
| `486f1a7b1` | `attach_widget` passes runtime#139's export value, `None` from every caller (CU-C2-D2) |
| the commit that adds this file | CU-C2 and CU-C3 records, results and scripts |

Made in the container worktree `/workspaces/wt/CU-C2` with the container's git identity, and
brought to the host as a bundle with CU-C3's commits.

## Merge

```
scripts/sync-upstream.sh --from catchup/upstream-7b7201308 --runtime-commit b1b66a3f957ba1f3a70130d5d5b7770a020be7d5
```

The script fetched the fork's `research/multi-platform-rust-core` (`571ae44f4`), fast-forwarded the
worktree's copy to `b1b66a3f9` (fetched from CU-C1's bundle first, CU-C2-D1), merged the viewer with
`--no-commit`, set the pointer, found no other conflict and committed `14cb72da6`. It ran without
`--push`.

Against `6808164e3` the merge changes 623 files, 25,888 insertions and 1,806 deletions; 264 of the
files are under `packages/`, the plan's counts. `pnpm-lock.yaml` gains upstream's 9 lines and
installs frozen (CU-C2-D4).

### The `EPDFForm_AttachWidget` break

CU-C1 found runtime#139's new `export_value` argument (`FPDF_WIDESTRING`, between `on_state` and
`split_objnum`). `Document::attach_widget` in `crates/pdfium/src/form_write.rs` now takes
`export_value: Option<&str>`, and its three callers pass `None`:
`crates/epdf-engine/src/features/forms/field.rs:1060` (a new field), `:1717` (a widget added to a
field) and `crates/epdf-engine/src/features/signature/mutator.rs:1079` (a timestamp field).

Upstream's TypeScript after the merge calls `EPDFForm_AttachWidget` in four places. Two pass
`NULL_PTR`: a new field (`packages/engine/services/src/features/forms/FormMutator.ts:516`, "the
value is the on-state name") and a timestamp field (`.../signature/internal/timestampField.ts:59`).
Two pass a value, both from #1190: `addWidgets` writes a toggle's value into the field's `/Opt`
list (`FormMutator.ts:1201`), and the undo of a removed widget puts it back
(`.../changes/internal/formChanges.ts:568`). Those are `forms.repeat`'s `/Opt` groups, so the
value path is CU-C4's work (CU-C3 work order, CU-C4 item 4); `field.rs:1717` is where it lands.

`EPDFForm_HasFieldValuesList` is in the generated bindings already (CU-C1). Nothing in the build
needs a wrapper, so CU-C4 adds one with `hasValuesList` (CU-C2-D3).

## Start state

All in the container. `scripts/prep.sh` on each checkout, `scripts/prep-extra.sh`, then
`scripts/suite.sh`. Head `486f1a7b1` on PDFium `42f70f654` (linux-arm64) and `b1b66a3f9`
(wasm32-eh); its wasm32 payload is built without the Rust core and reports "all 1071 bound
functions match their bindings". Baseline `8981b9b5d` in `/workspaces/wt/base` on its own pins
(CU-C2-D5).

| Check | Baseline `8981b9b5d` | Head `486f1a7b1` |
|---|---|---|
| `cargo build --workspace --locked` | (not run separately) | exit 0, one warning: unused dependency `uniffi` in `epdf-uniffi-bindgen-cs`, as on 2026-11-30 |
| `cargo test --workspace --no-fail-fast` | 3,773 passed, 0 failed, 2 ignored | 3,773 passed, 0 failed, 2 ignored |
| engine `:check` scripts | 36 of 36 | 31 of 36 |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 1 of 4: `test:harness` passes |
| TS `turbo run test` over `packages/**` | 96 of 98 tasks; 10,935 passed, 4 failed, 15 skipped | 96 of 98 tasks; 11,243 passed, 3 failed, 22 skipped |

The TS counts sum vitest's per-package `Tests` lines (`scripts/ts-counts.py`). Both columns fail
the 2 expired OCSP tests in `@embedpdf/core-signature` (below). The rest are `@embedpdf/viewer`
`test/fullscreen.test.ts`: at the head "keeps a dialog open in the viewer over it when the page
makes it full screen", at the baseline "fills the screen with the viewer's own box, not the page,
through a transform around it" and "follows the browser's Escape". 2026-11-30 saw the same file
fail under the parallel turbo run. Run alone, `pnpm --filter @embedpdf/viewer test` passes 612 of 612
at the head and 606 of 607 at the baseline, where "follows the browser's Escape" fails again. We
count these as a timing flake in the full-screen tests, not a merge regression; the baseline's
repeat failure says the flake predates the merge.

### Engine `:check` failures at head

| Script | Output | Upstream |
|---|---|---|
| `forms:check` | `DIFFERS forms/snapshot.json` | `hasValuesList` on checkbox and radio rows (#1190, runtime#139) |
| `form-write:check` | `STALE forms/write.json` | the same |
| `form-field:check` | `STALE forms/field.json` | the same |
| `form-apply:check` | `DIFFERS forms/apply.json` | the same |
| `changes:check` | `DIFFERS changes/kinds.json` | `forms.repeat` at `3.5`, `apiVersion` `3.5` (#1190) |

Unlike 2026-11-30 no generator broke on the engine side: every group regenerates as it is (CU-C3).

### Plugin check failures at head

`vectors:check` stops on "[scenario] nothing pending as \"draw\"" in the signature suite's
`fill-and-clear`: #1187 makes a fill one change through `doc.apply`, so the suite's deferred
`forms.setSignatureAppearance` answer is never asked for. `coverage:check` stops with "the
generators failed under coverage; fix vectors:check first". `typecheck` reports 3 errors:
`tooling/plugin-conformance/src/fake-engine.ts:183`, the forms service lacks `repeat`, and
`src/suites/form-current-fixtures.ts:111` and `:125`, the checkbox and radio fixtures lack
`hasValuesList`. CU-C3 fixes all three (CU-C3-D1). The plugin checks left the tree clean.

### Failures that are the environment, at both commits

`@embedpdf/core-signature` fails the same 2 tests as on 2026-11-30: `answers another program made
(certomancer) > OpenSSL reads the same answers the same way` and `OpenSSL as the reader > the test
authority's answers verify, and say what the checker reads in them`. The fixtures' OCSP answers
expired `2026-11-25T00:00:00Z` (`packages/core/signature/test/revocation/interop.test.ts:82`).

## H3

H3's guards survive #1186. `packages/core/annotation/src/update/edit.ts` and `edit-commit.ts` are
byte-identical to upstream at both ends: `8981b9b5d` against `2011f746d`, and the merge against
`7b7201308`. H3 has carried no TypeScript change since the 2026-10-20 ruling that superseded it
(`docs/research/divergence-ledger-audit.md`, row H3); its guards are upstream's own. #1186 changes
only `edit.ts` (39 insertions, 4 deletions: the press point `start` on handle and group drafts and
`pointAfterTravel`). The gesture's reads of a missing record still end the draft: `editUp`'s leader
branch reads `record && measurementOf(...)` and clears the draft (`edit-commit.ts:18-22`), the
rotate and group commits skip a missing record (`edit-commit.ts:73`, `:91`), and `forget` ends a
gesture whose record leaves the view (`update/session.ts:73`). The `reconcile/h3-*` plugin cases
still replay in the TypeScript generator; in Rust, `reconcile/h3-mirror-disappearance-mid-handle`
fails only on the new `draft.start` member (CU-C3).

## Evidence

Hashes are sha256, first 8 hex digits. Logs are in `/workspaces/logs/CU-C2/`.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Merge | `scripts/sync-upstream.sh --from … --runtime-commit …` | 0 | `sync-upstream.log` | `bbb01b3d` |
| Prep | `[WASM32_EH_PIN=…] scripts/prep.sh` | 0, 0 | `prep-head.log`, `prep-base.log` | `3b88e95e`, `a0e183c3` |
| Addon and browsers | `scripts/prep-extra.sh` | 0, 0 | `prep-extra-head.log`, `prep-extra-base.log` | `2c421b6d`, `540f5be8` |
| Workspace build | `cargo build --workspace --locked` | 0 | `cargo-build.log` | `28539d9a` |
| cargo, head and base | `suite.sh … cargo` | 0, 0 | `head/cargo.log`, `base/cargo.log` | `923a9670`, `203f9463` |
| engine `:check` | `suite.sh … engconf` | | `head/engconf.all`, `base/engconf.all` | `2c1ec8c3`, `27a10bbd` |
| plugin checks | `suite.sh … plugconf` | | `head/plugconf.all`, `base/plugconf.all` | `f339e7c9`, `0778cdb1` |
| TS tests | `suite.sh … ts` | 1, 1 | `head/ts.log`, `base/ts.log` | `d75f6c8d`, `57f23805` |
| viewer rerun, head and base | `pnpm --filter @embedpdf/viewer test` | 0, 1 | `head/viewer-rerun.log`, `base/viewer-rerun.log` | `3e467922`, `07c16b9e` |

The baseline's `engconf.all` hashes `27a10bbd`, the same as the 2026-11-27, 27b and 30 baselines;
the head's `2c1ec8c3` and `plugconf.all` `f339e7c9` are the hashes 2026-11-30's merge had too,
because those files list only script names and results.

## Container

Container `embed-pdf-catchup1201`, volume `embedpdf-catchup1201` at `/workspaces`. Use `docker exec
embed-pdf-catchup1201 bash -c '…'`; `source /workspaces/scripts/env.sh <checkout> <target-dir>`
sets the cargo and PDFium variables. Additions to CU-C1's table:

| Path | Contents |
|---|---|
| `/workspaces/wt/CU-C2` | Worktree on `research/catchup-2026-12-01-plugins`, prepped: dependencies, PDFium `42f70f654` linux-arm64, wasm32-eh `b1b66a3f9`, a wasm32 payload without the Rust core, the linux-arm64 addon, all package builds, FreeType source. `runtime-src` at `b1b66a3f9`. Target `/workspaces/target`. |
| `/workspaces/wt/base` | Worktree detached at `8981b9b5d`, prepped on its own pins (linux-arm64 `a0b1daa34`, wasm32-eh `571ae44f4`, published payload). Target `/workspaces/target-base`. |
| `/workspaces/scripts/` | This run's `scripts/`, including CU-C3's `cu-c3/` |
| `/workspaces/bin/clang` | The clang shim (`scripts/clang-shim.sh`); keep `/workspaces/bin` first on `PATH` for prep and runtime builds |
| `/workspaces/freetype-src` | FreeType, as `runtime-src/DEPS` pins it |
| `/workspaces/logs/CU-C2/`, `/workspaces/logs/CU-C3/` | Logs; `CU-C2/head/` and `CU-C2/base/` hold the suite output |

Playwright's browsers are in `/home/node/.cache/ms-playwright` inside the container, not the
volume; `scripts/prep-extra.sh` puts them back after a container rebuild.

## Scripts

`scripts/` gains 2026-11-30's `prep.sh`, `prep-extra.sh`, `suite.sh`, `freetype-src.sh`,
`ts-counts.py`, `clang-shim.sh` and `cargo-by-crate.py`, the first five with a header line added and
otherwise unchanged; `run-suites.sh` with the baseline moved to `8981b9b5d` (kept as the record of
the order; the suites ran as its steps, one at a time). CU-C3's scripts are listed in its report.
