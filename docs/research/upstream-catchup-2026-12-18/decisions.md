# Decisions, upstream catch-up 2026-12-18

One entry per decision or known-red item, in job order. Details are in each job's report under
`reports/`.

## Known red

| Entry | What stays red | Owner |
|---|---|---|
| CU-C2-D1 | Four `@embedpdf/engine` wasm signature cases | the first wasm payload built on R1218 (CU-C12's train, or a local build before it) |
| CU-C2-D2 | Harness case `a-failed-open-rejects-on-its-turn` | CU-C6c |

## Decisions

### CU-C2-D1: the wasm payload predates the `%%EOF` fixes

`signatures.test.ts` "sign: a file that ends at "%%EOF" with no line ending is signed" and "sign: a
saved edit of such a file keeps its revisions, and is signed after" fail for both `bytes` and
`layerBytes` on the wasm runtime. The payload in `packages/engine/runtime/npm/wasm32/lib` is the
published `432e73ec0ae8452c`, built before runtime #157 and #162; `runtime-payload-hash.sh` at
R1218 gives `be1a6e4630604d2b`, which is not published. The native addon in
`packages/engine/runtime/npm/linux-arm64/lib` was rebuilt on `2efde111cd` during CU-C1, so the
native cases pass. We leave the four red rather than build a payload here: no step of CU-C1 or
CU-C2 asks for one, and CU-SE5 ports the Rust side of the same two cases
(`runSignatureConformance.ts:908`, `:944`). The cost is four known failures in every
`@embedpdf/engine` run until the payload exists. See [`reports/CU-C1.md`](reports/CU-C1.md) and
[`reports/CU-C2.md`](reports/CU-C2.md).

### CU-C2-D2: the failed open settles one turn later

`pnpm --filter @embedpdf/tooling-plugin-conformance run test:harness` fails
`tooling/plugin-conformance/test/harness.test.ts:346`, case `a-failed-open-rejects-on-its-turn`:
measured `1:12:@@settled`, pinned `1:11:@@settled` at
`tooling/plugin-conformance/test/harness.test.ts:288`. Upstream's `packages/core/main/src/kernel.ts`
now awaits on the open path for the viewer sync connection. The regenerated `kernel/turns.json`
shows the same shift. CU-C6c re-baselines the pin with the Rust kernel's sync connection; CU-C6d
regenerates the kernel vectors. Until then the harness has one known failure.

### CU-C3c-D1: `answer-bare.json` stays, as an answer with `resources: {}`

Map-core §3.2 drops the sync fixture `answer-bare.json` because no bare answer exists any more:
upstream refuses an answer without `resources` (`packages/engine/core/test/sync/codec.test.ts:440`)
and reads one with `resources: {}` (`codec.test.ts:415-416`).
CU-C3c kept the file and redefined it as the answer that leaves out the bytes its submission holds,
`resources: {}`, which is the new answer form a bare answer maps to. The round trip still checks
it against upstream's own writer. See [`reports/CU-C3c-codec-round-trip.tsv`](reports/CU-C3c-codec-round-trip.tsv).

### CU-C4a-D1: `epdf-capi` keeps forcing `["*"]`

P-7 changed the default scope of an open that names none, on the engine
(`crates/epdf-engine/src/host.rs`, `open_fat_memory`) and in the viewer host
(`crates/epdf-viewer-host/src/native_engine.rs`, `NativeEngine::with`).
`crates/epdf-capi/src/operations.rs:54` sets `["*"]` on every open itself. That is a fixed
choice for a read-only surface (open, list, text, geometry, render, search), not a default, so
P-7 leaves it as it is.
