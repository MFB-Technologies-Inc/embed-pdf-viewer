# CU-C6: plugin integration

#1207's room is through the signature plugin: `sign()`, `prepareSignature()` and `finish()` take
`contentsSizeBytes`, and a CMS key or timestamp authority's `maxCmsBytes` is read. A room outside
256 bytes to 4 MiB, or one a raw key's signature can't fit, is refused before the key signs, with
upstream's text, through the Rust plugin over a real engine. Every check the brief names passes
or has its cause listed, and nothing is worse than the start (`e289f92aa`). `cargo test
--workspace` is 3,835 passed, 0 failed, 2 ignored. The browser drive passes 4 of 4 checks. No
Rust-only divergence was added. One older parity gap is closed (CU-C6-D2), and the Cost lines of
CU-C5-D3 and CU-C5-D4 are corrected (CU-C6-D3, CU-C6-D4). CU-C5-D5's question is answered by
R15's ruling (CU-C6-D5). Decisions are in [`../decisions/CU-C6.md`](../decisions/CU-C6.md).

## Commits

All on `research/catchup-2026-12-07-plugins`, made in container worktree `/workspaces/wt/CU-C2`
with the container git identity, after `e289f92aa`.

| Commit | Summary |
|---|---|
| `a4e69409a` | `test(plugin-conformance): a raw key past 4 MiB is refused before prepare (#1208)` |
| `e8bacf827` | `test(plugin-conformance): the room sign, prepare and finish reserve (#1207)` |
| `55e83fd3d` | `feat(signature): contentsSizeBytes on sign, prepare and finish, maxCmsBytes read (#1207)` |
| `70281309a` | `test(core-wasm): the room a signing reserves, on the Rust plugin over a real engine (#1207, #1208)` |
| `dae1e7dab` | `fix(signature): the browser adapter reads a registered signingKey` |
| `f5f4664b5` | `test(core-wasm): sign() refuses a room before the key signs` |
| `74fd24742` | `test(plugin-conformance): a signer trusted past an expired cross-signed anchor copy (#1209)` |
| `1a08953ac` | `fix(signature-core): a PKCS#7 signing time past the Date range throws as toISOString does` |
| `356fefec4` | `docs(signature-core): the issuer graph scans lists where TypeScript keeps a Map` |
| `08da94e41` | `build(signature): the validator seam behind test-seams, out of epdf-web` |
| `dfc829638` | `test(signature): the real validator overtaken by a close reports nothing (#1211)` |
| `0843058bb` | `test(core-wasm): isOpen and whileOpen on a JS plugin context (#1211)` |
| `360db51fe` | `feat(core-wasm): isOpen and whileOpen on the init-only JS plugin context (#1211)` |
| `c212cefd7` | `test(core-wasm): upstream pointer sources into the Rust interaction plugin (D-2, #1204)` |
| `a9f74ef2a` | `style(core-wasm): prettier on the room test` |
| `c7a05f1f9` | `test(core-wasm): a runtime without Web Crypto fails the candidate save and lives on (runtime#140)` |
| `903d54e51` | `test(plugin-conformance): a raw key asked for an RFC 3161 signature is not measured` |
| `63b0d0d6c` | `test(plugin-conformance): regenerate coverage.json` |
| `4e97ec18e` | `test(core-wasm): the open test waits for the open and the frame, not a fixed time` |
| `c8f5fe2ea` | `style(signature): expect_err in the room and validation tests (clippy)` |
| the commit that adds this file | CU-C6 report, decisions and scripts |

## The brief's items

Each item was written test first. Logs are in `/workspaces/logs/CU-C6/`.

