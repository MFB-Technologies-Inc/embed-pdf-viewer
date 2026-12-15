# CU-C7: plugin integration (#1227)

All 16 tests of the work order have a Rust pass, and no regression row is worse than at the start.
The form plugin has `when_synced()`, and `repair()` waits for its read. The history plugin clears
undo only while the document is open. The signature plugin seals through `for_signing`, and its
signing calls resolve once the version they wrote has been read. No new Rust-only divergence. One
question needs the user: CU-C7-D1, the coverage generator cases of CU-C3's item 6, which we did not
write. The two-tab sync check moves to CU-C8 under ruling R-2 (CU-C7-D9).

## Commits

On `research/catchup-2026-12-14-plugins`, container worktree `/workspaces/wt/CU-C7`, after
`87f63df42`.

| Commit | Summary |
|---|---|
| `e28705d81` | `feat(form): whenSynced on the host lens, and the harness passes repair the caller's signal (CU-C7)` |
| `5dc68be7e` | `fix(signature): the harness passes the caller's signal to completeSignature and addValidationInfo, and reads a trust port's timestampAnchors (CU-C7)` |
| `e23c61ce7` | `test(core-wasm): repair and the signing calls wait for the version read, on the Rust plugins (#1227, CU-C7)` |
| `928bce250` | `feat(form,history,signature): repair and the signing calls wait for the version read, and nothing is written after a close (#1227, CU-C7)` |
| `c51c9f909` | `fix(core-wasm): a bridge listener hears nothing once it is unsubscribed (CU-C7)` |
| `e5078ffac` | `test(core-wasm): a second completion of a signing being completed is refused (CU-C7)` |
| `4b3cb3f94` | `fix(core-wasm): completeSignature and addValidationInfo see a signal that already aborted (CU-C7)` |
| the commit that adds this file | CU-C7 report, decisions, results and scripts |

## Where each test went

| Upstream test | Tests | Rust pass |
|---|---|---|
| `packages/plugin/form/test/repair.integration.test.ts` | 4 | `packages/core-wasm/test/form-repair.integration.test.ts` |
| `packages/plugin/signature/test/finish.integration.test.ts` | 11 | `packages/core-wasm/test/signature-version-read.test.ts` |
| `packages/plugin/signature/test/read/judging.test.ts:65` | 1 | `crates/plugins/signature/tests/validation.rs:373` |

The two integration files run the Rust plugins over the real TypeScript local engine, with the
adaptations in CU-C7-D2. Beyond upstream's 16 there are four tests. A Rust history test covers
the `ENDS_UNDO` change, which the core-wasm files cannot reach (CU-C7-D5). A bridge test covers
CU-C7-D6. Two signature tests cover the seal's conflict and pre-cancelled paths, `sync/signatures.ts:82-83`
and `:76-79` (CU-C7-D1). Every row, with its RED reason, is in
[`../results/CU-C7-red-green.tsv`](../results/CU-C7-red-green.tsv).

## TDD

Nine ported tests failed at the base for the reason the port fixes. The repair and `finish()` waits
resolved while the read was held, the close in `onSigned` rejected "document instance … was
closed", the lock checks read every field unlocked, and the document timestamp was not yet listed.
Six passed at the base, because the base never waited at all. Each of those six is proved by a
mutation in `scripts/cu-c7/mutate.py` that fails it. `no-while-open` survives, and CU-C7-D5 says
why. `judging.test.ts:65` has no RED (CU-C7-D4).

## Regression rows

`scripts/cu-c7/after.sh after1` ran at `c51c9f909`. `scripts/cu-c7/wasm.sh` ran at `c51c9f909`
(`wasm1`). The core-wasm suite and typecheck were rerun at `4b3cb3f94` (`wasm2`), since the last
two commits change only `packages/core-wasm`. The start is CU-C6's `after2` at `0064b6102` for the
rows it measured, and the 2026-12-07 final numbers for the rest, which were never measured at
`237155ff0f` in this run.

| Row | Start | CU-C7 |
|---|---|---|
| `cargo test --workspace` | 4,193 passed, 0 failed | 4,194 passed, 0 failed, 2 ignored |
| engine `:check` | 36 of 36 | 36 of 36 |
| plugin checks | 2 of 4 (CU-C3-D2) | 2 of 4, `vectors:check` and `coverage:check` on the same two float files |
| `replay:check` | 16,178 cases, 125 files | 16,178 cases, 125 files |
| clippy `-D warnings` | clean | clean |
| `packages/**` tests | 11,724 passed, 7 failed, 24 skipped | 11,725 passed, 6 failed, 24 skipped |
| core-wasm vitest | 224 of 224 | 248 of 248, 22 files; `sync-mixed-peer.test.ts` ran (1 test, 3,655 ms) |
| `test:gc` | 16 of 16 | 16 of 16 |
| core-wasm typecheck | clean | clean |
| epdf-web | 81 passed, 14 binaries | 82 passed, 14 binaries |
| epdf-node addon | 6 checks | 6 checks |
| bundle typecheck | 1 known `TS7016` | the same `TS7016`, `packages/engine/main/src/index.ts:499` |
| browser `lockedBy` | none | 2 of 2 |

The six `packages/**` failures are all on CU-C3's known list: the two OCSP interop tests in
`packages/core/signature/test/revocation/interop.test.ts`, the three viewer emulation timeouts in
`signature-long-term.test.ts` and `signature-timestamps.test.ts`, and the `components.test.ts` load
failure in `@embedpdf/viewer-react`. The run exited 139 because rolldown segfaulted building
`@embedpdf/engine-core`. That package's 1,447 tests still ran and passed. The mixed-peer test ran
against `/workspaces/target/release/libepdf_node.so`, built by `wasm.sh` first.

## Browser

`scripts/cu-c7/ui.sh ui2` built `packages/rust-viewer-bundle` and `examples/rust-kernel-eval`, and
drove the app in headless Chromium in the container. `finish()` in finish mode returned `signed`.
On the next line `full_name` showed a `lockedBy`. `sign()` with `lock: { action: 'all' }` showed
`full_name` and `sig` locked on the next line. Neither page logged an error. Logs and screenshots
are in `/workspaces/logs/CU-C7/ui2/`.

## Other decisions

CU-C7-D2 to D9 are in [`../decisions.md`](../decisions.md). The fork's pre-existing `cargo fmt
--check` differences in `crates/epdf-node/src/lib.rs` and `crates/pdfium/tests/documents.rs` are
not this job's and were left alone.
