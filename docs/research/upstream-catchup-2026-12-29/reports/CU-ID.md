# CU-ID: the held documentation branches

The three `docs/*-next-release-2026-12-28` branches are merged, one merge commit each, with no conflict. We read
every change against the merged Rust, the wrappers and upstream at `b220b1d59a`. Two statements were wrong, both in
the Android branch, and are corrected. None was dropped, and none is still waiting for code.

| Platform | Files | Hunks | Corrected | Dropped |
|---|---|---|---|---|
| Apple | 22 | 50 | 0 | 0 |
| Android | 26 | 62 | 2 | 0 |
| .NET | 15 | 36 | 0 | 0 |

## Corrected

| Where | It said | Why that's wrong |
|---|---|---|
| `platforms/android/docs/links-and-actions.md:658` | `OpenSequence.OFF` doesn't stop the document-level scripts | False since CU-P2. They still run, but only define their functions: `starts_scripts` in `crates/plugins/actions/src/services/policy.rs` and `starting_once` in `crates/plugins/actions/src/scripting/realm.rs`. The sentence is older than the branch, in a paragraph the branch changes. |
| `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Stamp.kt:169` | A placement on one page lands even when its caller is cancelled | Not true before this catch-up either. `place_asset` in `crates/plugins/stamp/src/ffi.rs` passes the cancel on since `3ab766f2f7`, and `place_on` checks it before it writes. |

The review of this task led to three more, in passages that the branches don't change, so the table above doesn't count them.
`LinksAndActions.md:352` (Apple), `actions.md:334` and `actions.md:519` (.NET) said the same false thing about start-up scripts
as the Android guide, and now say what it says.

## What the rest rests on

| Subject | Receipt |
|---|---|
| applying redactions and exporting annotations check their permissions | `redaction.apply` and `annotations.export` in `crates/epdf-viewer-host/src/native_engine.rs`; `protected_capabilities` in `crates/epdf-engine/src/features/signature/protection.rs`. CU-E2's `ProtectedDocument` still arrives as `permission-denied` (`crates/epdf-kernel/src/error.rs:289`). |
| who a stamped or restored import belongs to, `importedBy` | `import_annotations` in `crates/epdf-engine/src/features/annotation/transfer.rs`, `stamp_creation` and `restore_attribution` in `crates/epdf-engine/src/features/annotation/write/create.rs` |
| the scripts of one form write share the time; what a timeout does | `remaining_budget` in `crates/plugins/form/src/scripting/controller.rs`, `crates/plugins/form/src/write/values.rs`, `crates/plugins/form/src/write/reset.rs` |
| `groupedParts`, `finishCreationDraft`, a cancelled stamp on several pages | `crates/plugins/annotation/src/comments/build.rs`, `crates/plugins/annotation/src/write/drafts.rs`, `crates/plugins/stamp/src/write/placement.rs` |
| Apple's form fields and form settings, Android's zoom, turned pages, bookmarks and search colors, `OutlineModel.ActivateAsync` | the wrapper sources, which this catch-up didn't change there |

