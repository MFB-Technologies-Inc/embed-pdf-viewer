# CU-C6: the sync engine

Upstream's engine side of annotation sync is in `crates/epdf-engine/src/features/sync/`: the
tracker, the record store, the session view, `pagesWrittenBy`, `readPageKeys`, `writeSyncPlan`,
`journaledMap`, and `LocalDocumentSync` as the public `doc.sync` client. `open` takes `sync` and
`annotationNamePrefix`, and the host answers `sync.apply`, `sync.keyOf`, `sync.refOf` and
`sync.snapshot`. All 132 tests of the work order have a Rust test, and all pass, with the
mixed-peer test (Review Focus 1), three rollback tests (Review Focus 4) and a sync-off test
(Review Focus 5) on top. One new Rust-only divergence, CU-C6-D1, and one skipped TypeScript change,
CU-C6-D2, need the user.

`scripts/cu-c6/after.sh after2` at `0064b6102` is clean where the `1888c2492` baseline was not:
`cargo test --workspace` passes 4,193 (baseline 4,046) and fails none, so the
`tests/wire_contract.rs` case left to this job now passes; 36 of 36 engine `:check` scripts pass
(baseline 34, `operations:check` and `wire:check` now pass); 2 of 4 plugin checks pass, the
CU-C3-D2 float files as before; `replay:check` replays all 16,178 cases in 125 files; no vector
file left changed; `cargo clippy --workspace --all-targets -- -D warnings` is clean. The first
`after` run caught four clippy errors and the protocol count in
`every_wire_kind_routes_to_an_implementation`, which `0064b6102` fixes. Logs are in
`/workspaces/logs/CU-C6/{base,after,after2,bench}/` in the container.

## Divergences and questions first

CU-C6-D1, divergence: an author whose `identity.userId` or `scope` is misshapen is `InvalidArg`,
as upstream's `assertSyncAuthor` says, but any other misshapen author field is `WireFormat` in
Rust. CU-C6-D2, question: the fork's rehearsal open (`packages/engine/services/src/worker-host/WorkerHost.ts:978-990`)
drops `sync` and `annotationNamePrefix`. The carry from CU-C2 named it upstream's; `a413cb91e` is
the fork's. Routing them is a `packages/**` change, so it was not made; we recommend routing over
refusing. Both are in `decisions.md` with their cost.

## Commits

On `research/catchup-2026-12-14-plugins`, container worktree `/workspaces/wt/CU-C6`, after
`1888c2492`.

| Commit | Summary |
|---|---|
| `c2a0da5c8` | `feat(engine): annotation sync on open, sync.* kinds and doc.sync client (CU-C6)` |
| `fbef9c064` | `test(engine): port the sync author, keys-as-opened, after-signature, layer-file, listener-timing and save-load cases (CU-C6)` |
| `f50f005c0` | `test(engine): port the sync real-engines, opening, write-transaction and bench cases (CU-C6)` |
| `ed3f5a09b` | `test(engine): rollback and sync-off checks for annotation sync (CU-C6)` |
| `34ddb3595` | `test(core-wasm): a TypeScript and a Rust peer exchange sync records both ways (CU-C6)` |
| `f91eb6586` | `fix(engine): drop the sync tracker's unused test accessors; the bench counts raw reads per create (CU-C6)` |
| `f59728e02` | `chore(conformance): rows and wire vectors for the four sync kinds, 100 request kinds (CU-C6)` |
| `da678da64` | `docs(research): CU-C6 bench numbers, check and bench scripts, red-green table` |
| `0064b6102` | `fix(engine): clippy-clean sync code and tests, the wire vector holds 100 kinds (CU-C6)` |
| the commit that adds this file | CU-C6 report and decisions |

## Where each upstream file went

| Upstream test file | Tests | Rust test |
|---|---|---|
| `sync-acceptance.test.ts` | 13 | `crates/epdf-engine/tests/sync_acceptance.rs` |
| `sync-author.test.ts` | 21 | `crates/epdf-engine/tests/sync_author.rs` |
| `sync-after-signature.test.ts` | 5 | `crates/epdf-engine/tests/sync_after_signature.rs` |
| `sync-layer-file.test.ts` | 3 | `crates/epdf-engine/tests/sync_layer_file.rs` |
| `sync-listener-timing.test.ts` | 7 | `crates/epdf-engine/tests/sync_listener_timing.rs` |
| `sync-keys-as-opened.test.ts` | 19 | `crates/epdf-engine/tests/sync_keys_as_opened.rs` |
| `sync-opt-in.test.ts` | 10 | `crates/epdf-engine/tests/sync_opt_in.rs` |
| `sync-record-store.test.ts` | 7 | `crates/epdf-engine/src/features/sync/tests/record_store.rs` |
| `sync-save-load.test.ts` | 2 | `crates/epdf-engine/tests/sync_save_load.rs` |
| `sync-undo.test.ts` | 9 | `crates/epdf-engine/tests/sync_undo.rs` |
| `sync-real-engines.test.ts` | 31 | `crates/epdf-engine/tests/sync_real_engines.rs` |
| `opening.test.ts:38` | 1 | `crates/epdf-engine/tests/sync_opening.rs` |
| `write-transactions.test.ts:101`, `:154` | 2 | `crates/epdf-engine/tests/sync_write_transactions.rs` |
| `sync-bench.test.ts:60`, `:333` | 2 | `crates/epdf-engine/tests/sync_bench.rs`, run only with `EPDF_SYNC_BENCH=1` |

