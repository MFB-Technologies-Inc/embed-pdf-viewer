The `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI` libraries, caught up with upstream `embedpdf/embed-pdf-viewer` `b220b1d59a` (3.11.0). Your app can now open links, save, pick files and show messages for the viewer through one object, and signing can state facts about the signer and work without a field. The guides grew from a few articles to one for every subject the package has. Everything in `docs/releases/0.0.0-swift.22.md` still applies except as below.

SwiftPM: `.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.23")`

This release needs a new Apple engine. The PDFium runtime moves from the runtime fork's `e7735d392` to `50b3b31de`, its merge of upstream runtime `66a4f21c7`, which takes PDFium from `fb13be4ab` (2026-12-18) to `093577486` (2026-12-22). One export is added, `EPDFForm_CreateMergedField`; none is removed.

## Breaking changes from 0.0.0-swift.22

An exhaustive `switch` needs two new cases ([`992146bad9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/992146bad9)). `DocumentEvent.idChanged(documentId:previousDocumentId:)` says that a loading tab got its final id. It arrives on every open from bytes and can come before `.opened`, so move anything you keep by id. `LinkActivation.openedUri` says that your platform object already has the address: don't open it again. It only comes once you set one that opens addresses.

```diff
 switch event {
+case .idChanged(let id, let previous):
+  tabs[id] = tabs.removeValue(forKey: previous)
 case .opened(let document):
```

The members of `StandardCommandsPlatform` can throw ([`910df6262b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/910df6262b)). A type that conforms needs no change. Code that calls them itself, such as a test, needs `try`. What `saveFile` throws fails the command, and the document stays unsaved; throw `HostError.Failed(detail:)` to say why.

`field` is optional in `SignatureSignInput` and `SignaturePrepareInput` ([`f2054e6a15`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/f2054e6a15)), so code that reads it back must unwrap it.

Code that builds these records by hand, in a test or a preview, has new arguments to pass: `field` in `SignaturePrepared`, `claimedAttributes` and `claimedAttributesProblem` in `SignatureVerdict`, and `alert` in `ActionPolicy`. `ActionsConfig` takes an `ActionPolicyPatch`, whose members are all optional, so a policy you set there compiles as it is.

## Behaviour that changes without a compile error

These need no edit to compile, so read them if your app opens documents with actions or JavaScript, saves through commands, or restricts what a user may do.

Default action policy ([`1908283ff9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1908283ff9), [upstream #1324](https://github.com/embedpdf/embed-pdf-viewer/pull/1324)). Three rows of the default policy read `.allow` for something the user did, where they read `.adapter`: `uri`, `print` and `submitForm`. A new row, `alert`, allows a script's messages when the user or a hover set them off and only reports the ones a script asks for by itself. `.allow` means that your UI handler gets the request, or, when it doesn't take it, the object you pass to `setPlatform(_:)` (see Added). Without either, a link or a message still shows nothing. A policy you stored with `.adapter` works as before, but code that compares a row with `.adapter` no longer matches the default. A script can't open a website, whatever the policy says.

A handler for alerts gets every alert, whatever the `alert` row says. Check the origin and the phase in its options, and drop the ones nobody asked for.

A script's `print()` reaches your handler whatever the `print` row says, including from a script that runs as the document opens ([`a2fea56472`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a2fea56472)). It still needs `doc.print`. The context says who asked. No context means the document's own Print action, which the row has already let through. If your handler prints without looking, change it:

```diff
 func print(context: ActionUiContext?) {
+  guard context.map({ $0.origin == .user && $0.phase == .user }) ?? true else { return }
   Task { @MainActor in printDocument() }
 }
```

Opening actions now run in apps where they never ran ([`a2fea56472`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a2fea56472), [upstream #1317](https://github.com/embedpdf/embed-pdf-viewer/pull/1317)). `openSequence: .auto`, the default, starts them when the stage first shows a page, where it used to wait for a UI handler or the user's first action. With JavaScript on, the document's start-up scripts run then too, so a document can have unsaved changes as it opens. `.off` leaves the opening actions out, and start-up scripts then only define their functions for other scripts. What a start-up script changes happens once. The page the document wants to open on gives way to one your app or the user already chose, and a script's page change reaches the stage without a handler.

UI handlers stack ([`1908283ff9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1908283ff9)). A second `setUIHandler(_:support:)` goes in front of the first and doesn't replace it, so unregister the one you want gone. `nil` takes them all out and stops scripts from changing the page until you unregister what that call returned. `ActionUiSupport` has a new `openUri`, `true` by default. A handler that's only there to print must pass `ActionUiSupport(openUri: false)`, or it takes every address from your platform object.

Addresses arrive whole ([`78ca0895b9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/78ca0895b9)). A document that says `www.example.com` gives your handler `https://www.example.com`. Only `http`, `https`, `mailto` and `tel` arrive, and a web address without a valid host is refused.

Who started it now counts through calculations ([`4726b1da52`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/4726b1da52), [upstream #1317](https://github.com/embedpdf/embed-pdf-viewer/pull/1317)). A submit, print or alert that follows from a script running by itself carries that script's origin, not the user's, and a start-up script's submit counts as the document's. A script's `setFocus()` follows the `goto` row when the field is out of view, and a focus still waiting for its page is dropped when the view goes somewhere else. While something listens to `FormCapability.submissions`, a submit counts as taken.

In scripts, `this.pageNum` is the page that shows. `field.page` has a value, `getAnnot()` and `getAnnots()` also find annotations on the page that shows, and `getAnnot()` without a page answers `null`. A script engine of your own gets the fields' pages in its input ([`55aadb8890`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/55aadb8890)).

Saving through `document:download` ([`2a7ed3f544`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/2a7ed3f544), [`12a0f6c90b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/12a0f6c90b)). With nobody to save the file, the command fails with `.unsupported` and the document keeps its unsaved changes; it used to report success and save nothing. `snapshot:save` fails the same way. The document's did-save actions run, and the changes count as saved, once your app has stored the file. Saves of one document take turns. Closing the document while the file is being made stops the save, and once your app has the file the save runs to its end.

When both a commands platform and a platform object save files, they get different saves. `document:download` and `snapshot:save` go to the commands platform's `saveFile`, and `saveDocument(_:mode:)` goes to the platform object. Pass `savesFiles: false` to `setCommandsPlatform(_:savesFiles:)` to send all of them to the platform object.

`document:download` and `document:print` are enabled only for an open document that may do them ([`1c6c8b6946`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1c6c8b6946), [#220](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/220)). `document:print` is always disabled in a native app, because there's no printer for it. It never printed here. Give your print button its own action.

Applying redactions needs `doc.redact`, `doc.pages.modify` and `doc.annotate.modify`, flattening pages needs the last two, and exporting annotations needs `doc.annotate.read` and `doc.download` ([`0e4dc8d4f2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/0e4dc8d4f2), [`a326dd3087`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/a326dd3087), [#139](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/139), [#205](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/205)). Without them the call fails with `.permissionDenied`. If you set a scope, check that it has them.

An open whose scope has a permission for the user's own annotations only, such as `annotations:update:self`, fails with `.invalidInput` when the viewer's identity has no user id ([`dc081f4d50`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/dc081f4d50)).

Imported annotations carry your viewer's identity ([`2584a851a2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/2584a851a2), [#148](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/148)). An import that stamps an author writes the identity's name, user and group; one that restores the original authors records who imported them.

`SIGNATURE_POLICY_VERSION` moves from 8 to 9 ([`86dd22437f`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/86dd22437f)), and signature analysis reports `policyVersion` 9. If you store results, validate again.

## Added

A platform object for the viewer ([`992146bad9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/992146bad9), [upstream #1307](https://github.com/embedpdf/embed-pdf-viewer/pull/1307), [upstream #1309](https://github.com/embedpdf/embed-pdf-viewer/pull/1309), [upstream #1317](https://github.com/embedpdf/embed-pdf-viewer/pull/1317), [upstream #1329](https://github.com/embedpdf/embed-pdf-viewer/pull/1329)). `PDFViewer.setPlatform(_:)` takes an object that conforms to any of `ViewerURIOpener`, `ViewerFileSaver`, `ViewerFilePicker` and `ViewerAlertPresenter`. The viewer asks it when no handler of a document's own takes the request. The stamp and attachment tools get their file from the picker, and a file picked after the user switched tools isn't placed. An error your opener or presenter throws is reported without your own text.

`saveDocument(_:mode:)` beside `save(_:mode:)`. `save` still returns the bytes and never learns what became of them. `saveDocument` hands the file to your `ViewerFileSaver`, waits for the answer and returns `.saved` or `.cancelled`; the document counts as saved only after `.saved`. Whatever your saver throws fails the save, a `CancellationError` included, so return `.cancelled` when the user backs out.

```swift
struct Saver: ViewerFileSaver {
  let destination: URL
  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    // A snapshot or an attachment comes here too. This app takes neither.
    guard context.kind == .document else { throw CocoaError(.featureUnsupported) }
    try file.bytes.write(to: destination, options: .atomic)
    return .saved
  }
}
try viewer.setPlatform(Saver(destination: url))
let outcome = try await viewer.saveDocument(document)
```

Facts about the signer ([`2cdbecbb40`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/2cdbecbb40), [`992146bad9`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/992146bad9)). `sign`, `finish` and `setSigner` take `claims:`, such as `SignatureClaims([.emailAddress("ada@example.com")])`, and `SignatureVerdict.claimedAttributes` reads them back. They're the signer's own words and nobody verified them, so say that where you show them.

Signing without a field ([`e87f890951`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/e87f890951)). Leave `field` out of `SignatureSignInput` and the engine makes an invisible one, named in the result. It needs `doc.sign`, and it can't carry a mark.

`SignatureCapability.reveal(_:)` scrolls to a signature field ([`8c36e8aa79`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/8c36e8aa79), [upstream #1330](https://github.com/embedpdf/embed-pdf-viewer/pull/1330)). `FormCapability.submissions` streams what the user submits. `AnnotationCommentThread.groupedParts` has the comments of annotations grouped with one in the thread ([`1c202ae434`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/1c202ae434), [#145](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/145)). `SyncDrop.authorId` names whose change was dropped ([`48880c1597`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/48880c1597)).

## Fixed

A form write that runs more than one script no longer fails with `.operationFailed` when JavaScript is on ([`0b28bbb0d5`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/0b28bbb0d5), [#138](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/138)). `finishCreationDraft()` returns the annotation it made for a polygon or a polyline ([`19d1ff20b2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/19d1ff20b2)). Cancelling a stamp placement stops it with `.operationCancelled`, and stamps already placed stay ([`3ab766f2f7`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3ab766f2f7), [#169](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/169)). A cancelled `prepareSignature` leaves no signing pending ([`09d3dcd1ba`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/09d3dcd1ba)). An annotation's action runs when its reference names no page, on the page you pass beside it ([`0d1390cd14`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/0d1390cd14), [#200](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/200)).

In the reader, form fields take taps under every tool that fills forms ([`78b7e10303`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/78b7e10303), [#152](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/152)), a form settings change reaches the boxes on screen ([`8cf0c55e0c`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/8cf0c55e0c), [#160](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/160)), and submitting a search again no longer leaves the hit list in an old order ([`dd695f6ea2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/dd695f6ea2), [#126](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/126)).

## Documentation

New articles bring the guides level with the web docs wherever the package has the feature: pages, outline, attachments and metadata, undo, several documents, rendering, viewing, free text, comments, annotation tools, stamps, measurements, redaction, sync, import and export, permissions, building forms, form data, signatures, signing flows, commands, panels and toolbars, theming, translations, links and actions, security, and known limits. Every sample compiles in `platforms/apple/docs.sh`. The SwiftUI ones have been compiled, not driven on a device.

The docs were wrong in places. These are the corrections most likely to change your code:

- `save(_:mode:)` finishes an ink drawing that waits for its next stroke. You don't need `finishInkDraft()` first.
- A drag under the default `pointer` tool never moves an annotation in the reader. A tap selects one, and the `pan` tool moves and resizes it.
- `movePages(_:to:)` takes `.start`, `.end`, `.before(page:)` or `.after(page:)`, not an index.
- A document's outline, metadata and attachments are empty until `ensureLoaded()`.
- A `nil` scope follows the PDF's own permission flags. It doesn't grant everything.
- `draftContents(_:of:)` sends plain text, so the next keystroke drops the styling of single words.
- `sign` certifies without `allowCertify`, which only `canCertify()` and `place` read.
- A text box takes the standard font names only. There's no way to register a font.
- After a storage failure on a server-order document, every engine call throws `recoveryRequired`, reads and `save` included.
- `StageViewState` isn't `Codable`. The article on viewing pages shows a position that restores.

If you copied the samples that open a web link or save a redacted document, take the new ones. `import EmbedPDFBindings` is documented for targets that turn on `MemberImportVisibility`, which don't compile without it.

## Validation

At [`9fae5c6e92`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/9fae5c6e92), `swift test` passed on macOS arm64 (156, 721 and 358 tests, and 8 XCTest cases), and the iPhone 17 simulator on iOS 27.3 passed 358, 721 and 159. `check-swift-api-coverage.py` exits 0 over 946 members (774 mapped, 172 exclusions), and `platforms/apple/docs.sh` passes. `cargo test --workspace` passed 5,216 tests at [`bc56ac0864`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/bc56ac0864), and `replay:check` replayed 141 vector files with no difference. Not checked: a platform object in an app on a device.

## Known gaps

The package can't print, and has no unsaved-changes flag, no flattened copy, no form or selection layers over a page added while the reader is open, and no editor view for free text.

Applying a redaction doesn't make the file safe to share by itself. An incremental save, the default, keeps the original bytes, and a `.rewrite` can keep some content too. The redaction article says what to share instead. `markSelection()` and `createFromSelection` skip pages whose text isn't loaded ([#177](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/177)) and can return only some of what they made on a long document ([#182](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/182)): call `ensureLoaded` for each selected page first, then apply what `pending()` returns. `markMatches` can mark too little when another search starts before it returns.

Calling `save` inside `runDocumentVerb(_:operation:)` never returns ([#218](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/218)). `save` runs the document's save actions itself, so nothing needs that.

The zoom tool (`ToolID.zoom`, `tool:zoom` and the `Z` key) does nothing until you add a handler, and `StageReaderView` can pass a quick tap to the engine twice while a tool other than the default is active. The articles on viewing pages and on panels and toolbars say how to work with both.

The known limits article lists more. Otherwise as in 0.0.0-swift.22.
