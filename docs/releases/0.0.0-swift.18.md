The `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI` libraries. Everything in `docs/releases/0.0.0-swift.17.md` still applies except as below.

SwiftPM: `.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.18")`

## Breaking changes from 0.0.0-swift.17

An app that shows forms only through `PDFReaderView` changes nothing. The breaks are in the parts a hand-built reader uses.

`FormLayer.init` takes `drawnRevision`, its first parameter, where it took `revision` ([`9ebfbbf46`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/9ebfbbf46)). The value is a different one: the revision of the image the page shows, not of the one it asked for. Don't pass `renderRevision(for:)` under the new name, since it moves before the new image is up.

```diff
 FormLayer(
-  info: info, model: form, passesTouches: reader.forwardsDrags,
-  revision: reader.renderRevision(for: page.page), visiblePage: page)
+  drawnRevision: reader.presentedRevision(for: page.page), info: info, model: form,
+  passesTouches: reader.forwardsDrags, visiblePage: page)
```

`StageReaderView.init` has a new parameter, `overlayTakesTap`, between `pageOverlay` and `onLinkActivation` ([`cf41371e9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/cf41371e9)). It has a default, so most calls compile unchanged. One that passes `pageOverlay:` inside the parentheses and the link handler as an unlabelled trailing closure doesn't compile in the Swift 6 language mode, and gets a deprecation warning in the Swift 5 mode. Move the handler inside, with its label:

```diff
-StageReaderView(model: reader, pageOverlay: overlay) { activation in open(activation) }
+StageReaderView(model: reader, pageOverlay: overlay, onLinkActivation: { activation in open(activation) })
```

`FormLayerModel` has a second initializer ([`c31b8e3e8`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c31b8e3e8)), so `let make = FormLayerModel.init` with no type is ambiguous. Write `FormLayerModel.init(form:signature:)`.

## Added

Annotation sync, off by default (upstream #1216, #1235, #1236, #1239; [`6ba4aa4cd`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/6ba4aa4cd)). Open a document with `sync: true`, and `PDFViewer.sync(for:)` gives a `DocumentSync`. `observeChanges()` streams a `SyncChange` for each local write, `apply(_:author:origin:)` applies one from another copy of the same file, and `snapshot()` returns everything that differs from the file as opened. Your app moves the changes between copies: there's no server transport and no offline store.

```swift
let info = try await viewer.open(data, sync: true, annotationNamePrefix: "alice:")
let sync = viewer.sync(for: info)
for await change in try await sync.observeChanges() {
  send(try DocumentSync.stringifyChange(change))
}
```

`apply(_:origin:)`, without an author, trusts the records and checks nobody's rights. For a change that came from a person, pass a `SyncAuthor` you built from your own authenticated session, never from the records. Adding, deleting, reordering or rotating pages, flattening, and applying redactions pause the exchange until you save the document and open it again; `apply` and `snapshot()` then throw `needsNewBase`, and the stream goes quiet without an error. `PDFError.Code` also gains `syncDisabled` and `otherVersion`.

All three `open` calls gain `sync` and `annotationNamePrefix`, both with defaults.

`FormLayerModel.init(form:signature:presentedRevision:renderRevision:)` makes a model that keeps each committed text in its box until the page shows an image asked for after that commit ([`c31b8e3e8`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c31b8e3e8), [`7d06a8ad3`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/7d06a8ad3)). `PDFReaderModel` uses it. If you build the model yourself, pass both revisions from the same reader:

```swift
let form = FormLayerModel(
  form: formCapability, signature: signatureCapability,
  presentedRevision: { reader.presentedRevision(for: $0) },
  renderRevision: { reader.renderRevision(for: $0) })
```

`init(form:signature:)` still works, but a text committed while an earlier image is being drawn then goes with that image, and its box shows the old value until the next one. If you draw the page images yourself, call `StageReaderModel.pagePresented(_:revision:)` before `FormLayerModel.pageRendered(_:)`. Until the first `pagePresented(_:revision:)` with a revision above 0, the model behaves as if it had no revisions.

`StageReaderView`'s `overlayTakesTap` says whether your page overlay takes a tap at a point in the page's frame ([`cf41371e9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/cf41371e9)). The reader does nothing with a tap or a double tap it returns `true` for: it follows no link, clears no selection and doesn't zoom. A drag the active tool takes still goes to the tool.

