# Decisions ledger, upstream catch-up 2026-12-07

One line per decision, newest divergences first. Details in `decisions/CU-C<n>.md`. No Rust-only
divergence has been taken in this run.

| Id | Decision | Divergence |
|---|---|---|
| CU-FX-D1 | Host paths in the records come from environment variables, with no default | no |
| CU-FX-D2 | The browser UUID source passes the host's own error through | no |
| CU-FX-D3 | CU-C6-D4's engine is a replay; the close during validation over PDFium is a new `ViewerHost` test | no |
| CU-FX-D4 | The second-finger row draws a square, not a stamp | no |
| CU-FX-D5 | A prepare's out-of-range 128 is the engine's refusal; every refusal is `operation-failed` | no |
| CU-FX-D6 | A native id source that fails names the system's error | no |
| CU-FX-D7 | `whileOpen` matches upstream's `cancellable`, with `abort()` | no |
| CU-FX-D8 | The no-Web-Crypto error is checked by name, not by class | no |
| CU-FX-D9 | `SignatureTransportTests` reaches the transport's seam through `@_spi(Testing)` | no |
| CU-FX-D10 | Edits on the host, tests in the CU-C7 container worktree | no |
| CU-FX-D11 | Swift's behavioural RED is a mutation of a locally built engine | no |
| CU-FX-D12 | The Web Crypto draw is an `inline_js` import spelled as TypeScript's | no |
| CU-FX-D13 | The close-during-validation tests claim what they can see | no |
| CU-FX-D14 | Prepare and cancel run in upstream's order: gate, `opId`, request | no |
| CU-FX-D15 | The session usage file is named by an environment variable; the path check widens | no |
| CU-FX-D16 | A native write checks what its TypeScript service checks before its `opId` | no |
| CU-FX-D17 | A numeric caller `opId` is its JavaScript string | no |
| CU-C8-D1 | Swift exposes the room through the generated records, documented on its aliases | no |
| CU-C8-D2 | RED is the published engine `apple-engine-d180c7cfc165e8bc`, which lacks the fields | no |
| CU-C8-D3 | The Swift route tests reach upstream's routes in the container through a relay | no |
| CU-C8-D4 | The base iOS column is its second run (the attachment flake) | no |
| CU-C7-D1 | The room crosses the native records as `Option<u32>`; .NET takes `int?` | no |
| CU-C7-D2 | `maxCmsBytes` goes on the timestamp authority only (R10) | no |
| CU-C7-D3 | A signed file's room is read from its byte range, not `contentsSizeBytes` | no |
| CU-C7-D4 | Kotlin and the browser are proved RED by mutation | no |
| CU-C7-D5 | The .NET route tests run with upstream's routes, one framework at a time | no |
| CU-C7-D6 | Linux `validate.sh` runs again with the container's image id | no |
| CU-C7-D7 | The Android slices are built locally at runtime `15ef16e5f` | no |
| CU-C7-D8 | Engine pins are left for CU-C9 | no |
| CU-C7-D9 | Layout: a second amd64 container and three host worktrees | no |
| CU-C7-D10 | The linux-x64 parity and C# coverage rows run again on a clean build | no |
| CU-C7-D11 | The emulator's one failure is the lock screen, at head and base | no |
| CU-C6-D12 | Without Web Crypto a Rust UUID fails with TypeScript's error instead of trapping `epdf-web` (fix round) | no |
| CU-C6-D2 | The browser adapter reads a registered `signingKey` (closes an older parity gap) | no |
| CU-C6-D3 | The validator seam sits behind `test-seams`, out of `epdf-web` (corrects CU-C5-D3's Cost) | no |
| CU-C6-D4 | A Rust test of the close during validation: the real validator over a `FakeEngine` replay (corrects CU-C5-D4's Cost; wording corrected by CU-FX-D3) | no |
| CU-C6-D5 | `isOpen` and `whileOpen` on `core-wasm`'s JS plugin context (answers CU-C5-D5) | no |
| CU-C6-D1 | The plugin carries `contentsSizeBytes` as the caller's value; native records wait for CU-C7 | no |
| CU-C6-D6 | The PKCS#7 signing time throws where `toISOString` does, in `room.rs` and `sign.rs` | no |
| CU-C6-D7 | The no-Web-Crypto check hides `crypto` from the runtime only | no |
| CU-C6-D8 | Coverage: `room.ts:59` covered, `validation.ts:73-78` left with its reason | no |
| CU-C6-D9 | D-2 needed no Rust handler change; the press-out ghost row is held by two paths (corrected in the fix round) | no |
| CU-C6-D10 | The browser checks run on the prepped payload; 12-01 never attempted the Rust-core payload in a browser | no |
| CU-C6-D11 | Two viewer tests that failed in the full TS run are load timing | no |
| CU-C5-D5 | Question for the user: `core-wasm`'s init-only JS plugin context gets neither `isOpen` nor `whileOpen` (answered by CU-C6-D5) | no |
| CU-C5-D1 | The lifetime race is `cancellable::race`; `cancellable` keeps three arguments | no |
| CU-C5-D2 | `is_open` and `while_open` live on `ControllerContext`; `SessionView` gains `closing()` | no |
| CU-C5-D3 | The plugin's validation tests replace the validator through the `harness` feature | no |
| CU-C5-D4 | `validation.integration.test.ts` is two vectors and the unit tests, not a real-engine test | no |
| CU-C5-D6 | The two new vectors cover part of CU-C6's coverage list | no |
| CU-C4-D2 | The issuer-cycle guard and its README deviation go: #1209's search ends without it (removes a Rust-only divergence) | no |
| CU-C4-D1 | #1209's cases are 6 trust vectors and a Rust test for the timestamp authority | no |
| CU-C4-D3 | #1208's cases are 12 room vectors over a document whose prepare refuses; two parts not ported | no |
| CU-C4-D4 | R11: a file with no `/ID` gets equal halves in both engines; no change | no |
| CU-C4-D5 | #1212's tests pass at once; a mutated copy shows they fail | no |
| CU-C4-D6 | The signature plugin passes `max_cms_bytes: None` until CU-C6 | no |
| CU-C3-D5 | D-1 natively is the UniFFI records; `maxCmsBytes` goes on `SignatureTimestampAuthority` (no native CMS signer port exists) | no |
| CU-C3-D4 | The container default wasm32-eh pin is now R7's `15ef16e5f` archive | no |
| CU-C3-D3 | Regenerated vectors committed before the Rust catches up | no |
| CU-C3-D2 | CU-C3 works in `/workspaces/wt/CU-C2` | no |
| CU-C3-D1 | No signature vector needs normalising for #1212: both runs identical | no |
| CU-C2-D1 | `runtime-src` gets `15ef16e5f` from CU-C1's bundle; the merge pins it | no |
| CU-C2-D2 | `pnpm-lock.yaml` stays as merged (upstream does not touch it) | no |
| CU-C2-D3 | The `30d1e2535` baseline is measured fresh on its own pins, both without a published payload | no |
| CU-C2-D4 | `changes:check` and plugin `vectors:check` measured, not regenerated (CU-C3) | no |
| CU-C1-D8 | Runtime `15ef16e5f` adds `patches/embedpdf-runtime/apple/build.patch` so `gn gen` works for `ios-*` after S21 | no (fork build script) |
| CU-C1-D9 | wasm32-eh and android-arm64 archives name `756731b45`; only ios-arm64 was rebuilt at `15ef16e5f` | no |
| CU-C1-D1 | Runtime merge made on the host with `merge-tree` and `commit-tree`, bundled to the container | no |
| CU-C1-D2 | No fork ledger or sync note for the merge | no |
| CU-C1-D3 | linux-arm64 PDFium from upstream's `d70edea37` release | no |
| CU-C1-D4 | wasm32-eh built twice, the merge and `b1b66a3f9` | no |
| CU-C1-D5 | The `pdfium-sys` probe saves twice | no |
| CU-C1-D6 | Upstream's no-crypto test runs unmodified in a `00d5eaf190` worktree over the wasm32-eh library | no |
| CU-C1-D7 | CU-C0 and CU-C1 records committed on `research/catchup-2026-12-07-plugins` in the container | no |