Three kinds of claim we could not check by reading. The .NET times (imports in
`platforms/dotnet/docs/articles/import-export.md:162`, scripts in `platforms/dotnet/docs/articles/actions.md:372`) were
measured before this catch-up and not again. Both guides now give the date, 29 December 2026, and say that the build was
newer than `0.0.0-dotnet.12`: `ee93d4d603`, `4daeeaf79d` and `1c9f8198d0` added the times that day, and all three build on
`a80ce0b9ed`, which is after that release's tag of 22 December. No later commit touches the import code, and
[#246](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/246), behind the script times, is still open.
That listing is no longer slow rests on `eea50683aa`, without a new measurement. What other PDF apps show of a group
is the PDF standard's rule, not a test of ours.

The samples and snippets use members that exist, with the right argument names and number types. We compiled none.
`platforms/android/docs/check-samples.py` passes: 434 Kotlin fences in 29 files.

## Still to change, by the wrapper tasks

The merged code made these passages false or incomplete, and the branches don't correct them. CU-SW has the Apple column,
CU-KT the Android one, CU-NET the .NET one. We read each passage against the code named beside it. "Incomplete" means that
the passage is true for some apps only.

We searched the guides, the API comments of the wrappers, the samples and the snippets for: opening scripts and
`openSequence`, the document trigger, alert, page and print requests, the UI handler, `openUri` and addresses without a
scheme, `saveFile` and the commands platform, a cancelled `prepareSignature`, `annotations:*:self`, and `unsupported`. We
searched by those words, so a passage that says it in other words can be missing. The demo apps, the generated Swift,
Kotlin and C# bindings, and every other subject of the catch-up are unsearched.

Paths are short: Apple guides are in `platforms/apple/EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/`, Apple sources in
`platforms/apple/EmbedPDF/Sources/EmbedPDF/`, snippets in `platforms/apple/EmbedPDF/Snippets/`. Android guides are in
`platforms/android/docs/`, sources in `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/`, samples in
`platforms/android/embedpdf/samples/src/main/kotlin/com/embedpdf/samples/`. .NET guides are in
`platforms/dotnet/docs/articles/`, sources in `platforms/dotnet/EmbedPDF.Viewer/`, samples in
`platforms/dotnet/samples/EmbedPDF.Docs.Samples/`.

### Opening a document

| What the text must say | Receipt | Apple | Android | .NET |
|---|---|---|---|---|
| `auto` also starts when the Stage first shows a page, which is usually before a click. A UI handler or a user's action still starts it. | `report_page_state` and `install_ui`, `crates/plugins/actions/src/lifecycle/open_sequence.rs` | `LinksAndActions.md:203-205`, `Plugins/Actions.swift:84-87` | `links-and-actions.md:587-591`, `compose-reader.md:406-409`, `opening-and-saving.md:675`, `Actions.kt:134-137` | `actions.md:220-221`, `actions.md:425-427`, `Plugins/Actions.Types.cs:134` |
| A page the app or the user chose stays, and so does a restored place. The opening's own page change is then `inert`. | `crates/plugins/stage/src/services/placement_latch.rs`, `crates/plugins/stage/src/view/lifecycle.rs:135` | `LinksAndActions.md:224-229` | `links-and-actions.md:608-615`, `compose-reader.md:406-409` | `actions.md:441-446` |
| With the document trigger off, the opening actions don't run either. | `run_opening_steps`, `crates/plugins/actions/src/lifecycle/open_sequence.rs:114` | `LinksAndActions.md:207`, which says the opposite | `links-and-actions.md:583`, `Actions.kt:135-137` (incomplete) | `actions.md:453` (incomplete) |
| For a PDF that prints itself, the rule and the handler must be there before the Stage shows the page. The opening runs once, and a print without a handler is dropped. | `run_open_sequence_op` in `open_sequence.rs`; `fire_print_through_adapter`, `crates/plugins/actions/src/lifecycle/document_events.rs` | `LinksAndActions.md:215-222` | `links-and-actions.md:597-606` | `Actions.cs:218-229`, whose comment says that the handler starts the opening |
| A click starts the start-up scripts only in an app without the Stage (incomplete). | `note_user_activity`, `open_sequence.rs` | | `links-and-actions.md:405-406`, `LinksAndActions.kt:214-215` | `actions.md:205-206` |
| Start-up scripts can read the identity before the app replaces it, with `auto` too: it can only be set on an open document. | `ActionsJavaScriptConfig`, `crates/plugins/actions/src/ffi/sandbox.rs:93`, has no identity | `LinksAndActions.md:381-383`, which names only `.headless` | `links-and-actions.md:666-681` (silent) | `actions.md:416-422` (silent) |

Without the Stage, `auto` works as before. So `LinksAndActions.md:252-254`, `links-and-actions.md:632-634` and
`actions.md:460-463`, which are for apps that draw their own pages, stay right.

### What a script asks for

Receipts for the first five rows, by request:

- A print from an action's script: `replay_external`, `crates/plugins/actions/src/scripting/executor.rs:181`, which calls
  `fire_print_through_adapter` in `crates/plugins/actions/src/lifecycle/document_events.rs`. The document's own Print action
  calls it too, without a context (`crates/plugins/actions/src/dispatch/run.rs:529`).
- A print from a form field's script, and every alert and page change: `surface_script` in
  `crates/plugins/actions/src/scripting/surface.rs`.
- Who takes a request, and how handlers stack: `crates/plugins/actions/src/services/ui.rs`.

| What the text must say | Apple | Android | .NET |
|---|---|---|---|
| The print handler gets every print a script asks for, whatever the `print` row says. For a script's print it decides by `origin` and `phase`, both `User` for a person. No context means a Print action that the `print` row already let through: print it. `.block` in that row stops only such an action, not a script's print. | `LinksAndActions.md:153`, `LinksAndActions.md:178`, `LinksAndActions/HandleActions.swift:20` | `links-and-actions.md:334`, `links-and-actions.md:383`, `links-and-actions.md:410-412`, `LinksAndActions.kt:219-221` | `actions.md:349-350`, `Actions.cs:52-53` |
| A page change that no handler takes goes to the Stage, under the `goto` rule. | `LinksAndActions.md:179`, `Plugins/Actions.swift:232-234` | `links-and-actions.md:335`, `links-and-actions.md:655`, `Actions.kt:444-446` | `actions.md:351` |
| A handler that declares no `alert` passes the alert on, to an older handler and then to the viewer's own way. With no handler that has `alert`, the `alert` row is asked first (`surface.rs:178-183`): `report` drops it with a `blocked` diagnostic, the default for an alert at opening, and `block` drops it without one. An alert that the row lets through and nobody takes gives `no-adapter`. | `LinksAndActions.md:134-135`, `LinksAndActions.md:155`, `Plugins/Actions.swift:190-192`, `Plugins/Actions.swift:232-234` | `links-and-actions.md:327`, `links-and-actions.md:382`, `Actions.kt:444-446` | `actions.md:178`, `actions.md:219-220` (incomplete) |
| There is an `alert` row: `allow` for `user` and `hover`, `report` for `lifecycle`. It decides for the viewer's own way. An app's handler gets every alert. | `LinksAndActions.md:162-167`, `LinksAndActions.md:179`, `Plugins/Actions.swift:64-66` | `links-and-actions.md:282-289`, `links-and-actions.md:324-327`, `Actions.kt:104-105` | `actions.md:147-160` |
| Handlers stack: a second one doesn't replace the first. `null` takes out all of them and turns the viewer's own way off until its registration is unregistered. | `LinksAndActions.md:138-140`, `Plugins/Actions.swift:500` | `links-and-actions.md:432-433`, `Actions.kt:707` | `actions.md:217-218`, `Plugins/Actions.cs:225` |
| The default for `uri`, `print` and `submitForm` is `allow` for `user`, not `adapter` (`default_policy`, `crates/plugins/actions/src/services/policy.rs`). | `LinksAndActions.md:166-167` | `links-and-actions.md:288-289`, `links-and-actions.md:322`, "Leave the row on `ADAPTER`" | none: `actions.md:253-254` stays right |
| `www.` and `//host` arrive as `https://…`. Any other address without a scheme is refused (`sanitize_external_uri`, `crates/plugins/actions/src/external_uri.rs`). | `LinksAndActions.md:142-143`, `LinksAndActions/HandleActions.swift:12-17` | `links-and-actions.md:427-430` | `actions.md:33-34` |
| The alert of a calculation counts for what caused it, not for the person (`CU-P3.md`). | | | `actions.md:210-211` |

What each sample handler must do. A check that reads `context?.origin == USER && context?.phase == USER` is wrong for a print:
it ignores a person's click on a Print button, which comes without a context.

| Handler | Now | Must |
|---|---|---|
| Android `LinksAndActions.kt:219-221`, and its copy at `links-and-actions.md:410-412` | prints every request | print when `context` is `null`, or when `origin` and `phase` are both `USER` |
| .NET `Actions.cs:52-53` | shows the print dialog for every request | the same check. The `print-on-open` sample (`Actions.cs:217-230`) uses this handler too, and there the check would drop a print that an opening script asks for, so it needs a handler that prints that as well |
| Apple `LinksAndActions/HandleActions.swift:20` | is empty, so it prints nothing | nothing for now. Once it prints, the same check with `nil` |
| Apple `LinksAndActions/HandleActions.swift:21-25`, `alert` | checks only `origin` | check `phase` too. An alert always has both |
| Apple `LinksAndActions/TryARule.swift:9` | logs every print | nothing: it only shows what arrives |

### Saving through the commands

Receipts: `StandardCommandsPlatform` and `save_file` in `crates/epdf-viewer-host/src/commands.rs`, `CU-K4.md` and
`CU-H.md`. When `saveFile` throws, the command fails with that error and the document stays unsaved. Returning counts as
saved. A save that takes long, or that the user may cancel, needs a `ViewerPlatform`.

| Platform | Passages |
|---|---|
| Apple | `Commands.md:57-61`, `Plugins/Commands.swift:105-107`, `Commands/UploadFromACommand.swift:16-33`, which reports a failure after `saveFile` returned |
| Android | `plugins.md:272-275`, `concepts.md:362-366` (a `StandardCommandsPlatform` that throws no longer stops the viewer), `Commands.kt:162-167` |
| .NET | `commands-and-panels.md:36-37`, `commands-and-panels.md:45-46`, `concepts.md:390-394`, `Plugins/Commands.Types.cs:251-257`. All four are true until CU-NET stops swallowing the error at `Plugins/Commands.cs:343-344`. |

`document:download` and `snapshot:save` still fail with `unsupported` when nobody saves, but a `ViewerPlatform` that saves is
now enough. That makes these incomplete: Apple `Commands.md:49-51` and `Plugins/Commands.swift:526-529`; Android
`plugins.md:365-366` and `Commands.kt:641-646`; .NET `commands-and-panels.md:35-36` and `Plugins/Commands.cs:385-390`.

`unsupported` itself now also means that nobody saves or picks a file (`nobody_does`, `crates/epdf-kernel/src/platform.rs`).
The three descriptions of the code don't say so, nor do the guides' error tables: Apple `PDFError.swift:53` and
`Concepts.md:248`; Android `PdfException.kt:68` and `concepts.md:405`; .NET `PdfErrorCode.cs:21` and `concepts.md:307`.

### A cancelled `prepareSignature`

The viewer now cancels a signing whose caller had gone before the answer came (`GiveBack`,
`crates/epdf-viewer-host/src/native_engine.rs`, and `CU-E3.md`). `Plugins/Signature.swift:716-717` and
`Plugins/Signature.cs:218-220` say that a late cancel may leave one parked. As we read those two
wrappers, the call now either throws and leaves nothing, or returns the signing.

Android keeps a gap. `bridgedCancellable` (`Bridging.kt:121-133`) drops an answer that reaches a cancelled caller, and
`prepareSignature` passes no `onDiscard`, so a cancel in that moment still leaves the signing pending. CU-KT can close the
gap with an `onDiscard` that cancels the signing, and then change `signatures.md:463-464`, the comment at
`signatures.md:431`, `Signatures.kt:216` and `Signature.kt:917-918`. Until then those are true, but for a much shorter time.

### Two more, and one that needs nothing

- `forms-and-signatures.md:305` (Android) says that the script engine starts when the cursor first enters a field. In a
  document with start-up scripts it starts with the opening.
- A start-up script that fills in a field leaves unsaved changes at once, without a handler or a click.
  `LinksAndActions.md:212-213`, `links-and-actions.md:595` and `actions.md:434-435` are right, but matter to more apps now.
- An open whose scope has `annotations:*:self` and whose identity has no `userId` is now refused (`CU-E3.md`). The guides
  already say that `:self` needs one: `Permissions.md:113-115`, `permissions.md:162-163` (Android), `permissions.md:169-171`
  (.NET).

The generated pages under `docs/content/native` and `website/src/content/docs/native` still have the old text of all three
branches. Generating them again belongs to the release step.
