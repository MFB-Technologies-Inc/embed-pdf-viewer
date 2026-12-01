# CU-C6a: plugin crates

The plugin crates follow upstream `7b7201308` for #1186, #1189, #1190 and #1187's plugin half.
`cargo test --workspace` goes from 3,783 passed and 11 failed at `cc8aa5a97` to 3,797 passed and
none failed. `replay:check` replays all 16,135 cases. Of the 342 statement lines upstream added
that no vector ran, 9 are left (CU-C6a-D6). The evidence archives are re-pinned (CU-C6a-D8). No
new Rust-only divergence. Decisions are in [`../decisions/CU-C6a.md`](../decisions/CU-C6a.md).

## Commits

On `research/catchup-2026-12-01-plugins` from `cc8aa5a97`, made in container
`embed-pdf-catchup1201`, worktree `/workspaces/wt/CU-C2` (CU-C6a-D1).

| Commit | Summary |
|---|---|
| `76da16fca` | #1186: `handleLayout` on the box families, a small box's corner handles outside it and a move by its inside, the knob weighed against the nearest handle, `start` and `pointAfterTravel`, the chrome's `handleSize` |
| `c1a10976b` | #1189: a tool's fixed stamp bytes read once per spec, `clickStamp`, the ghost's `preview` (CU-C6a-D3, D4) |
| `59ee0a81c` | #1190: `repeat`, `canRepeat`, `engine/repeat.rs`, `withoutGoneWidgets`, the prediction's repeat arms, `hasValuesList` in `formFieldOfDraft` (CU-C4 concern 4) |
| `aac85d828` | #1187, form: `commitDraftTexts`, `setSigningDate`, `validateConfirmed`, and `write/typing.ts`'s rules for when a draft leaves |
| `936f34943` | #1187, signature: `finish`, `canFinish`, the `finish` mode, fills as staged changes, `seal` over `sign_after_prepare` (CU-C6a-D2), typing written before `sign` and `prepareSignature`, `busy` counted |
| `bee9f04f2` | Generator: the Sig4 fill and the visual placement's fill get their own answers (CU-C6a-D5) |
| `b6ccded7d` | `protection_of`'s doc comment names the empty protection (the CU-C5-D7 carry-over) |
| `90e3715c1` | Signature FFI tests answer a fill as an `apply` |
| `7664d9995`, `7060bfef7`, `187b74c0a`, `2481ee9ad`, `c9c209a05` | Generator cases for the uncovered lines (CU-C6a-D6) |
| `65fc16a3b`, `e2ac4d817` | Rust tests for the three signal paths no scenario reaches, rustfmt |
| `d7a138f39` | `coverage.json` regenerated |
| `3070fac5c` | Evidence archives re-pinned, additions recorded (CU-C6a-D8) |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c6a/` |

## What was ported

`epdf-annotation-core` lays a box's resize handles out by `handle_layout_of`. A box with a side
shorter than six drawn handles shows its four corners, half a handle outside, less where the
page's edge cuts in. `hit_test` takes the nearest handle whose zone holds the press and weighs the
rotate knob against it; inside a small box it takes only a corner drawn over it, so the inside
moves the box. The group box follows the same rule. `chrome` takes `handle_size` and keeps a side
handle being dragged on a box that became small. Handle and group drafts carry `start`, and a
dragged point moves by the pointer's travel (`point_after_travel`). The annotation plugin passes
the drawn handle size at the effective scale.

`epdf-plugin-annotation` reads a stamp's bytes once and places them as read (`StampPayload`). A
tool with fixed bytes reads them at the first hover and shows its ghost once they are read. The
image ghost carries `preview`, a ref the caller renders at a device pixel width.

`epdf-plugin-form` has `repeat` and `can_repeat` over the engine's own rule, ported from
`transfer/formRepeat.ts` as `engine/repeat.rs`: one `forms.repeat` op whatever the number of pages,
and nothing staged when no page gets anything. The host lens adds `commit_draft_texts`,
`set_signing_date` and `validate_confirmed`.

`epdf-plugin-signature` stages a fill or a clear as one change, writes the form's drafts before a
signing, and rejects `invalid-input` for typing the form refused. `sign()` and `finish()` seal
through one `seal()`. `finish()` follows `write/finish.ts` step by step: pick, date, typing, check,
key, date, prepare, the check of the form the engine holds, and another prepare when the lock it
chose no longer matches, three at most.

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`, through
[`../scripts/cu-c6a/after.sh`](../scripts/cu-c6a/after.sh) at `3070fac5c`.

