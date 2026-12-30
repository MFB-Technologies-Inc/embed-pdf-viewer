# Decisions of the Swift wrapper, upstream catch-up 2026-12-29

One entry per decision of CU-SW. The report is [`reports/CU-SW.md`](reports/CU-SW.md).

### CU-SW-D1: the platform is four protocols under one name

`ViewerPlatform` is an empty protocol, and `ViewerURIOpener`, `ViewerFileSaver`, `ViewerFilePicker` and
`ViewerAlertPresenter` refine it with one method each. An app conforms to the parts it does, and the wrapper works
`support()` out from that. One protocol with four optional members would not do: Swift can't tell at run time whether a type kept
the default implementation, so the app would have to list its own members a second time. The cost: a type that conforms to
`ViewerPlatform` alone compiles. `setPlatform(_:)` refuses it with `invalid-input` and keeps the platform before it.

### CU-SW-D2: the viewer keeps the platform, and the app breaks the cycle

An object that holds the viewer and is its platform keeps both alive until `setPlatform(nil)` or `destroy()`. The other handlers
of the package are held the same way. A weak reference would drop a platform nobody else keeps, and the saves would end in
`unsupported` without a word. So the cycle is documented on `ViewerPlatform`, and a test pins that a replaced platform and
a destroyed viewer let the object go.

### CU-SW-D3: `openURI` and `alert` hold their lane until the app's function returns

The Rust side gives each of the two a thread of its own, and calls one at a time. The adapter waits on that thread for the async function, so
two dialogs never overlap. The cost: an app function that never returns holds up every later address, or every later
message, of that viewer. A save and a pick don't wait like that.

### CU-SW-D4: new arguments come as overloads

`setCommandsPlatform(_:savesFiles:)`, `sign(_:with:claims:)`, `finish(_:with:claims:)` and `setSigner(_:claims:)` stand beside the
methods they extend, on `FormLayerModel` too. A default argument would have changed the names of the existing methods, and with
them method references and DocC links in apps. The new ones are `@_disfavoredOverload`, so that a reference without labels, such as
`let set = viewer.setSigner`, still means the old method. The attribute is underscored, so Swift doesn't promise to keep it,
and without it such a reference is ambiguous. The cost is also six more public methods. Two of the overloads take a signer that isn't optional: claims belong
to a key, and Rust refuses them without one.

### CU-SW-D5: half a surrogate pair is refused in Swift

A `String` bridged from an `NSString` can hold one. Its UTF-8, its UTF-16 and its scalars all show U+FFFD in that place, so
Rust can't see it, and it would sign another text than the one given. `text(_:oid:)` and `emailAddress(_:)` look at the
`NSString` when the text has a U+FFFD, and throw `invalid-input`, as upstream's `claimedText()` does. The first version read `utf16` and
the test caught it.

### CU-SW-D6: the submits are a stream that counts as taking them

`FormCapability.submissions` subscribes to `subscribe_submits`. Reading it makes a submit end `executed`, as upstream's `onSubmitted`
does, and an app that only watches gets no `no-submit-sink`. The doc comment and the guide say so.

### CU-SW-D7: the save tests read the did-save action

`ViewerHost::has_unsaved_changes` isn't exported, so Swift can't read the unsaved mark. The kernel runs a document's did-save action where
it takes the mark away, only once the file counts as saved. The Swift tests open a PDF with both save actions and read those events. The
cost: they show the mark at one remove. `crates/epdf-viewer-host/tests/platform.rs` reads it directly.

### CU-SW-D8: a cancelled save is an executed command

`document:download` ends `.executed` when the user cancels in the app's saver, as upstream's command does, and the document keeps its changes. Swift
passes that on. The guide sends an app that wants to tell the two apart to `saveDocument(_:mode:)`.

### CU-SW-D9: the cursor samples tell the blur first

`DrawATextField.swift` told each field's blur and focus in tasks of their own, with a write before the blur, so the next field's focus could
come first and the blur then counts as the user's. Its fields now share one object that tells the moves in order. The sample got 25 lines longer
for it. `AttachAFormControl.swift` takes both ends of a move in one call. The built-in `FormLayer` already did it right.

### CU-SW-D10: the saver returns the outcome

`saveFile(_:context:)` returns a `SaveOutcome`, as in the Kotlin and .NET packages. `.cancelled` is the user's cancel, and everything thrown fails the save. Rust takes
the code `operation-cancelled` for a cancel, the engine's `Aborted` too, and the name `AbortError` under a code it doesn't know. So the adapter passes
on only the kernel's other eight codes, from a `PDFError` that has one, and reports everything else as `operation-failed` with its message. Otherwise an app's own time limit would look like the user's choice, and nobody would hear that the save failed. The cost: a saver ends in
`return .saved`. `pickFile(_:)` still takes a `CancellationError` for no file.

### CU-SW-D11: the unsaved-changes sample saves again inside the saver

`TrackUnsavedChanges.swift` cleared its flag only for its own `save(_:to:)`. Its new `TrackedSaver` clears it for `saveDocument(_:mode:)` and
`document:download` too. It makes the bytes again instead of storing `file.bytes`: a change can land between the two, and the flag couldn't tell. The
cost is that the PDF is made twice.