`FormLayer.takesTap(at:on:info:model:passesTouches:)` is public, so a hand-built reader can answer `overlayTakesTap` for its form layer ([`7a3af6dd0`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/7a3af6dd0)). `PDFReaderView` already does. Give it the same `passesTouches` as the layer. It measures every pair of boxes on the page once per tap, which a page with hundreds of fields would notice first.

```swift
overlayTakesTap: { page, point in
  guard let info = session.pageInfo(for: page) else { return false }
  return FormLayer.takesTap(
    at: point, on: page, info: info, model: form, passesTouches: session.reader.forwardsDrags)
}
```

## Changed

Committed text no longer gives way to the old value while the page is drawn again ([`9ebfbbf46`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/9ebfbbf46), [`c31b8e3e8`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/c31b8e3e8)). In 0.0.0-swift.17 the box let go of the text as soon as a new image was asked for. The cost: if that image fails to render, the text stays in the box until a later image shows or the page unloads, also after an undo.

In `PDFReaderView` a tap or a double tap in a field's tap area goes to the field alone ([`cf41371e9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/cf41371e9)). It used to reach the page as well, so a double tap on a checkbox zoomed and a link under the tap area opened. A tap on a field therefore no longer clears a text selection, and a double tap only presses the box twice: a push button runs its action twice.

On iOS, opening a dropdown runs its widget's action, once per opening, and ends an edit in another box ([`17cc725f6`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/17cc725f6)). Before, it did neither on the versions we tried (iOS 26.5, 26.7.3 and 27.3), because the tap gesture beside the SwiftUI `Menu` never fired. We haven't tried iOS 17 or 18. The dropdown is now a UIKit button with a `UIMenu`. If your viewer has the actions plugin, expect a document's dropdowns to run actions that didn't run in 0.0.0-swift.17.

A box's tap area stops at the page's edge ([`73aefc868`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/73aefc868)). It could reach over the next page. The distance to the nearest edge now limits the area on all four sides, so a small box near an edge is harder to hit, and one that touches the edge takes a tap only on itself.

Text the form refuses stays as the widget's draft and in its box ([`ed0027173`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/ed0027173)), and it stops each `sign(_:with:)` and `finish(_:with:)` with `invalid-input` until someone corrects it or its page unloads. An unload, such as scrolling the page out of view, tries the text once more and then drops it. A signing after that seals the field's old value, so check `lastRejection` when a write is refused. In 0.0.0-swift.17 the refused text was dropped, so the next `sign(_:with:)` went through and sealed the field's old value. A form reset doesn't clear the refused draft.

Text that is refused or fails after its page unloaded doesn't come back as a draft, even when the page loads again ([`8ad18707f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/8ad18707f)). Nor does it in a box the model has read as disabled, where nobody could correct it ([`d60e71df4`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/d60e71df4)): it stops one signing at most, and `lastRejection` or `error` holds the outcome until a later write replaces or clears it. Text doesn't come back either when its box has had newer text typed or committed since. The cost is that the text is gone, even when the failure was a passing one. Text typed before the box was disabled is still tried once.

On a disabled box, `commitText(_:for:)`, `select(_:for:)` and `setDraft(_:for:)` do nothing, and a press on a signature or image box does nothing either ([`207955ab6`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/207955ab6), [`89c1602bb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/89c1602bb)).

`error` is cleared by different things ([`86f7700a0`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/86f7700a0), [`a1fc6878f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a1fc6878f)). A value the form refuses no longer clears it. A signature or image target that was set now does, and so does a press whose action went to the actions plugin, even if the plugin then blocks the action or it fails, because the result doesn't say. A `focus(_:)` or `focusNext(backward:)` that fails now lands in `error`; it was dropped before.

`focus(_:)` and `focusNext(backward:)` return `false` and move nothing while `mode` isn't `.fill` ([`392b5f385`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/392b5f385)).

`focusedWidget` is `nil` as soon as a box's blur is reported, not once the form answers ([`07fa6e4cb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/07fa6e4cb)), so an app that watches it can see `nil` between two boxes. It's also `nil` when the box's page unloads ([`638980a5a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/638980a5a)), and when the form moved the cursor into a box whose editor never took it ([`4832f0a35`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/4832f0a35), [`93248e896`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/93248e896)). It used to keep naming the box in those two cases, and also after the blur of a box that was focused a second time. Focusing that box again then changed nothing. An editor whose page unloads before it has the keyboard no longer opens by itself when the page is back ([`a2e7aceac`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a2e7aceac)).