| Check | CU-C5 (`cc8aa5a97`) | Now |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,783 passed, 11 failed, 2 ignored | 3,797 passed, 0 failed, 2 ignored |
| plugin `replay:check` | 48 cases in 9 files fail | 125 files, 16,135 cases, all replayed |
| plugin vectors, two runs | | identical, 129 files (`regen3/determinism.log`) |
| `coverage`, two runs | | identical; `coverage.json` sha256 `66f18752` |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| engine `:check` scripts | 36 of 36 | 36 of 36 |
| evidence tests | 762 of 773 (CU-C3) | 772 of 774; the 2 left fail at `8981b9b5d` too (`current-suites.test.ts`) |
| upstream lines no vector runs (`cu-c3/gaps.py`) | 342 | 9 (CU-C6a-D6) |
| `cargo +1.100.0 clippy -D warnings`, `--all-targets --all-features`, the touched crates | | clean |
| `cu-c3/capability-gaps.py` | | no member upstream added is missing from a harness list |

## Evidence

Logs in `/workspaces/logs/CU-C6a/` in the container. Hashes are sha256, first 8.

| Check | Log | sha256 |
|---|---|---|
| Cargo | `final/cargo.log` | `9742c506` |
| Engine `:check` | `final/engconf.all` | `27a10bbd` |
| Plugin checks | `final/plugconf.all` | `cf0bfd16` |
| `replay:check` | `final/plugconf.replay:check.log` | `2f0ab645` |
| Evidence | `ev-final/summary.txt` | `ce152b5f` |
| Regeneration, coverage | `regen3/determinism.log`, `coverage-gaps.txt` | |
| Re-pin | `repin/*.log` | |
| Clippy, rustfmt | `clippy.log`, `fmt.log` | |

## For CU-C6b

Every new member reaches `packages/core-wasm` through the Rust harness member lists that
`core-wasm` proxies: form `repeat`, `canRepeat`, `commitDraftTexts`, `setSigningDate` and
`validateConfirmed` (`crates/plugins/form/src/harness/mod.rs`), signature `finish` and `canFinish`
(`crates/plugins/signature/src/harness.rs`), and the ghost's `preview`, a ref inside
`getImageGhost`'s answer. Callers: `packages/viewer/chrome/src/ui/form-design-panel.tsx` calls
`canRepeat` and `repeat`, and the four framework annotation layers read
`getImageGhost(page).preview` (`packages/framework/react/src/annotation.tsx:398` and its Vue,
Svelte and Angular twins). No framework or viewer code calls `finish` or `canFinish`; the
`.finish(` in the annotation menus is `draft.finish()`, not the signature plugin's. Check in the
browser that `preview` keeps its identity across reads (CU-C6a-D4): the React layer reloads its
image when the function changes.

For CU-C7: `SignatureMode::Finish` is in the UniFFI record (CU-C6a-D7). `FormFieldDetail` lacks
`has_values_list`, and `FormHandle` lacks `repeat` and `can_repeat`, as CU-C3's table says.

## Known gaps

- 9 upstream lines run in no vector (CU-C6a-D6); the signal paths are pinned by Rust tests.
- `place-by-mode-visual`'s two placement answers carry the op ids of writes 1 and 2 while the
  placements are writes 2 and 3; the plugin doesn't read them.
- `rust-coverage:check` was not run.
- `current-suites.test.ts` fails 2 tests, as it did at the catch-up's start.

## Fix round 1

After review: two Important findings and three Minor ones, each fixed; the controller ruled that an
avoidable divergence is fixed, not listed.

`a66c71bcd` gives a live harness one pinned `preview` ref per provider (CU-C6a-D4). The first round
registered a new ref on every `getImageGhost`, and `packages/core-wasm/src/proxy.ts` reuses an answer
only when its text is unchanged, so the React layer loaded the preview again on every pointer move.
`a_live_ghost_keeps_its_preview_while_the_stamp_is_the_same` in
`crates/plugins/annotation/tests/behavior.rs` failed before the fix (`$ref` 0, then 1) and passes
after; a new arm gets a new ref and frees the old one. A scripted harness still registers a ref per
answer, as the vectors record. The same commit moves two doc comments back to their functions
(`update/edit.rs`, `harness/mod.rs`).

`429fa9d27` keys a fixed stamp read by the spec's `source`, as the TypeScript's `WeakMap` is
(CU-C6a-D3). `ce38447b0` corrects `a-fixed-stamp-tool-shows-its-ghost`: the broken tool inherited the
stamp tool's `ghost: false`, so a hover never read it. With a ghost of its own and the source `{}`,
the read rejects and is logged at the hover, and Rust's error arm now replays it. The same commit has
`place-by-mode-visual`'s placement answers name writes 2 and 3. `80ead5b08` regenerates
`coverage.json` and names the new log in `test/annotation-live-ii-refusals.ts`.

Commands, in the container:

