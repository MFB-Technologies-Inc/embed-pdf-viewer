# CU-C6a decisions

Decisions made while porting the plugin-layer changes that don't wait for the engine's new form
members: the actions crate's scratch realm, the annotation crates, the kernel's mirror, commands,
stamp and i18n. Branch `research/catchup-2026-11-30-c6a` from `b77432d9a`.

## CU-C6a-D1. The stamp plugin's `disarm` drops the annotation disarm's error

Decision: `epdf_plugin_annotation::Core::stamps_disarm` now returns `Result<(), Error>`, because
upstream's `disarmStamp` can throw out of `interaction.activateTool` while it goes back to the tool
from before the arm (`packages/plugin/annotation/src/write/stamps.ts`). The stamp plugin's
`disarm` (`crates/plugins/stamp/src/write/placement.rs`) keeps its `()` and ignores that error.
Reason: the switch is to a tool `has_tool` just found, which can't fail, and
`crates/plugins/signature/src/tools/armed_mark.rs` calls the stamp plugin's `disarm`; changing its
signature reaches into the signature crate, which is CU-C6b's.
Cost: if a tool-changed listener ever threw during that switch, TypeScript would surface it and
Rust would not. No vector or test can reach that today.
Reverse: make `StampCapability::disarm` return `Result` in CU-C6b and propagate.

## CU-C6a-D2. The kernel's `allowsField` memo keys on the whole field

Decision: `ControllerContext::allows_field` sends the field to the security service as it is
(upstream `context.ts`, #1180), and its memo, an accepted divergence that predates this run (the
`DocumentSecurity` docs), keys on the action and the field's JSON instead of the action and the
group. `crates/epdf-kernel/tests/runtime.rs` follows: `allows_field_crosses_once_per_group_and_action`
becomes `allows_field_crosses_once_per_field_and_action`, and a new
`a_refused_field_names_the_permission_its_assignment_takes` covers `fieldPermissionDenied`.
Reason: the engine now finds a signature's lock by the field's `name`, so two fields of one group
can answer differently.
Cost: a plugin that checks many fields of one group crosses into the engine once per field, not
once per group.
Reverse: key the memo on `{assignment, groupId, name}` if the crossings show in a profile.

## CU-C6a-D3. Three plugins' turn tests take the Rust port's turns over the measured mirror

Decision: `reads_and_writes_settle_on_the_typescripts_turns` in `crates/plugins/attachment` and
`crates/plugins/outline`, and `loads_and_writes_settle_on_the_typescripts_turns` in
`crates/plugins/metadata`, expect three turns fewer for every full load (attachment's fresh
`ensureLoaded` 10 to 7, metadata's 12 to 9, its two refreshes 16 and 18 to 14 and 16). The mirror's
own turns were measured with tsx on upstream's `mirror.ts` (`scripts/cu-c6a/turns.mts`: refresh
`(1, 3)`, a page read `settled@5` and `settled@8`), and `epdf-kernel`'s turn tests pin those.
Reason: the plugins' TypeScript didn't change in this range; only the mirror under them did, and
the attachment and outline vectors, whose `@@settled` order moved with #1179, replay.
Cost: these three plugins' numbers were not measured again on the TypeScript plugin. A plugin-side
turn that changed with the mirror would go unseen here.
Reverse: measure each with tsx over the real kernel and fake engine, as their doc comments say the
old numbers were.

## CU-C6a-D4. Generator cases for the new plugin code

Decision: the suites gain `scratch-script-realm` and `no-scratch-realm-without-scripting`
(`actions.ts`, with `mintScratch` and `runOwn` on the detached-realm driver),
`armed-stamp-ghost-in-a-box-and-disarm` (`annotation-tools.ts`),
`a-lender-paints-its-records-and-its-tools-ghost` (`annotation-hover.ts`), `set-ghost-in`
(`annotation-pure.ts`), `annotation-disarm-stamp` (`command-lists.ts`) and ten
`embedpdfStringsFor` cases (`i18n.ts`). The Rust harnesses follow: the actions harness calls
`createScratchScriptRealm`, the annotation harness's scripted lender takes optional `painter`,
`accentOf`, `paintOf` and `toolPaintOf`, and the i18n harness has `embedpdfStringsFor`.
Reason: no vector reached the scratch realm, `hoverGhostIn`, the disarm's return to the tool, the
lender's paint or the bundled strings (CU-C3's coverage gaps).
Cost: the scripted lender exposed a read-order difference: TypeScript's `pageModel` reads `model()`
again through `recordsByPage()`. `View::page_model` now takes that second read as a closure, which
costs one memo lookup per page read.
Reverse: drop the cases and the closure together.

## CU-C6a-D5. The armed stamp's place is kept as the caller's JSON

Decision: `AnnotationState.ghost_in` is `Option<Rc<Value>>`, the `ImageGhostPlace` as the caller
gave it, compared by identity, and `get_image_ghost` spreads it with the tool's `opacity`.
Reason: the state prints it and `getImageGhost` returns it as given, member order and the optional
`into` included; a typed struct would need its own printer to match.
Cost: Rust callers (the signature crate in CU-C6b, the FFI in CU-C8) build JSON, not a struct.
Reverse: add an `ImageGhostPlace` struct with `to_json` when CU-C8 exposes it.

## CU-C6a-D6. Work left for CU-C6b and later jobs

Decision: CU-C6a leaves these alone, by the brief's line between the crates. The form plugin's
`form-image` tool registration (it fails the 24 `stamp-api` and `stamp-placement` cases, the
`signature.json` cases whose step 1 differs at `stateChanges[30]`, and `form-design`'s
`init-with-annotation`), `paintOf`/`toolPaintOf` on the
form lender (`crates/plugins/form/src/write/lending.rs` still answers through `painter` and
`accent_of`, which the new default `paint_of` reads), the signature crate's armed mark calling
`hover_ghost_in`, the kernel's `PluginClock::today()` (upstream `clock.ts`, used only by the
form's date-signed prefill; Rust has no host calendar yet, so the fallback is a decision for that
job), `epdf-ffi`'s `RecordAccent.setting` and page items' `placeholder` and `outline` (CU-C8), and
the evidence re-pin (CU-C3-D5).
Reason: each needs the form or signature crate, or a wrapper.
Cost: until CU-C6b, 27 `cargo test` failures remain, every one in `epdf-engine` (CU-C4), the form,
signature or stamp crates.
Reverse: none needed; CU-C6b picks them up.
