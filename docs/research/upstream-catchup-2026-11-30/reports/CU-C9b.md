# CU-C9b: the whole-branch review's findings, and the final checks

Four of the five review findings were real and are fixed in Rust, each with a test that failed
before its fix. Finding 4 was half wrong: the TypeScript does not bump its cache sequence on open,
so Rust keeps matching it and only the stale comment changed (CU-C9b-D4). Every Rust and Node row
then ran again at `b5f518b9b`, and each one matches its last measurement except `cargo test`,
which has the six new tests, and `rust-coverage.json`, regenerated in `5783cbc9a`. There is no NEW
DIVERGENCE and no FFI change, so Kotlin, .NET and Swift were not rerun. The engine hashes CU-C10
must publish moved with the Rust sources; the new ones are below. Decisions are in
[`../decisions/CU-C9b.md`](../decisions/CU-C9b.md).

## Commits

On `research/catchup-2026-11-30-swift`, in container `embed-pdf-catchup1130`, worktree
`/workspaces/wt/CU-C9b`, `CARGO_TARGET_DIR=/workspaces/target`.

| Commit | Summary |
|---|---|
| `1eb19a417` | Finding 1: a predicted submit-form read nests its `payload` with every flag (CU-C9b-D1) |
| `805731418` | Finding 2: `painter_in` keeps one painter per row and field (CU-C9b-D2) |
| `040b48f26` | Finding 3: an image press needs a `next` array on its script (CU-C9b-D3) |
| `379699073` | Finding 4: the `field_locks_of` comment; no code change (CU-C9b-D4) |
| `e5a1a409e` | Finding 5: a ghost whose draft is refused throws from the page items (CU-C9b-D5) |
| `b5f518b9b` | `submit_flags_read_of`'s format through `Option::filter`, for clippy's `manual_unwrap_or` |
| `5783cbc9a` | `tooling/plugin-conformance/vectors/rust-coverage.json` regenerated |
| the commit that adds this file | Report, `decisions/CU-C9b.md`, the ledger, the final table, `scripts/cu-c9b/`, `results/CU-C9b-ui/` |

## Findings

1. Confirmed. `node_read_of` (`crates/plugins/annotation-core/src/engine/text.rs`) copied a
   submit-form write's members flat, where `nodeReadOf`
   (`packages/engine/core/src/dto/PdfAction.ts:421-430`) nests them in `payload` with every flag.
   Two tests in `crates/plugins/annotation-core/tests/engine_cross_check.rs` hold it to the shape
   and to `epdf-engine`'s `action_read_of` for four writes, and
   `a_widgets_written_actions_predict_as_the_prediction_vector_reads_them` in
   `crates/plugins/form/tests/engine_cross_check.rs` replays the six submit writes (and every other
   widget action write) of `tooling/engine-conformance/vectors/changes/form-prediction.json`
   through `widget_after_patch`. All three failed before the fix. The doc comment that said a form
   never writes a submit is gone.
2. Confirmed. `a_lent_widgets_record_is_kept_across_an_unrelated_recompute` in
   `crates/plugins/form/tests/sharing.rs` types into one field and checks that the other widget's
   lent record is the same `Rc`; it failed on exactly that assertion before the fix.
3. Confirmed. `a_press_whose_root_has_no_next_array_takes_no_image` in
   `crates/plugins/form/src/engine.rs` failed on a root with no `next`.
4. The cache bump is not what the TypeScript does: `DocumentSession.ts:245` is in `install`, which
   Rust's `install` already matches, and `openFromHandle` bumps nothing. The reader's comment was
   stale and is rewritten. No test, because no behaviour changed.
5. It diverged. `toolPaintOf` (`packages/plugin/form/src/write/lending.ts:241-262`) lets
   `formFieldOfDraft` throw out of `listPageItems`. `a_ghost_whose_field_the_draft_refuses_makes_the_page_items_throw`
   in `crates/plugins/form/tests/sharing.rs` registers a tool whose `field` has `groupId: ""`
   (which `checkField` lets by) and hovers its ghost; the harness's `listPageItems` returned items
   before the fix and throws after it.

## Checks at the final tip

Every row ran at `b5f518b9b`, except `rust-coverage:check`'s second run, which ran on that tree
with `5783cbc9a`'s regenerated file. `scripts/cu-c9b/rows.py` prints the table from the logs.

