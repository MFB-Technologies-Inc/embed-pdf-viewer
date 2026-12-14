# CU-C5: the sync core

Upstream's annotation sync core, `packages/engine/core/src/sync/` (12 files, 2,371 lines), is
`crates/epdf-engine/src/sync/`, one Rust file per TypeScript file. All 135 tests of the work order
have a Rust test, and all 135 pass. The codec writes and reads byte-identical JSON to upstream's in
both directions, and a gate seed is the same run in both. Four Rust-only divergences, CU-C5-D1 to
D4, are listed first in `decisions.md`; D1 to D3 need the user, and so does CU-C5-D8, that per-case RED was not seen.

`scripts/cu-c5/after.sh after` matches the `c31a6d5a3` baseline: `cargo test --workspace` passes
4,043 (baseline 3,896) and fails 1, the same `tests/wire_contract.rs` case CU-C6 owns; 34 of 36
engine `:check` scripts pass (`operations:check` and `wire:check` fail as before); 2 of 4 plugin
checks pass (the CU-C3-D2 float files); `replay:check` replays all 16,178 cases in 125 files; no
vector file left changed; `cargo clippy --workspace --all-targets -- -D warnings` is clean after
`e9fe1ce3e`. Logs are in `/workspaces/logs/CU-C5/after/` in the container.

## Divergences first

CU-C5-D1: a key number past `u32` is no key (`crates/epdf-engine/src/sync/key.rs:9-11`). CU-C5-D2:
three JSON texts `JSON.parse` reads and `serde_json` refuses (lone surrogate, number past `f64`,
nesting past 128) are refused as `InvalidArg`, pinned by
`crates/epdf-engine/src/sync/tests/codec_round_trip.rs`. CU-C5-D3: `check_sync_record` on data that
is neither an annotation nor `null` returns `InvalidArg` (`crates/epdf-engine/src/sync/rights.rs:160-167`);
the planner drops such a record before rights in both. CU-C5-D4: a typed `SyncBase` and the keys in
an answer's `none` write their fields in their own order. Records keep the text's order.

## Commits

On `research/catchup-2026-12-14-plugins`, container worktree `/workspaces/wt/CU-C5`, after
`c31a6d5a3`.

| Commit | Summary |
|---|---|
| `31c20b452` | `docs(research): CU-C5 check script, copied from CU-C4` |
| `c69d40faa` | `feat(engine): sync record types, keys, owners and revisions (CU-C5)` |
| `a8dd67c3f` | `feat(engine): sync change and answer JSON codec (CU-C5)` |
| `aa4e77e14` | `feat(engine): check a sync record as its author's write (CU-C5)` |
| `4ddaf92d3` | `feat(engine): sync state, ordering and the apply planner (CU-C5)` |
| `4e9e2bf87` | `feat(engine): sync local records, local changes and server answers, with the plan tests (CU-C5)` |
| `e4d3d0aa7` | `test(engine): port the sync records, local change and answer tests (CU-C5)` |
| `bb277bd8a` | `test(engine): port the sync gate tests, with and without a server (CU-C5)` |
| `5d7f9ee1e` | `test(engine): sync codec round trip against upstream's codec (CU-C5)` |
| `3b6e6c2a4` | `test(engine): sync exports, public and the engine's own (CU-C5)` |
| `9612e1e3f` | `test(engine): a sync gate seed is the same run as upstream's (CU-C5)` |
| `631bf34e6` | `test(engine): pin the JSON texts the sync codec refuses and upstream reads (CU-C5)` |
| `a248024bf` | `docs(research): CU-C5 mutation pass for the sync tests` |
| `8d58d5caf` | `docs(research): CU-C5 red-green table names every ported test` |
| `e9fe1ce3e` | `test(engine): allow the sync helper's large undo step for clippy (CU-C5)` |
| the commit that adds this file | CU-C5 report and decisions |

## Visibility (ruling R-1)

`epdf_engine::sync::{codec, key, owner, revision, rights, types}` are public, with the root's
functions re-exported from `epdf_engine::sync`. `plan`, `answer`, `local`, `ordering`, `records`
and `state` are `pub(crate)`. `entry-graph.test.ts:99` is `crates/epdf-engine/tests/sync_exports.rs`,
which names `check_sync_record`, `parse_sync_change`, `compare_sync_revisions` and
`encode_sync_key` from outside the crate. `:107` is five `compile_fail` examples on
`crates/epdf-engine/src/sync/mod.rs` (one per planner or state function) and
`crates/epdf-engine/src/sync/tests/exports.rs`, which names the same five inside the crate.
`#![cfg_attr(not(test), allow(dead_code))]` in `sync/mod.rs` stands until CU-C6 calls the planners.

## Review Focus 1, the codec round trip

`scripts/cu-c5/codec-round-trip.sh write` runs `scripts/cu-c5/codec-fixtures.ts` with upstream's
`codec.ts` and writes five texts into `crates/epdf-engine/src/sync/tests/fixtures/codec/`: a change
with two resources, an answer with resources, one without, a snapshot, and a change whose base
names its fields out of order. The data holds the cases where a JSON writer can differ: non-ASCII,
control characters, `</script>`, U+2028, `1e+21`, `1e-7`, `5e-324`, 2^53, `-0`, an empty key and
field order. `check` has the Rust codec read each and write it again, then upstream reads the Rust
text and writes it again. `results/CU-C5-codec-round-trip.tsv`: the four engine texts are
byte-identical both ways; the reordered base is the one difference, CU-C5-D4.

## Gate seeds

`Random` is mulberry32 bit for bit, and `random_edit`, `random_run` and `deliver_one` draw in
upstream's order. `scripts/cu-c5/gate-trace.sh` hashes every device's snapshot after 7 seeds of each
random scenario in upstream's helper and in the port: all 14 match
(`results/CU-C5-gate-trace.tsv`). The random tests run upstream's 30 and 31 fixed seeds;
`SYNC_GATE_SEED=<n>` runs one, `SYNC_GATE_RUNS=<n>` adds new ones below 2^31. A run with
`SYNC_GATE_RUNS=200` passed. The one seeded order that differs is `plan.test.ts:272`'s shuffle
(CU-C5-D6).

## RED evidence

The module was drafted before its tests ran, so per-case RED was not seen; CU-C5-D8 says so.
`scripts/cu-c5/mutations.py` breaks 18 rules one at a time: 93 of the 134 tests inside the crate
fail under at least one (`results/CU-C5-mutations.tsv`, `results/CU-C5-red-green.tsv`). By file:
answer 10 of 10, gate 38 of 39, gateServer 7 of 7, local 9 of 9, plan 15 of 18, records 5 of 16,
rights 4 of 12, revision 3 of 7, key 1 of 6, codec 1 of 9, entry-graph 0 of 1. The codec's tests
pin its refusals, which no mutation touched; that is where a reviewer should look first.
