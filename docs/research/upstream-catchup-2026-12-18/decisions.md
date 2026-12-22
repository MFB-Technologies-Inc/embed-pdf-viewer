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

### CU-SC5-D1: a check's object is kept for the last 16 checks, not until the check ends

In the browser build a trust request crosses with its check as the check's id, and
`packages/core-wasm/src/proxy.ts` (`trustCheck`) swaps the id for one `{}` per check, as upstream's
`validateSignatures()` hands one object to every request of a check
(`packages/core/signature/src/anchors.ts`, `TrustRequest.check`). The brief asked for the object to
be kept until the check's promise settles. JavaScript never sees a check end, and a check's
requests come one after another with engine reads between them (`crates/plugins/signature-core/src/collect.rs`),
so an object dropped when a request settles would give one check several objects. The object is
kept while a request of its check is being answered, and the last `KEPT_CHECKS = 16` idle checks'
objects after that.

The limit: one check is one validation of one document
(`crates/plugins/signature-core/src/verdict.rs:135`), and documents validate at once. With 17 or
more signed documents validating together (after `openAll`), the oldest check, idle between its
requests, is the first evicted, and its next request carries a fresh `{}`. No answer is lost and
nothing fails; what breaks, silently, is "every request of one check carries the same object",
which `@embedpdf/core-trust-lists` keys its one-version-per-check rule on, so such a check can be
answered from two versions of a list. The cost of the bound is at most 16 idle `{}` alive, and
whatever a port's `WeakMap` holds on them. Follow-up: an end signal from Rust, a `TrustCheck` drop
releasing its id through `crates/epdf-web` as `release_js` does for callbacks, which this task's
file list ruled out. Pinned by `every request of one check carries the same check object, and the
next check another` in `packages/core-wasm/test/signature-trust.test.ts`.

### CU-SC5-D2: the browser's `trustedCertificates()` refuses when the plugin reads it

In the browser build `trustedCertificates()` and `combineTrust()`, from `@embedpdf/plugin-signature`
and from `@embedpdf/core-signature` (`packages/core-wasm/src/redirect/core-signature.ts`; the
`rust-kernel` resolvers in `packages/rust-viewer-bundle/vite.config.ts` and
`examples/rust-kernel-eval/vite.config.ts` redirect both), return descriptions,
`{"$trust": {"kind": "certificates" | "combine", ...}}`, that the Rust plugin builds its ports from
(`crates/plugins/signature/src/harness.rs`, `described_trust`). Upstream's `trustedCertificates()`
throws `InvalidArg` at the call for an entry whose certificate can't be read
(`packages/core/signature/src/anchors.ts:216`). Here the same message comes from
`updateSettings`, or from the plugin's registration: reading the certificate in TypeScript would
need Web Crypto, which the Rust build doesn't use.

The descriptions have no members to call. An app port that delegates to one
(`base.trustAnchors(request)`) fails, and one that spreads one to add a member
(`{ ...trustedCertificates(x), qualification }`) keeps the `$trust` key, so the plugin reads the
description and the added member is silently dropped. `combineTrust(trustedCertificates(x), { anchors, qualification })`
is the way to add one. No upstream test reaches the redirect expecting the throw; the throw tests
import `@embedpdf/core-signature` in Node, where nothing is redirected. Pinned by `an entry that
can't be read is refused where the plugin reads the setting, with upstream's message` in
`packages/core-wasm/test/signature-trust.test.ts`.
