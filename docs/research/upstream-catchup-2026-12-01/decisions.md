# Decisions, upstream catch-up 2026-12-01

New Rust-only divergences go first, newest on top. One line each, with the job and commit.

## Divergences needing the user

None open. The user accepted both entries below as Rust-only divergences on 2026-12-01, at the approval gate.

- CU-C6a-D3 (accepted 2026-12-01) (`429fa9d27`): a fixed stamp read is kept per source by the `Rc` decoded for it, so one `Uint8Array` passed to two `tools.register` calls reads once in TypeScript and twice in Rust; the caller's object identity doesn't cross the wire, so an exact match can't be reached. Cost: one more read and `notify()`.
- CU-C5-D3 (accepted 2026-12-01) (`52d8b9bcf`): `epdf_signature_core::field_value_facts_of` reads a field read that lacks the member its kind is judged by as holding nothing. TypeScript's `fieldValueFactsOf` says a `{kind:'text'}` with no `value` holds one, counts a truthy non-boolean `checked`, and throws on a checkbox with no `widgets`. Only on input outside the `FormField` type; cost of matching is a `Result` and JavaScript truthiness in the helper CU-C6 calls.

## Rulings

- D-1 (controller, 2026-12-01): `forms.repeat` goes into the Rust core and all four wrappers, as the plan recommends. Provisional until the user confirms; cost if wrong is about two days of wrapper work dropped from CU-C7 and CU-C8.
- D-2 (controller, 2026-12-01; revised by the user at the approval gate, 2026-12-01): signing `finish()` is ported into the plugin crates and exposed on all four wrappers. The controller's ruling put it in the browser and Swift only; the user revised that, so Kotlin gets `finish` and `canFinish` (and `FormLayerModel.finish`) and .NET gets `FinishAsync` and `CanFinishAsync`, over the uniffi `SignatureHandle::finish` and `can_finish` from `0fa0d2ade`. See the "Gate fixes" section of [`reports/CU-C8.md`](reports/CU-C8.md).
- D-3: no push, merge or release without the user's go-ahead.

## Job decisions

Full text (reason, cost, how to reverse) in [`decisions/`](decisions/).

