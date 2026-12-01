# CU-C6c: the signature harness answers `updateSettings`

`viewer.get('signature').updateSettings({ mode: 'finish' })` works on the Rust kernel now. The
plugin already had `SignatureCapability::update_settings`
(`crates/plugins/signature/src/controller.rs:177`); only the harness arm was missing, so this is
an arm, not a port. Checking the other harnesses turned up one more missing arm (annotation
`onSettingsChanged`) and a wrong event shape in four places: the settings event printed
`{settings, changed}` where the kernel's is `{settings, changedKeys}`. All are fixed and pinned. No
new Rust-only divergence. Decisions are in [`../decisions/CU-C6c.md`](../decisions/CU-C6c.md).

## Commits

On `research/catchup-2026-12-01-plugins` from `13554ecaa`, container `embed-pdf-catchup1201`,
worktree `/workspaces/wt/CU-C2`.

| Commit | Summary |
|---|---|
| `674d31d9c` | Signature harness: `updateSettings` arm (`changes_of`), `onSettingsChanged` prints `changedKeys`; two vector cases |
| `6abfa83ac` | Annotation harness: `onSettingsChanged` arm; one vector case |
| `805aa986c` | Stamp, actions harnesses and the form controller print `changedKeys`; vector cases for actions and form, the stamp test and form case counts updated |
| `560eaaed3` | core-wasm test: `updateSettings` and `onSettingsChanged` through the signature capability |
| `577e194aa` | `coverage.json` regenerated |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c6c/` |

## What `updateSettings` does

The TypeScript is the kernel's generic settings merge (`packages/core/main/src/settings.ts:143`)
over `SIGNATURE_DEFAULTS`, with `signingKey`, `timestampAuthority`, `revocation` and `trust`
replaced whole. It validates nothing, announces the keys that changed, and later calls read the
new values: `getMode()` follows `mode` and the key, so `finish` over a registered key makes a
placed mark a fill, and a `null` key with a `null` mode reads as `visual`. The Rust store already
did all of that. The arm reads the call's JSON into a `SignatureConfig` the way the registration
does (CU-C6c-D1); a key may be a port or a callback that answers one, as the browser passes it.

## Member lists against match arms

[`../scripts/cu-c6c/member-arms.py`](../scripts/cu-c6c/member-arms.py) reads every
`*MEMBERS` list in `crates/plugins/*/src/harness.rs` and `src/harness/` and lists members no
match arm names. At `13554ecaa` it found three: signature `updateSettings` (fixed), annotation
`onSettingsChanged` (fixed), metadata `custom` (a nested capability reached by dotted calls, not a
gap). It now reports only `custom`. The script can't see an arm that exists but refuses: i18n's
`getSettings` and `onSettingsChanged` throw on purpose (`crates/plugins/i18n/src/harness.rs:286`),
left for the controller (CU-C6c-D6).

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`. Each new vector case failed on its
crate's old source before the fix (CU-C6c-D4); the core-wasm test failed on the old wasm with
`[scenario] "updateSettings" is not a function`, the browser's message.

| Check | Result | Log (sha256, first 8) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,798 passed, 0 failed, 2 ignored | `final/cargo.log` `e786f4f2` |
| plugin `replay:check` | 125 files, 16,140 cases, all replayed | `final/plugconf.replay:check.log` `f6b7c315` |
| plugin vectors, two runs | identical, 129 files; coverage identical, `coverage.json` `3781f4b8` | `regen/determinism.log` `f1d7e5e8` |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | `final/plugconf.all` |
| engine `:check` scripts | 36 of 36 | `final/engconf.all` |
| core-wasm vitest | 14 files, 133 tests passed | `final/core-wasm-vitest.log` `3dd61592` |
| core-wasm `test:gc` | 1 file, 15 tests passed | `final/core-wasm-gc.log` `308552a7` |
| core-wasm `typecheck` | passed | `final/core-wasm-typecheck.log` |
| `cargo +1.100.0 clippy -D warnings --all-targets --all-features`, the five touched crates | clean | `clippy.log` `160a627c` |

Logs are under `/workspaces/logs/CU-C6c/` in the container. Scripts: `scripts/cu-c6c/after.sh`
and `plugregen2x.sh`, copies of CU-C6a's with the log directory changed.

## Concerns

The `changedKeys` fix reaches past the brief's member/arm check: it is the same family (a harness
answering differently from the TypeScript), found by the new signature case, and each fix is one
word. The browser viewer was not re-driven; the core-wasm test calls the same proxy path.