Item 1, the room (#1207). Four plugin vectors (`e8bacf827`) record the rooms the TypeScript
prepares: `sign-reserves-the-room-asked-for` (32768, none, 12288, 24576, 4096),
`sign-reserves-a-configured-services-room` (24576), `prepare-reserves-the-room-asked-for` (32768,
16384, 1024, none) and `finish-reserves-the-room-asked-for` (32768). RED: the 4 cases failed, the
member missing or 16384 where 24576 or 32768 was asked (`red-plugin-room.log`). GREEN after
`55e83fd3d` (`green-plugin-room.log`). `packages/core-wasm/test/signature-room.test.ts` ports the 5
`signature.test.ts` room cases, the `finish.integration.test.ts` room case and Review Focus 2 onto
the Rust plugin over the real engine. RED: 7 failed, "no key", 16384 against 32768, and "expected a
refusal" (`red-corewasm-room.log`). The "no key" cause was an older adapter gap, fixed in
`dae1e7dab` (CU-C6-D2). GREEN: 8 of 8 (`green-corewasm-room2.log`). The Focus 2 test passed when
written: a room of 4 MiB plus 1 is refused with the 256-to-4 MiB text, 255 with "and 255 were asked
for: pass `contentsSizeBytes: 4096`", and the key signs 0 times. The native records pass `None`
until CU-C7 (CU-C6-D1).

Item 2, CU-C4's leftovers. `room-raw-past-4mib` (`a4e69409a`) covers `room.ts:71-76`: a raw key
whose CMS takes 4,198,169 bytes is refused with no room asked and with 4 MiB asked. It passed in
Rust when written; with the refusal disabled it fails (`room-4mib-mutation.log`). The second half
of the more-than-16 KB room test is in `signature-room.test.ts` (GREEN above).

Item 3, R14. (a) `trust-cross-signed-anchor` gains two chains through an expired cross-signed
anchor copy (`74fd24742`); the TypeScript says trusted, and Rust agrees at once
(`expired-copy-rust.log`). (b) `a_pkcs7_measurement_past_the_date_range_throws_as_to_iso_string_does`
in `crates/plugins/signature-core/tests/room.rs`: RED, the measurement succeeded with an empty
time (`red-isostring.log`); GREEN after `1a08953ac` (`green-isostring.log`), CU-C6-D6. (c) `// PERF:`
comments on `IssuerGraph` in `crates/plugins/signature-core/src/trust.rs` (`356fefec4`): linear
scans make the build roughly cubic in the pool's size where the TypeScript keeps a `Map`.

Item 4, R16. (a) The seam is behind `test-seams` and out of `epdf-web` (`08da94e41`, CU-C6-D3).
(b) `crates/plugins/signature/tests/validation_engine.rs` (`dfc829638`, CU-C6-D4), 3 of 3
(`validation-engine-1.log`, `-2.log`). The mutation without `while_open` fails the `validate()`
test only (`validation-engine-mutation.log`); why the background test survives is in CU-C6-D4.

Item 5, R15. `packages/core-wasm/test/plugin-context-open.test.ts` (`0843058bb`): RED, "ctx.isOpen
is not a function" (`red-isopen.log`). GREEN 2 of 2 after `360db51fe` (`green-isopen.log`). Without
the open check the order assertion fails (`isopen-mutation-2.log`). `4e97ec18e` replaced a fixed
1-second poll and a 50 ms sleep with 15-second polls after the test timed out once in the full
run under load; the full suite then passed twice (below).

Item 6, D-2. `packages/core-wasm/test/pointer-sources.test.ts` (`c212cefd7`), 30 of 30 when
written (`d2-green.log`). No Rust handler needed a change. A mutation that keeps hover and ghost
through a page-less move fails 6 (`d2-mutation.log`), CU-C6-D9.

Item 7, R1. `packages/core-wasm/test/no-web-crypto.test.ts` (`c7a05f1f9`, CU-C6-D7). Without Web
Crypto for the runtime, `prepareSignature` rejects with "failed to save the signing candidate",
the document still reads, a second document opens `ready`, and with Web Crypto back the same
kernel signs and validates. It passes on the Rust-core `wasm32-eh` payload (`a52b77be`,
`nocrypto-rustcore.log`) and on prep's payload (`1e947d52`, `nocrypto-prep.log`). RED is the
`30d1e2535` payload (`16f8da0d`): it saves without Web Crypto, so "the save of the candidate
fails" fails (`nocrypto-base-payload.log`). Nothing aborted on any of the three.

Coverage. `gaps.py` after regenerating found 7 of CU-C3's 46 lines still uncovered
(`gaps-after-regen.txt`). `903d54e51` covers `packages/core/signature/src/room.ts:59`;
`packages/plugin/signature/src/sync/validation.ts:73-78` stays, with its reason in CU-C6-D8
(`gaps-final.txt`). `coverage.json` was regenerated twice, `cd4a89b9` both times (`63b0d0d6c`).

## Integration rows

The Rust, engine, plugin and TypeScript rows ran at `63b0d0d6c` (`scripts/cu-c6/table.sh`, logs in
`/workspaces/logs/CU-C6/head/`); the wasm rows and the Rust viewer at the same commit
(`wasm.sh`, `ui.sh`). `4e97ec18e` and `c8f5fe2ea` change only tests: `core-wasm` vitest was rerun
at `4e97ec18e`, the two Rust tests and clippy at `c8f5fe2ea`. The `30d1e2535` column is CU-C2's
measurement; the start column is CU-C5's (`/workspaces/logs/CU-C5/after/`, `wasm/`) unless named.

| Check | `30d1e2535` | Start `e289f92aa` | Now |
|---|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,805 passed, 0 failed, 2 ignored | 3,830 passed, 0 failed, 2 ignored | 3,835 passed, 0 failed, 2 ignored |
| `cargo clippy --workspace --all-targets` | | | 2 diagnostics, both the unused `uniffi` dependency in `epdf-uniffi-bindgen-cs` (CU-C0) |
| engine `:check` scripts | 36 of 36 | 36 of 36 | 36 of 36, `engconf.all` `27a10bbd` as at `30d1e2535` |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 | 4 of 4 |
| plugin `replay:check` | | exit 0 | exit 0 |
| TS `turbo run test --force` over `packages/**` | 11,243 passed, 3 failed, 22 skipped | 11,316 passed, 2 failed, 22 skipped (CU-C2 head) | 11,314 passed, 4 failed, 22 skipped; 96 of 98 tasks (CU-C6-D11) |
| `core-wasm` vitest | | 182 of 182 | 223 of 223 in 19 files, twice, on the Rust-core payload |
| `core-wasm` `test:gc`, `typecheck` | | 16 of 16, clean | 16 of 16, clean |
| Rust-core `wasm32-eh` payload | | | built, 1,071 bound functions match |
| plain `wasm32` payload with the Rust core | | | does not link, as in every run since CU-C6-D9 of 2026-11-27b |
| `epdf-web` wasm tests | | 80 passed in 13 binaries (CU-C3) | 80 passed in 13 binaries |
| `epdf-node` addon | | 6 checks (CU-C3) | 6 checks |
| `rust-viewer-bundle` `build:all` | | | exit 0 |
| `rust-viewer-bundle` `typecheck` | | | 1 error, `TS7016` at `packages/engine/main/src/index.ts:499`, the same one 2026-12-01's CU-C6b recorded |
| `examples/rust-kernel-eval` `vite build` | | | exit 0 |

The 4 TypeScript failures are `packages/core/signature/test/revocation/interop.test.ts` (2, as at
CU-C2's head) and two timing tests in `packages/viewer/main`, which pass 18 of 18 twice run alone
(CU-C6-D11).

## The browser drive

`examples/rust-kernel-eval` in headless Chromium (Playwright from `tooling/viewer-e2e`), served by
`vite preview`, on prep's payload (CU-C6-D10). Results in
`/workspaces/logs/CU-C6/ui/checks/ui-checks.json` (`c4f4ed30`) with a PNG per check.

| Check | What was seen |
|---|---|
| 1 `two-digests` | `sig` prepared twice: digests `1ad7ef42…` and `243f51fa…`; then `sign()` sealed it, the key signing once |
| 2 `room-32768` | `contentsSizeBytes: 32768` reserved 65,536 hex digits and grew the file 66,257 bytes; the same signing in the default room reserved 16,384 and grew it 17,105. The difference is 49,152, twice 32,768 minus 8,192 |
| 3 `close-while-validating` | `validate()` started, the document closed at once: `validate()` rejected `instance-closed`, `onValidated` fired 0 times, and the page logged no error and threw nothing |
| 4 `ghost-hover-leave` | stamp armed: over the bare page the ghost shows; over the square it is hovered (and the ghost hides); one move off the page ends the hover. Back over the bare page the ghost shows, and one move off ends it |

What couldn't be exercised: the browser on the Rust-core `wasm32-eh` payload. With it the worker
fails to link and the document opens as `error` (`/workspaces/logs/CU-C6/ui-rustcore-payload/`,
CU-C6-D10). A touch leave and a second finger can't be made with Playwright's mouse; both are in
`pointer-sources.test.ts`.

## Container

Worktree `/workspaces/wt/CU-C2`, `CARGO_TARGET_DIR=/workspaces/target`, PDFium linux-arm64
`d70edea37`. The checkout's `npm/wasm32/lib` is prep's payload (`1e947d52`), as `wasm.sh` leaves
it. The Rust-core payload this run built is in `/workspaces/logs/CU-C6/wasm/rust-core-lib/`. The
scripts are in [`../scripts/cu-c6/`](../scripts/cu-c6/).

## Fix round 1

The task review found two problems. Both are fixed at `13c810b1b`, after `a0b7dd25c`.

The press-out ghost row in `packages/core-wasm/test/pointer-sources.test.ts` passed under the
page-less mutation, so it looked vacuous. It wasn't: the ghost is still up before the up, and the
place handler's own up clears it (`packages/plugin/annotation/src/tools/handlers.ts:93`), as does
the page-less move the source sends after the up. `a0b7dd25c` makes both press-out rows assert the
ghost and the hover just before the up. `scripts/cu-c6/d2mut.sh` runs three mutations: page-less
fails 6 of 30 (`fix1-mut-pageless.log`), place-up fails none (`fix1-mut-place-up.log`), and both
fail 8, the press-out ghost row in both sources among them (`fix1-mut-both.log`). Clean it is 30
of 30 (`fix1-clean.log`). CU-C6-D9 now says this.

With `crypto` removed outright, the second open fails in the TypeScript engine, which is
upstream's behaviour. A change the Rust kernel stages traps `epdf-web` instead: `RuntimeError:
unreachable`, from the `expect` at `crates/epdf-web/src/runtime.rs:151`
(`fix2-probe.log`). `13c810b1b` makes the UUID source fallible and passes TypeScript's
`TypeError` on (CU-C6-D12). RED: the new `core-wasm` case got `RuntimeError: unreachable`
(`fix2-red-corewasm.log`); `epdf-web`'s `no_web_crypto` trapped (`fix2-red-epdfweb.log`); the
kernel test didn't compile against `HeldChange::set` returning `()` (`fix2-red-kernel.log`).
GREEN: all three, and the nonce test (`fix2-green-*.log`, `nocrypto-fix2-rustcore.log`).

After the fix, at `13c810b1b`'s tree (`/workspaces/logs/CU-C6/fix1/`): `cargo test --workspace`
3,838 passed, 0 failed, 2 ignored; engine `:check` 36 of 36; plugin checks 4 of 4;
`replay:check` exit 0; clippy 2 diagnostics, both the unused `uniffi` dependency; `core-wasm`
vitest 224 of 224 on the Rust-core payload; `epdf-web` 81 passed in 14 binaries. The bundle was
rebuilt, and the browser drive passed 4 of 4 again (`fix1-ui/`).