```
plugregen2x.sh /workspaces/wt/CU-C2 fix1      # plugin deterministic=yes, 129 files; coverage deterministic=yes
cu-c3/gaps.py                                  # 5 uncovered lines (was 9): fill.ts:55-58, shapes/index.ts:59
cargo test -p epdf-plugin-annotation --test behavior a_live_ghost   # before a66c71bcd: left {"$ref":0} right {"$ref":1}, FAILED
after.sh /workspaces/wt/CU-C2 fix1-final
evrun.sh /workspaces/wt/CU-C2 fix1-final
pnpm --filter @embedpdf/core-wasm run build:wasm; vitest run; vitest run -c vitest.gc.config.ts
```

| Check | Fix round 1 |
|---|---|
| `cargo test --workspace --no-fail-fast` | 3,798 passed, 0 failed, 2 ignored (`fix1-final/cargo.log`, `91b26171`) |
| `replay:check` | 125 files, 16,135 cases, all replayed (`0f08a08e`) |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 (`cf0bfd16`) |
| engine `:check` | 36 of 36 (`27a10bbd`) |
| evidence tests | 772 of 774, the same 2 `current-suites.test.ts` failures as at `8981b9b5d` (`ce152b5f`) |
| `packages/core-wasm` vitest, `test:gc` | 131 of 131 in 13 files, 13 of 13 |
| clippy `-D warnings`, rustfmt, the touched crates | clean |

`build.sh` reads the wasm from the checkout's `target/`; the run linked
`target/wasm32-unknown-unknown` to `/workspaces/target` for the build and removed the link after.
No `core-wasm` test reads a ghost's `preview`; the identity is pinned by the Rust test, and CU-C6b's
browser check is still the end-to-end one.

## Fix round 2

After re-review: one Important finding that fix round 1's pin made, and a ruling on M2.

`ad06f44a3` makes the live ghost's `preview` ref loose (CU-C6a-D4). Fix round 1 pinned it, and a
document's close unpins only its capability descriptions' refs (`crates/epdf-web/src/exports.rs`,
`Memo::evict`), so the harness slot kept the provider and its renders, and the shim kept the
function, for the kernel's life. Now the harness names the ref again only while it lives, and the
shim releases it once its function is collected, a closed document's too. A loose id named again
after its function was collected and before its release ran threw in `packages/core-wasm/src/proxy.ts`
(`decoded again after it was dropped`); it now gets a new function and the pending release is
cancelled (a registration token per loose ref). The new test in `packages/core-wasm/test/release.test.ts`
failed first with that error and passes now. The Rust test now checks that the ref isn't pinned, that
a released ref isn't named again, and that a closed document's preview is freed once released.

M2 is a Rust-only divergence by the controller's ruling: one `Uint8Array` passed to two
`tools.register` calls reads once in TypeScript and twice in Rust, since the caller's object identity
doesn't cross the wire. It is listed first in `decisions.md`, and CU-C6a-D3 says so.

| Check | Fix round 2 |
|---|---|
| `cargo test --workspace --no-fail-fast` | 3,798 passed, 0 failed, 2 ignored (`fix2/cargo.log`, `af37dfe0`) |
| `replay:check` | 125 files, 16,135 cases, all replayed (`72af716c`) |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 (`cf0bfd16`) |
| engine `:check` | 36 of 36 |
| `packages/core-wasm` vitest, `test:gc`, `tsc` | 131 of 131, 14 of 14 (one new), clean |
| clippy `-D warnings`, the annotation crate | clean |

## Fix round 3

After re-review: round 2's loose preview ref printed as a bare `{"$ref": n}`, which the shim's answer
cache blanks when it compares answers (`REF_ID`, `packages/core-wasm/src/proxy.ts`). A mark of the
same size armed over the same field's box gave a ghost whose only change was that id, so the cache
kept the old decoded ghost and the layer showed the old mark while a click placed the new one.

`3aef235fc` prints the ref as `{"$ref": n, "reusable": true}`, which the regex doesn't match, so the
cache compares it as text. Only a reusable ref gets a new function when decoded again after its
function was collected and before its release ran; any other loose ref decoded again after it was
dropped throws, as before this job (review (b)). Round 2's release on collection and the leak fix
stand. New tests: `packages/core-wasm/test/stamp-ghost.test.ts` arms a second 100 by 50 PNG over the
same box and reads the new preview's bytes (it failed before the fix: the same function), and
`release.test.ts` checks a non-reusable ref still throws. The Rust test checks the `reusable` member.

| Check | Fix round 3 |
|---|---|
| `cargo test --workspace --no-fail-fast` | 3,798 passed, 0 failed, 2 ignored (`fix3/cargo.log`, `2dac30f7`) |
| `replay:check` | 125 files, 16,135 cases, all replayed (`e08b2189`) |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 (`cf0bfd16`) |
| engine `:check` | 36 of 36 |
| `packages/core-wasm` vitest, `test:gc`, `tsc` | 132 of 132 in 14 files, 15 of 15, clean |
| clippy `-D warnings`, the annotation crate | clean |
