**Pre-release, evaluation only.** The full EmbedPDF viewer on the Rust kernel and plugins (`crates/epdf-web` through `@embedpdf/core-wasm`), packed as one self-contained tarball. Never published to npm.

## What changed since preview.16

This release catches up with upstream `embedpdf/embed-pdf-viewer` `401af2f8db` ([`439fef15a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/439fef15a)), so `@embedpdf/viewer` moves from 3.6.0 to 3.9.0 underneath. The kernel and the signature plugin are Rust ports of upstream's; the engine is upstream's TypeScript, so its changes arrive as upstream wrote them. `buildInfo` is unchanged.

`sync: true` is gone. Upstream replaced it with an order, `'client'` or `'server'`, and `null` for none, with no shim (D-4), and the bridge refuses `true` as upstream does ([`f01433b93`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f01433b93)). The bundle's published API never took `sync`, so this reaches only an app that calls `documents.open` itself: write `sync: 'client'` there.

A document opened without a `scope` now gets upstream's local default: what the file's permission flags allow, plus what no flag governs, where it used to get every permission (P-7). An unprotected PDF still allows everything; a protected one keeps its restrictions. Pass `['*']` for the old behaviour.

The kernel carries upstream's server order, offline storage and viewer-level sync connection ([`f01433b93`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f01433b93), [`311d1913d`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/311d1913d)). A server-ordered document holds each edit until the server answers it, a `syncStorage` restores unanswered edits across a reload, and a viewer connection connects each document before its plugins see it, with close waiting for the app's pending sends. A refused edit goes back to the server's row, at its place in the undo stack, the same way on a Rust and a TypeScript peer under one server ([`88bd7baf3`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/88bd7baf3), [`a78818aff`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a78818aff)).

Signature validation follows upstream #1270 to #1282 in the Rust plugin ([`b0085e7eb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b0085e7eb)). Signature policy is version 8 (upstream #1282): revocation data added after a document timestamp, and objects equivalent to existing ones added with it, no longer count against an earlier signature, and analysis reports `policyVersion` 8. A security store with more than 2,000 entries of one kind fails reads and `addValidationInfo` with `PayloadTooLarge` and details `{ limit, max: 2000, value }`; validation then leaves the signer and both kinds of timestamp unchecked rather than failing (upstream #1280). A verdict gains `trustProblem`, `trustedThrough`, `trustGaps`, `path`, `signerName`, `persistedSummary`, `shownSummary`, `invalidationPredicted`, `revocationAnswered` and `qualification`, and `documentVerdict()` gives one verdict for the whole document, which the viewer shows above the page with `'signatures.statusBar': true` (upstream #1281). A listed self-signed certificate that isn't a certificate authority now reads trusted (upstream #1276), and one not made for signing no longer vouches for a signer (upstream #1275).

The bundle exports `trustedCertificates` and `combineTrust` ([`067be1465`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/067be1465)), the trust ports with uses and sources that the `trust` and `timestampTrust` options take. Each certificate says what it may vouch for and what a verdict calls it. Here they return descriptions the Rust plugin builds its ports from, not callable ports: a certificate that can't be read is refused where the plugin reads the setting, not at the call, and a port that delegates to one, or spreads one to add a member, doesn't work. Use `combineTrust(trustedCertificates(x), { anchors, qualification })` to add a member.

Qualified status reaches a verdict only from a port that answers `qualification`, such as one from upstream's `@embedpdf/core-trust-lists`, which this bundle doesn't include. A two-list `trustList()` from that package is a description here too. The native packages, 0.0.0-swift.21, 0.0.0-android.14 and 0.0.0-dotnet.11, carry no qualified status at all (T-1).

PDFium moves from `5eeb6e4bd` to `fb13be4ab` (2026-12-18), through the runtime fork at `e7735d392` (upstream runtime `2efde111cd`, upstream #1272), up from `97f36fbb2`. A file that ends at `%%EOF` with no line ending now signs. The train builds a new payload, replacing `runtime-payloads-432e73ec0ae8452c`; those four signing cases fail on the old payload.

## Install

```sh
npm i https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/rust-viewer-0.0.0-preview.17/mfb-embedpdf-rust-viewer-0.0.0-preview.17.tgz
```

Usage is as in preview.7.

## Validation

The same checks as preview.7 (`.github/workflows/release-rust-viewer.yml`), with `package.json` at `0.0.0-preview.17`. At [`0642d9632`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/0642d9632), in the dev container, `packages/core-wasm`'s vitest passed 895 tests (1 skipped) in 32 files, `vectors:check` and `replay:check` replayed 16,392 cases in 128 files with no difference, the `epdf-web` wasm tests passed 82, and `cargo test --workspace` passed 4,823. At [`9e3cedac3`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/9e3cedac3) the gc suite passed 18. Upstream's viewer signature tests, run in headless Chromium against a snippet build on the Rust kernel, passed 20 of 27 (see Known gaps for the 7), and a scripted server-ordered session with a stub server passed all 7 of its checks, an IndexedDB reload included. The four `%%EOF` signing cases passed on a payload linked locally from runtime `e7735d392`. Not checked: the hosted demo with a real sync server.

## Known gaps

The bundle's types and exports still name no sync option and no `clientSync` or `serverSync`, so annotation sync isn't part of its published API, though the kernel under it carries all three orders.

Four of the seven failing upstream signature tests expect `trustedCertificates()` to be a callable port, which it isn't here (above). The other three read the signatures panel too soon: the Rust kernel tells the viewer of store changes at most once a frame, so after `validate()` resolves the panel can lag by a few frames, 27 ms at most in our runs.

One check's requests share one check object for upstream's per-check rules, but only the last 16 idle checks keep theirs. With 17 or more signed documents validating at once, a check can be answered from two versions of a trust list.

Otherwise as in preview.16.
