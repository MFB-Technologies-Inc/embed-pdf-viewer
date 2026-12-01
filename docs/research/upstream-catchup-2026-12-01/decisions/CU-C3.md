# CU-C3 decisions

Decisions made while regenerating the vectors for upstream `7b7201308` and writing the work order
for CU-C4 to CU-C8. None is a Rust-only divergence.

## CU-C3-D1. The plugin generators follow upstream before the regeneration

Decision: `bd824d12e` changes three files of `tooling/plugin-conformance/src`, each to follow a
change upstream made in its own code. `fake-engine.ts` lists `repeat` in the forms service (#1190:
`DocumentFormsService.repeat`). `suites/form-current-fixtures.ts` gives the `checkbox` and `radio`
fixtures `hasValuesList: false`, as upstream's own form tests do
(`packages/plugin/form/test/predict.test.ts:70`, `box-facts.test.ts:73`). `suites/signature-plugin.ts`
answers a fill or a clear through `apply`: #1187 made `fillField` and `clearField` stage the op
`forms.setSignatureAppearance` on the change queue (`packages/plugin/signature/src/write/fill.ts`)
instead of calling the engine's `forms.setSignatureAppearance`. The document's default answer
becomes an `apply` answer for Sig2 with its `forms.updated` event, and `fill-and-clear` defers that
`apply` as it deferred the direct call.
Reason: without the signature change the generator stops on "[scenario] nothing pending as
\"draw\"" and no plugin vector regenerates; without the other two `typecheck` reports 3 errors
(`/workspaces/logs/CU-C2/head/plugconf.typecheck.log`). 2026-11-30's CU-C3-D1 rules that fixes of
this kind are port tooling, not an upstream TypeScript edit; `packages/**` is untouched.
Cost: the default `apply` answer always names Sig2 (object 2). `the-sign-here-target` fills Sig4
(the `fillField` of `ref(4)`) and is answered, with its `forms.updated` event, about Sig2. The case
covers the sign-here target, which a fill of another field keeps, so the wrong field in the answer
does not touch what it checks; it is still a fixture that says something untrue. CU-C6 should give
it its own answer when it ports #1187's plugin half and adds the `finish()` cases.
Reverse: revert `bd824d12e` and regenerate.

## CU-C3-D2. The undo of an added widget is regenerated as upstream now records it

Decision: `changes/image-fields.json` (`it-is-one-change-an-undo-takes-the-script-off-again`) and
`changes/picture-buttons.json` (`undoing-the-added-place`) are committed as the TypeScript engine
records them at `7b7201308`: the undone `forms.addWidget` reports every widget of the field in
`changedWidgets`, and the second answers `widgets: []` and names widget 93 where it named 87.
Reason: this is #1190's `addedWidgetsBack` (`formChanges.ts:447`), the undo path the repeat shares,
not a generator fault. The Rust replay fails both cases until CU-C4 ports it.
Cost: two more `change_ops` failures for CU-C4.
Reverse: none; the vectors follow the reference.

## CU-C3-D3. The evidence archives are not re-pinned here

Decision: the plugin evidence tests are run at `8981b9b5d` and after the regeneration and left as
they stand (counts in the CU-C3 report). New archive failures wait for CU-C6.
Reason: the vectors move again when CU-C4 and CU-C5 add the form-repeat and signing-flow cases and
CU-C6 adds generator cases for the uncovered lines, so a re-pin now would be repeated (2026-11-30
CU-C3-D5).
Cost: CU-C4 and CU-C5 run with the extra evidence failures.
Reverse: run the re-pin sequence now (`scripts/cu-c3/srcpins.py`, `owners.py`, `chainpins.py`,
`restamp.mts`, `repin-loop.sh`).

## CU-C3-D4. Work is routed by crate and PR, with the plan's jobs as the frame

Decision: everything `forms.repeat` needs in the engine (#1190, #1191, runtime#139), including
`hasValuesList` and the undo of an added widget, goes to CU-C4; the signing-flow runner and field
value facts (#1187's engine half) to CU-C5; every plugin crate change (#1187's and #1190's plugin
halves, #1186, #1189) to CU-C6; the wrapper surface to CU-C7 (browser, Kotlin, .NET) and CU-C8
(Swift).
Reason: the plan's job lines, applied to the failures measured here.
Cost: CU-C4 and CU-C6 both touch the form plugin's prediction (`crates/plugins/form/src/sync/predict.rs`);
CU-C4 writes the engine rows it mirrors and CU-C6 the plugin call.
Reverse: move items between jobs; each is listed with its files.

## CU-C3-D5. .NET's `forms.repeat` goes through UniFFI, not `epdf-capi`

The plan's D-1 names `epdf-capi` for .NET. The form calls .NET exposes come from the form plugin's
UniFFI records through `uniffi-bindgen-cs` (`platforms/dotnet/EmbedPDF.Viewer/Plugins/Form.Ffi.cs`),
and `epdf-capi` has no form operation (`crates/epdf-capi/src/operations.rs` names forms only as
the `includeFormFields` option). Decision: the work order routes D-1's .NET half through
`crates/plugins/form/src/ffi.rs` and `Form.Ffi.cs`.
Reason: that is where .NET's form calls already live, `duplicate` and `set_button_image` among them.
Cost: none beyond D-1's; it reads the plan's wording, it does not change the ruling.
Reverse: add form operations to `epdf-capi`, which would be a second .NET form surface.
