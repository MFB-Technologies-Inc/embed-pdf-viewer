# CU-C6a decisions

One Rust-only divergence, CU-C6a-D3 (fix round 2 ruling), listed first in the ledger. Each decision below has its reason, its cost and how to reverse it.

## CU-C6a-D1. The port commits in `/workspaces/wt/CU-C2`

Decision: as CU-C4-D1 and CU-C5, the job works in the worktree where
`research/catchup-2026-12-01-plugins` is checked out, with `CARGO_TARGET_DIR=/workspaces/target`.
Reason: one branch, one job at a time; a second worktree would need its own prep.
Cost: none beyond CU-C4-D1's.
Reverse: nothing to reverse.

## CU-C6a-D2. `seal()` calls `sign_after_prepare` directly

Decision: `afterPrepare` stays a parameter of `epdf_signature_core::sign_after_prepare`, not a
member of `TimestampOptions`. The plugin's one-shot sealing, `seal()` in
`crates/plugins/signature/src/write/sign.rs`, calls it for `sign()` and `finish()` alike;
`sign_with` keeps its callers (`write/validation_info.rs` and the tests).
Reason: CU-C5-D4 left the choice here, since the struct literals were in this crate.
`TimestampOptions` holds the timestamp authority and its trust; a callback about the prepared
form doesn't belong in it, and only `seal()` passes one. Moving it would touch every
`TimestampOptions` literal for no caller that needs it.
Cost: `epdf-signature-core` keeps two entry points, `sign_with` and `sign_after_prepare`.
Reverse: add `after_prepare: Option<AfterPrepare>` to an options struct and drop
`sign_after_prepare`.

## CU-C6a-D3. A tool's fixed stamp bytes are read once per source

Decision: `ResolvedTool.stamp_bytes` holds the `source` of a `{ kind: 'bytes' }` spec as an
`Rc<Value>`, shared with the base a tool inherits its spec from, and `read_tool_stamp` keys its
reads and results by it (a `Weak` beside each entry), as `write/stamps.ts` keys a `WeakMap` by
`spec.source`. Fix round 1 (`429fa9d27`) moved the key from the spec to its source; the first round
keyed by the spec's `Rc`.
Reason: the source is what the TypeScript keys on.
Cost: a Rust-only divergence (controller ruling, fix round 2). A value decoded from JSON has no
identity beyond the `Rc` made for it, so one `Uint8Array` a caller passes to two `tools.register`
calls reads once in the TypeScript and twice here: the caller's object identity is lost on the
wire, so an exact match can't be reached. Two reads give the same payload; the cost is a read and a
`notify()`.
Reverse: key by the spec again.

## CU-C6a-D4. The image ghost's `preview` is a function beside the JSON, one loose ref per stamp on a live harness

Decision: `get_image_ghost` returns `Option<ImageGhost>`: `value`, the ghost's members in the
TypeScript's order, and `preview`, the `StampPreviewProvider`. The annotation harness prints
`preview` last. A scripted harness registers a ref per answer, as the TypeScript harness does and
the vectors record. A live harness (`core-wasm`) names one ref per provider again for as long as it
lives (`preview_ref`), so a caller gets the same function while the ghost shows the same stamp. The
ref is loose (fix round 2, `ad06f44a3`): the shim releases it once its function is collected. It
prints as `{"$ref": n, "reusable": true}` (fix round 3), so the shim's answer cache, which blanks a
bare `{"$ref": n}` when it compares answers, sees a new stamp's ref as a change; and
`packages/core-wasm/src/proxy.ts` gives only such a ref, named again after its function was
collected and before its release ran, a new function and cancels that release. Any other loose ref
decoded again after it was dropped still throws, as before this job. The form plugin's
`previewed_widget_on` reads `value`.
Reason: a function can't ride in a `serde_json::Value`. The first round registered a new ref on
every live call, and the proxy reuses an answer only when its text is unchanged, which a hover's
moving box never is, so the React layer (`packages/framework/react/src/annotation.tsx:404-415`)
loaded the preview again on every pointer move. Fix round 1 pinned the ref, which leaked: a
document's close unpins only its capability descriptions' refs (`crates/epdf-web/src/exports.rs`,
`Memo::evict`), so the slot kept the provider and its renders, and the shim the function, for the
kernel's life. Round 2's bare loose ref was blanked by the answer cache, so a mark of the same
size armed over the same box kept the old preview (`packages/core-wasm/test/stamp-ghost.test.ts`
failed so before `3aef235fc` and passes after).
Cost: a layer that drops the function and reads the ghost again after a collection gets a new one,
where the TypeScript's is the same; it loads the image again then, as it would for a new stamp. A
closed document's preview is freed like any loose ref, when the shim's finalizer runs.
Reverse: revert `3aef235fc`, `ad06f44a3` and `a66c71bcd`.