The Rust files hold a few more tests than upstream's: shared-harness checks in acceptance, opt-in
and undo, and the Review Focus 5 test in `sync_keys_as_opened.rs`. All Rust-side tests are rows in
`results/CU-C6-red-green.tsv` (145 rows).

## TDD

Each ported test was written against an engine that had the client and the test harness but no
host-side sync, `1888c2492` plus those files in `/workspaces/wt/CU-C6-red`, and seen to fail
before the host code went in. The reason is the same for nearly all of them, `unknown request
kind: sync.keyOf` (or `sync.snapshot`, `sync.refOf`), which is a feature-level RED, not a per-rule
one (CU-C6-D9). `a_lookup_needs_doc_annotate_read` passed at that base because it asks only for an
error. The Review Focus 5 test passes at base by design: it says a document without sync reads no
key. It was proved by mutation instead: making `Host::before_write` compute `pagesWrittenBy` on
every write fails it with `signatures.complete (1): asked [...]`. The mixed-peer test failed on
the base addon (`expected [] to have a length of 4 but got +0`) and passes on this job's.

## Review focus

Review Focus 1 is `packages/core-wasm/test/sync-mixed-peer.test.ts`. A TypeScript local engine and
the Rust engine, through the `epdf-node` addon, open the same file, edit, swap records both ways and
in reverse order, and end with equal snapshots. The wasm payload has no Rust engine in it
(CU-C6-D10), so the addon is the only Rust engine a vitest reaches, and the test is skipped, with
its reason, where no addon is built.

Review Focus 4 is `crates/epdf-engine/tests/sync_rollback.rs`. A `sync.apply`, a local delete,
and the undo of a popup create are each cancelled at their first check, then their second, and so
on until one runs through. Every cancelled run answers `Aborted` and leaves the annotations shown,
the annotations listed and the sync snapshot as they were, and a cancelled local write sends no
records. The undo case runs through `restore_parent`, the
fork-only half of `AnnotationRemoveStep` that CU-C4-D5 keeps.
(Since removed: see CU-C4-D5 in [`../decisions.md`](../decisions.md).)

Review Focus 5 is `on_a_document_without_sync_no_write_kind_reads_a_key` in
`crates/epdf-engine/tests/sync_keys_as_opened.rs`, which sends every write kind to a document
opened without sync and checks that none asked for page keys, plus the bench below.

## Bench

`scripts/cu-c6/bench.sh` runs upstream's `sync-bench.test.ts` (5 rounds) and the Rust port
(release build, 5 rounds) in the container, one after the other. Medians per step and mode are in
`results/CU-C6-bench-engines.tsv`, the raw lines in `results/CU-C6-bench-*.jsonl`.

The sync-off path does not regress: this job's engine over the base engine is between 0.84 and 1.05
across the 37 steps (`results/CU-C6-bench-off.tsv`, CU-C6-D13).

With sync on, Rust is faster than TypeScript on every step but one, `heavy snapshot`, 6.99 ms
against 2.17 ms. With sync off, Rust is slower on two, `links rotateFirst` (88.9 ms against 74.7 ms) and `small rotateFirst` (3.65 ms against 1.62 ms), which this job did not touch. What sync costs over sync off is a larger share in Rust than in TypeScript on the
heavy writes: `heavy thread` is 75.4 ms on and 42.6 ms off in Rust (1.77 times), 173.6 ms and
119.2 ms in TypeScript (1.46 times). Both are open for a later performance job; neither blocks the
port.

The `scans` assertion differs from upstream's (CU-C6-D12).

## Other decisions

CU-C6-D3 to D14 are in `decisions.md`. In short: the layout follows ruling R-1; `write_exact_attribution`
now has its caller in the sync apply (`crates/epdf-engine/src/features/sync/write_plan.rs:359`); the
host checks the `sync.*` capabilities; the `vi.mock` probes are a `call-count` feature module; a
panicking `doc.sync` handler is caught; a single `event` in an answer is published; and the
conformance tooling now counts 100 request kinds.
