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

### CU-SA6-D1: a host's sources and gaps are read through the types

A trust source and a gap reason that a host hands over are decoded into
`TrustSource` and `GapReason` (`crates/plugins/signature-core/src/anchors.rs:137`
`TrustSource::from_json`, and `GapReason`'s `#[serde(other)]`). A source of a kind this version
doesn't know, or of a known kind without the members it needs, becomes `{ kind: 'other', name }`;
a gap reason it doesn't know becomes `other`; members outside the types are dropped. This holds on
both paths that take sources from a host: the anchors a `trustAnchors` answer lists (`trustedThrough`,
`trustGaps`, already so before CU-SA6) and a `qualification` answer's `services` and `gaps` (since CU-SA6).
Upstream passes the host's object through: `isSource` checks only that `kind` and `name` are
strings (`packages/core/signature/src/qualification.ts:290`), and `distinctSources` dedupes on
`JSON.stringify` of the object as given (`qualification.ts:480`). Here `distinct_sources` dedupes
on the decoded form, so two services that differ only in what was dropped count once where
upstream lists both.

We keep it because the Rust types are what every wrapper's bindings expose, and upstream itself
tells a reader to take a kind it doesn't know as `other` (`packages/core/signature/src/anchors.ts:52`).
No status changes: `trust`, `summary`, `qualification.signature` and `qualification.timestamp`
never read a source or a gap reason, only `problem`, the statuses and the times. The cost is that
a verdict can show fewer members, or fewer services, than upstream's for a source newer than this
version. Pinned by `a_service_or_gap_this_version_does_not_know_reads_as_other` in
`crates/plugins/signature-core/src/qualification.rs`.