The form hears of each cursor move once, in order, and of a blur only after that box's drafts are written ([`638980a5a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/638980a5a), [`2750463e8`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/2750463e8)). A page that unloads with the cursor in one of its boxes now reports that blur, so the box's on-blur action runs. `focusNext(backward:)` waits for those reports, so it starts from the box the person left. Nothing bounds the wait: a write that never returns holds Next and every later report. A Next that waits for a write moves nothing once another text box was tapped, and two Nexts pressed during one wait move one box. A blur doesn't wait for a `commitText(_:for:)` still under way: use `setDraft(_:for:)` and `commitDraft(for:)` for text the blur should follow.

If your own view reports the cursor, report it through the model. `focusedWidget` no longer follows a focus you send straight to `FormCapability.notifyWidgetEvent(_:widget:event:)` without `controlFocused(_:)` ([`02a0871e0`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/02a0871e0)), and `controlBlurred(_:)` for a box that never reported its focus tells the form nothing ([`5798cdc0e`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/5798cdc0e), [`638980a5a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/638980a5a)). `controlFocused(_:)` does nothing for a box on a page the model hasn't loaded.

A cancelled signing call now stops ([`adfd27390`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/adfd27390), [`721e56075`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/721e56075)). `sign`, `completeSignature` and `addValidationInfo` ignored a cancel and sealed the document anyway, and `prepareSignature`, `cancelPending`, `fill`, `clearField` and `place` ignored it too. A write or a seal that has started still lands.

A write cancelled while it runs still reports what it changed, so the annotation list no longer misses a change the document holds ([`220c2146b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/220c2146b)). An undo is no longer refused because another person's write changed only who last edited the annotation, and undoing the creation or deletion of a note's popup no longer overwrites what changed on the note since (upstream #1235, #1239; [`b542731bd`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b542731bd), [`b55033cfe`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b55033cfe)).

`importValues(_:)` takes only strings inside a list box's list, and reports the field as failed for a number, a boolean or `null` ([`f8efb2908`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f8efb2908)). `[1]` used to pick the option `"1"`. When a retry of a failed document fails again, the error's `name` is `PluginError`, as it is for a failed open ([`6219ef57b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/6219ef57b)); check `code` instead.

Clearing a search empties `SearchModel` even when its observation ends meanwhile ([`6ae0d03bb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/6ae0d03bb)). Starting the script engine no longer uses up the first script's time limit ([`827ee03d8`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/827ee03d8)).

PDFium moves from `2f366eae3` to `5eeb6e4bd` (2026-12-11), through the runtime fork at `97f36fbb2` (upstream runtime `4e1acb1cf`), up from `15ef16e5f`. One export changes: `EPDFDoc_ExportDictCanonicalToOwnedBuffer` takes a sixth argument, `skip_metadata_strings`. A caller built against five can crash, so don't pair this runtime with older bindings.

## Validation

At [`ff7dfffaf`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/ff7dfffaf), against an engine built locally from this tree, the full package passed on macOS (137 tests in `EmbedPDFUITests`, 640 in `EmbedPDFTests` and 260 in `EmbedPDFModelsTests`) and on the iPhone 17 simulator with iOS 26.5 (133, 640 and 260).

At [`17cc725f6`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/17cc725f6), `EmbedPDFUITests` passed again on macOS (138) and on the iPhone 17 simulator with iOS 26.5 (134). On an iPhone SE (3rd generation) with iOS 26.7.3, the demo's `FormLayerTests` (7) and `ComboBoxActionTests` (8) passed. Opening the demo's `country` dropdown by hand on that phone, 10 times with a tap, 5 with a one-second hold and 5 with a hold that slid to a choice, ran its action 20 times. The ninth `ComboBoxActionTests` test, added at [`03f8468ec`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/03f8468ec), ran on the iPhone 17 simulator with iOS 27.3 only. The package suites didn't run on the phone.

## Known gaps

No public event says that an annotation change came from `apply`, so an app can't tell another person's change from its own in the annotation events.

A committed text can still go one image early. That happens when something else redraws the page between the start of the commit and its write, such as an earlier commit or an annotation edit. The box then shows the old value until the next image.

Refused text is lost when its page unloads, and with its document when the reader opens another or closes. Two boxes of one field keep separate drafts, so text typed in one doesn't show in the other until it is written.