- CU-C1-D1: the runtime merge `b1b66a3f9` is made in the container's blobless fork clone and fetched to the host from a merge-only bundle.
- CU-C1-D2: no fork ledger or sync note for the merge; upstream's 12 files miss the fork's 27 and the fork delta is unchanged.
- CU-C1-D3: linux-arm64 PDFium is upstream's `runtime-42f70f654…` release archive (`90deed32…`, the value `7b7201308` pins), not a fork build.
- CU-C1-D4: wasm32-eh is built for the merge and again for `571ae44f4`, because 2026-11-30's `571ae44f4` host copy is gone.
- CU-C1-D5: the probe adds `EPDFForm_HasFieldValuesList` and the six-argument `EPDFForm_AttachWidget`; a negative control against the `571ae44f4` archive fails to link.
- CU-C1-D6: CU-C0 and CU-C1 records are committed on `research/catchup-2026-12-01-plugins` in `/workspaces/wt/CU-C2`, reaching the host as a bundle.
- CU-C2-D1: the merge `14cb72da6` sits on the records commit `6808164e3`; `runtime-src` fetched `42f70f654` from embedpdf/runtime and the merge `b1b66a3f9` from CU-C1's bundle before `sync-upstream.sh` ran.
- CU-C2-D2: `attach_widget` takes runtime#139's export value as `Option<&str>`; every caller passes `None` (`486f1a7b1`); the `/Opt` value paths of #1190 go to CU-C4.
- CU-C2-D3: no safe wrapper for `EPDFForm_HasFieldValuesList` yet; CU-C4 adds it with `hasValuesList`.
- CU-C2-D4: `pnpm-lock.yaml` stays as merged (9 lines from upstream, frozen install passes).
- CU-C2-D5: the `8981b9b5d` baseline is measured fresh in `/workspaces/wt/base` on its own pins.
- CU-C3-D1: the plugin generators follow upstream (`bd824d12e`): `repeat` in the fake forms service, `hasValuesList` on toggle fixtures, signature fills answered through `apply`; the default answer names Sig2 even for Sig4's fill.
- CU-C3-D2: the undo of an added widget is regenerated as #1190 records it (`image-fields`, `picture-buttons`); CU-C4 ports it.
- CU-C3-D3: the evidence archives are not re-pinned (762 of 773 after the regeneration, 771 at `8981b9b5d`); CU-C6 re-pins.
- CU-C3-D4: the work order routes engine repeat to CU-C4, signing facts and `afterPrepare` to CU-C5, plugin crates to CU-C6, wrappers to CU-C7 and CU-C8.
- CU-C3-D5: .NET's `forms.repeat` goes through the form plugin's UniFFI records, not `epdf-capi`, which has no form call.
- CU-C4-D1: CU-C4 commits in `/workspaces/wt/CU-C2`, where the branch is checked out; no new worktree.
- CU-C4-D2: `EPDFForm_HasFieldValuesList` is wrapped as `pdfium::FormField::has_values_list`, a form-model read.
- CU-C4-D3: `form-repeat.json` records `runFormRepeatConformance.ts` itself, a case per opened document, saves held to the arrays and `/Opt` lists the runner reads.
- CU-C4-D4: a repeat as fields reads each new field back twice (the copy loop's `create_field`); `PERF` note at `18edb375c`.
- CU-C4-D5: `epdf-plugin-form` `engine_cross_check` fixtures lack `hasValuesList`; 3 failures left for CU-C6 under the plugin-crate ruling.
- CU-C5-D1: `signing-flow.json` records `runSigningFlowConformance.ts` on one engine; bytes, file-version SHA-256s and signing ids are names bound to each engine's own values, appearances are size, largest alpha and equality, an analysis drops its object changes.
- CU-C5-D2: the plugins' facts helper is `epdf_signature_core::holds_value` over the wire field; the engine keeps a typed copy with `read_field_value_facts`.
- CU-C5-D3: a read without the fact its kind is judged by holds nothing; a Rust-only divergence on out-of-type input, listed above.
- CU-C5-D4: `afterPrepare` is `sign_after_prepare`, not a `TimestampOptions` member, whose struct literals are in CU-C6's crate.
- CU-C5-D5: the recorded-vector replay helpers move to `tests/common/recorded.rs`; `collectingRunner` is shared by the two recorders.
- CU-C5-D6: `signing_flow.rs` reads a save's bytes from its payload and a result-less close as the worker's tag-only answer, the `Host`'s existing shapes.
- CU-C5-D7: an unsigned document opens with the empty protection, not `null`, as `WorkerHost.probeProtection` answers: a pre-existing parity bug the open answer in `signing-flow.json` found, fixed in `cc5711625`.
- CU-C6a-D1: CU-C6a commits in `/workspaces/wt/CU-C2`, as CU-C4 and CU-C5 did.
- CU-C6a-D2: `seal()` calls `sign_after_prepare` directly; `afterPrepare` does not join `TimestampOptions` (settles CU-C5-D4).
- CU-C6a-D3: a tool's fixed stamp bytes are read once per source (`ResolvedTool.stamp_bytes`), the TypeScript's `WeakMap` by `spec.source`; a Rust-only divergence on a shared `Uint8Array`, listed above.
- CU-C6a-D4: `get_image_ghost` returns the members and `preview` apart; a scripted harness prints a ref per call, a live one one loose ref per stamp while it lives (fix rounds 1 and 2).
- CU-C6a-D5: `the-sign-here-target` and `place-by-mode-visual` get their own `apply` answers (`bee9f04f2`), settling CU-C3-D1's cost.
- CU-C6a-D6: 26 generator cases for the uncovered lines (342 to 5 left after fix round 1); the signal paths are Rust tests, a scenario carries no signal.
- CU-C6a-D7: `SignatureMode::Finish` joins the UniFFI record; `FormFieldDetail.has_values_list` waits for CU-C7.
- CU-C6a-D8: evidence re-pinned by the 2026-11-30 sequence (`3070fac5c`), 26 additions recorded, three witnesses follow upstream; 772 of 774 pass, the 2 left fail at `8981b9b5d` too.
- CU-C6b-D1: no plugins tip to merge (`8981b9b5d` on the host and `fork`); records commit in `/workspaces/wt/CU-C2`.
- CU-C6b-D2: start numbers from CU-C2 (cargo, engine `:check`, plugin checks, TS) and CU-C3 (evidence); clippy, replay, wasm and viewer rows measured here.
- CU-C6b-D3: clippy on 1.100.0 in its own target directories, as 2026-11-30 CU-C7-D3.
- CU-C6b-D4: the UI checks run on the prepped `wasm32` payload, as 2026-11-30 CU-C7-D7.
- CU-C6b-D5: check 1 turns `forms.building` on through the element's `features`; the eval app leaves it off.
- CU-C6b-D6: the Rust signature harness has no `updateSettings` arm (also at `8981b9b5d`); check 2 passes the key per `finish()`, and the gap goes to the controller with a reproduction.
- CU-C6b-D7: the checks press, drag, type and tab on the viewer's DOM, and use the viewer's handle where the chrome has no button.
- CU-C6b-D8: the UI fixtures, a same-size second PNG and a throwaway signing key are made by `scripts/cu-c6b/fixtures.mts`.
- CU-C6b-D9: `rust-coverage:check` not run; not in the plan's row list.
- CU-C6b-D10: the first UI run's 4 failures were the script's, fixed before the counted run.
- CU-C6c-D1: the signature harness reads `updateSettings` changes as its registration reads config; input outside the settings type (an unknown mode, a non-boolean flag, an unknown key) is dropped, as the registration path and the stamp harness already do.
- CU-C6c-D2: the signature, stamp and actions harnesses and the form controller print the settings event as `{settings, changedKeys}`, the kernel shape, not `{settings, changed}`.
- CU-C6c-D3: the annotation harness gets its `onSettingsChanged` arm; metadata `custom` is a nested capability, not a gap.
- CU-C6c-D4: five vector cases and one core-wasm test pin the fixes; each failed before its fix.
- CU-C6c-D5: `/workspaces/wt/CU-C2/target` is a symlink to `/workspaces/target` for the epdf-web build.
- CU-C6c-D6: i18n `getSettings` and `onSettingsChanged` still throw by design through the harness; left for the controller.
- CU-C7-D1: `research/catchup-2026-12-01-platforms` is a new worktree `/workspaces/wt/CU-C7` from `85b890d07`; edits come from the host worktree `c7-edit`; Kotlin and linux-x64 run in the amd64 container `cu-c7-x64-1201` with `/workspaces/target-x64`.
- CU-C7-D2: the Android slices are built locally at `b1b66a3f9` (`4d510b06...`, `e1259128...`); the slice runner now builds in the container that ran the setup.
- CU-C7-D3: the uniffi repeat option is `repeat_as` (Kotlin `repeatAs`, .NET `As`), not `as_`; .NET's page-list case is `FormRepeatPages.Listed`.
- CU-C7-D4: `FormRepeatResult` carries the plugin's `{ fields, widgets, dropped }`, not the engine item's `as`.
- CU-C7-D5: `HasValuesList` is a positional member of .NET's `Checkbox` and `Radio` records.
- CU-C7-D6: coverage rows for CU-C6a's members: `repeat`/`can_repeat` mapped (Swift pending CU-C8), `finish`/`can_finish` pending CU-C8 in Swift, `phase-2-finish` in Kotlin, `no-export` in C#; the form host lens excluded.
- CU-C7-D7: no wrapper reads the open answer's protection (CU-C5-D7); no change.
- CU-C7-D8: the browser's finish test stops at the missing-key refusal.
- CU-C7-D9: native-engine tests read `has_values_list` false only; `true` is covered by decode tests.
- CU-C7-D10: .NET's `SignatureMode` gains `Finish` (`Ask` 2 to 3); `EnumMirrorTests` failed on it at `85b890d07`.
- CU-C8-D1: the branch lives in the host worktree `.claude/worktrees/c8-swift`; `/workspaces/wt/CU-C8` is a synced scratch copy for the Rust rows.
- CU-C8-D2: `finish`/`can_finish` reach the uniffi `SignatureHandle` here (`0fa0d2ade`); `mark` was already optional, unchanged.
- CU-C8-D3: `SignatureFinishLock::{Without, Fields}` under an `Option` keeps upstream's left-out and `null` apart.
- CU-C8-D4: `Incomplete` carries the form plugin's `FormField`/`FormInvalidValue`; the signature `uniffi` feature turns on the form's, `FormField::from_json` is `pub`.
- CU-C8-D5: Swift `repeat(_:options:)` has no default options (pages always named); `finish(_:with:)` defaults to empty options and no signer.
- CU-C8-D6: Apple slices built locally at `b1b66a3f9`; each adds only `EPDFForm_HasFieldValuesList`.
- CU-C8-D7: base on the pinned `apple-engine-2cd1bce46da85ad5`, head on the local framework; `Package.swift` not re-pinned (CU-C9's).
- CU-C8-D8: the native form layer shows a field repeated as boxes on every page; no layer change.