## CU-C6a-D5. The signature suite's fills get their own answers

Decision: `bee9f04f2` gives `the-sign-here-target` an `apply` answer about Sig4 for its fill of
Sig4 and one about Sig2 for the fill after it, and gives `place-by-mode-visual` an answer for its
fill ahead of the two placements' answers. Fix round 1 (`ce38447b0`) has those placement answers
name writes 2 and 3, as the plugin sends them.
Reason: CU-C3-D1's default answer named Sig2 for every `apply`. In `place-by-mode-visual` the fill
used the first placement's answer, so the second placement was refused ("the stamp could not be
placed"), a fixture artefact, not upstream behaviour. Both cases now say what they cover, and the
second placement is annotation 61 again, as at `8981b9b5d`.
Cost: two cases carry hand-written answers; port tooling only, `packages/**` untouched.
Reverse: revert `bee9f04f2` and regenerate.

## CU-C6a-D6. The uncovered lines get generator cases; the signal paths get Rust tests

Decision: the generator gains 26 cases (`7664d9995`, `7060bfef7`, `187b74c0a`, `2481ee9ad`,
`c9c209a05`) and three hit calls: repeat and the
signing lens in `form-design.ts` and `form-purposes.ts`, `finish()` in `signature-plugin.ts`, the
fixed stamp tool's ghost in `annotation-tools.ts`, the small-box chrome in `annotation-core-view.ts`
and hit calls in `annotation-core-model.ts`. A scenario carries no `AbortSignal`, so the three
signal paths (`write/fill.ts:55-58`, `write/sign.ts:187-190`, `finish()` with a fired signal) are
Rust tests in `crates/plugins/signature/tests/behavior.rs` (`65fc16a3b`), one checked by a negative
control.
Reason: the work order asks for generator cases where a vector can pin the behaviour; where it
can't, a Rust test pins it.
Cost: 5 of the 342 lines stay uncovered (`scripts/cu-c3/gaps.py`): `write/fill.ts:55-58` (the
signal, pinned by the Rust test) and `core/annotation/src/shapes/index.ts:59` (the chosen family's
`handleLayout`, which nothing calls: `geomHandleLayout` asks the shape's own family). The first round
also left `plugin/annotation/src/write/stamps.ts:219-222` and called it out of reach; the review
found why: the broken tool inherited the stamp tool's `ghost: false`, so a hover never read it. Fix
round 1 (`ce38447b0`) gives it a ghost of its own and the source `{}`, and the read's rejection is
logged and replayed. The signal paths are checked against the TypeScript by reading, not by a
vector.
Reverse: revert the four commits.

## CU-C6a-D7. `SignatureMode::Finish` reaches the FFI record; `has_values_list` waits for CU-C7

Decision: `crates/plugins/signature/src/ffi/records.rs` gets `SignatureMode::Finish`, since the
conversion from the crate's enum is exhaustive. `FormFieldDetail` in
`crates/plugins/form/src/ffi.rs` does not get `has_values_list` here.
Reason: the first is needed for the crate to build; no platform switches over `SignatureMode`
(only typealiases in `Signature.kt` and `Signature.swift`). The second changes a record every
platform builds and reads (`Form.kt`, `Form.swift`, the .NET tests); CU-C3's table gives that row
to the wrappers, CU-C7 and CU-C8.
Cost: until CU-C7, the FFI doesn't say whether a toggle field keeps a values list.
Reverse: add the member in `ffi.rs` (`dto.has_values_list`).

## CU-C6a-D8. The evidence archives are re-pinned by the 2026-11-30 sequence

Decision: `scripts/cu-c6a/srcpins.py --write` (previous pin `8981b9b5d`), `owners.py --write`
(range `2011f746d..7b7201308`), `chainpins.py`, `repin-loop.sh` on `form-live`, `form-current`,
`form-script` and `stamp-placement`, and `chainpins.py` again (`3070fac5c`). The 26 cases this job
added are in `historical/catchup-2026-12-01/additions.json` (`scripts/cu-c6a/additions.mjs`, start
`8981b9b5d`, none removed) and counted through `caughtUp20261118` in `test/catchup-additions.ts`.
Three witnesses follow upstream: `form-live.test.ts` counts form-design's two repeat cases and
lists their refusals, `remaining-current.test.ts` finds the visual placement's applies among the
fill's, which is now the first write, and `stamp-placement.test.ts` expects the ghost's `preview`.
The "C-series captures" of 2026-11-30 were not needed: no capture moved.
Reason: CU-C3-D3 left the re-pin here, after the last vector change.
Cost: the archives move another step from the bytes they were cut from, and four test files change.
`current-suites.test.ts` still fails 2 tests, as at `8981b9b5d` (CU-C3's `ev-base`); not this job's.
Reverse: revert `3070fac5c`.