| Check | Final |
|---|---|
| `cargo test --workspace --no-fail-fast` | 3,773 passed, 0 failed, 2 ignored |
| `cargo +1.100.0 clippy --workspace --all-targets` | exit 0, 2 diagnostics: unused dependency `uniffi` in `epdf-uniffi-bindgen-cs` |
| `cargo +1.100.0 fmt --all --check` | exit 1, the same 5 hunks in `crates/epdf-node/src/lib.rs` and `crates/pdfium/tests/documents.rs` (at `4fd07c5f4`: exit 1, 5 hunks) |
| engine `:check` scripts | 36 of 36 |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 |
| plugin `replay:check` | pass: 125 files, 16,109 cases |
| plugin evidence tests | 771 of 773, 2 failing in `current-suites.test.ts` |
| Rust-core `wasm32-eh` payload | built; 1,070 bound functions match |
| `verify-rust-core.mjs` | ok |
| Rust-core plain `wasm32` payload | does not link: `undefined symbol: __cpp_exception` |
| `core-wasm` vitest | 131 of 131 (13 files) |
| `core-wasm` `test:gc` | 13 of 13 |
| `core-wasm` `typecheck` | pass |
| `epdf-web` wasm tests | 71 passed, 0 failed, 12 binaries |
| `epdf-node` addon | 6 checks passed |
| `rust-viewer-bundle` `build:all` | exit 0 |
| `rust-viewer-bundle` `typecheck` | 1 error, `TS7016` at `packages/engine/main/src/index.ts:499` |
| `rust-coverage:check` | exit 1, stale, at `b5f518b9b`; exit 0 once regenerated: replay reaches 69,318 of 120,562 lines (57.50%), 38,942 only other tests reach, 717 files |
| Rust viewer UI checks | 5 of 5 |

`cargo test` has 6 more than CU-C8's 3,767 at `c7c9f500b`: the six tests above. Clippy's 2 are
the start's. The fmt hunks are in files this catch-up never touched, and the base and final logs
are the same once the checkout path is taken out (`d5ae43cf` both). The engine `:check`, plugin
check, evidence and `wasm.all` files hash as CU-C7's did. The five UI checks are CU-C7's, on
`scripts/cu-c9b/ui.sh`; results and screenshots are in [`../results/CU-C9b-ui/`](../results/CU-C9b-ui/).

The TS `turbo run test` row was not rerun. No file under `packages/` changed between `3cad9f3a5`,
where CU-C7 ran it, and `5783cbc9a` (`git diff --name-only 3cad9f3a5 5783cbc9a -- packages/` is
empty).

## Engine hashes

`scripts/cu-c9b/engine-hashes.sh` reads each platform's hash script in a throwaway worktree. The
hashes cover the Rust crates' sources, so every fix here moves all three.

| Commit | Apple `apple-engine-hash.sh` | .NET `dotnet-engine-hash.sh` | Android `android-engine-hash.sh` |
|---|---|---|---|
| `51ce568a7` | `ea2965b0e5754566` | `b22fb3ccbd1eac5f` | `e2eb231ee87a0895` |
| `5783cbc9a` | `94e28771f5a881c0` | `7643382728463156` | `2447aa12b8d05a1f` |

CU-C10 publishes the second row. The Kotlin, .NET and Swift results in the final table ran on
engines built before these fixes. The FFI is the same, so a rerun could only show one of the five
behaviour changes above; I did not check which platform tests reach them. Rerunning them on the new
engines is the user's call (CU-C9b-D8).

## Evidence

Logs in `/workspaces/logs/CU-C9b/` in the container. Hashes are sha256, first 8 hex digits.

| Check | Log | Exit | sha256 |
|---|---|---|---|
| cargo test | `final/cargo.log`, `final/cargo.summary` | 0 | `1358d022`, `94d9391a` |
| clippy | `final-clippy/clippy.log` | 0 | `373a1b84` |
| fmt, final and base | `final-clippy/fmt.log`, `base-fmt/fmt.log` | 1, 1 | `a52e380c`, `e9f95436` |
| engine `:check`, plugin checks | `final/engconf.all`, `final/plugconf.all` | 0 | `27a10bbd`, `cf0bfd16` |
| `replay:check` | `final/plugconf.replay:check.log` | 0 | `46b3123c` |
| evidence | `final/evidence/summary.txt` | 2 failing | `bc2809bc` |
| wasm rows | `final-wasm/wasm.all` | payload-wasm32 1, the rest 0 | `ba079472` |
| Rust viewer | `final-ui/ui.all`, `final-ui/checks/ui-checks.json` | typecheck 2, the rest 0 | `6762fa0c`, `de11a656` |
| `rust-coverage`, check, write, check | `rustcov/rust-coverage-check.log`, `rustcov/rust-coverage-write.log`, `rustcov-after/rust-coverage-check.log` | 1, 0, 0 | `d97a4b2a`, `88c75ae0`, `5bebc65b` |

## Cleanup

Removed after use: `/workspaces/target-cov`, which the coverage runs rebuilt, and the in and out
bundles once the host had the branch. Kept: `/workspaces/wt/CU-C9b` on the branch with its `target`
link, `/workspaces/target` and the CU-C9b logs.
