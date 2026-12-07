# CU-C3 decisions

Decisions made while regenerating the vectors and writing the work order. None is a Rust-only
divergence.

## CU-C3-D1. No signature vector needs normalising for #1212

Decision: the vectors are committed as the generators wrote them, with no change to any generator.
Reason: the plan expected #1212's random second half of `/ID` to make the signature vectors differ
between runs. Both engine runs and both plugin runs are byte-identical (`regen1/engregen-run{1,2}.sha`
`d7c2479b`, `plugregen-run{1,2}.sha` `9c9b67dd`, `snapdiff-*.log` "0 files differ"). The engine
signature generator records only what the upstream tests assert and never a digest, a signing id or
a candidate's bytes (`tooling/engine-conformance/src/generate-signature-ltv-vectors.ts:19-25`). The plugin
vectors record no digest that changes between runs either: both runs are identical.
Cost: #1212's three new runner tests have no vector, so CU-C4 ports them as Rust tests by hand.
Reverse: none needed.

## CU-C3-D2. CU-C3 works in `/workspaces/wt/CU-C2`

Decision: the job uses CU-C2's prepped worktree on the same branch instead of a new
`/workspaces/wt/CU-C3`.
Reason: the worktree has the dependencies, PDFium and package builds every row needs; a second prep
costs about 20 minutes and 3 GB for the same checkout. 2026-12-01's CU-C3 did the same.
Cost: the worktree name no longer says which job left it as it is.
Reverse: none needed.

## CU-C3-D3. The regenerated vectors are committed before the Rust catches up

Decision: `changes/kinds.json`, `core/signature-trust.json.zst` and `coverage.json` are committed now.
Reason: they are what upstream's TypeScript produces at `00d5eaf190`, and the Rust failures they
cause are the work order. 2026-12-01's CU-C3 did the same.
Cost: `cargo test --workspace` fails 2 tests and `replay:check` 9 cases until CU-C4.
Reverse: revert `4ee06839c`, `71aca9269` and `888971a26`.

## CU-C3-D4. The container's default wasm32-eh pin is now `15ef16e5f`

Decision: `/workspaces/wasm32-eh-pin.json` points at R7's `15ef16e5f` archive; CU-C1's `756731b45`
pin is kept as `/workspaces/wasm32-eh-pin-756731b45.json`.
Reason: `prep.sh` and `wasm.sh` read the default, and the payload tooling refuses the `756731b45`
archive for the branch's `runtime-src` pin (CU-C2 report, "Not done here").
Cost: a prep of the `30d1e2535` baseline must still name `wasm32-eh-pin-b1b66a3f9.json`, as before.
Reverse: copy `wasm32-eh-pin-756731b45.json` back over `wasm32-eh-pin.json`.

## CU-C3-D5. D-1's native half is UniFFI records, and `maxCmsBytes` goes on the timestamp authority

Decision: the work order puts `contents_size_bytes` on the UniFFI records `SignatureSignInput`,
`SignaturePrepareInput` and `SignatureFinishOptions`, and `max_cms_bytes` on
`SignatureTimestampAuthority`, for Swift, Kotlin and .NET alike.
Reason: .NET calls these records through `uniffi-bindgen-cs`
(`platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ffi.cs:4`); `epdf-capi` has no signing call, so
the plan's "`epdf-capi` (.NET …)" can only mean them. The native signer port `SignatureSigner`
(`crates/plugins/signature/src/ffi/ports.rs:71`) and .NET's `ISignatureSigner` are raw keys, which
upstream measures instead of asking; the only CMS signer service the native wrappers have is the
timestamp authority, upstream's `httpTimestampAuthority`, which gained `maxCmsBytes` in #1208.
Cost: a native app cannot hand over a remote CMS signing service (upstream's `remoteSigner`) at all,
before or after this run, so a CMS key's `maxCmsBytes` has nowhere to go natively. Adding such a port
is new API beyond D-1 and is left to the user.
Reverse: add a `with_foreign` CMS signer trait with `max_cms_bytes` beside `SignatureSigner`.
