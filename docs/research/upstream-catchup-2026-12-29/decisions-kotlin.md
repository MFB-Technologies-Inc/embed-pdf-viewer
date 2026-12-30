# Kotlin wrapper decisions, upstream catch-up 2026-12-29

One entry per decision of CU-KT. The report is `reports/CU-KT.md`. Paths without a folder are in
`platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/`.

### CU-KT-D1: a platform is one or more of four interfaces

`ViewerPlatform` in `ViewerPlatform.kt` is sealed. An app implements `ViewerUriOpener`, `ViewerFileSaver`,
`ViewerFilePicker` or `ViewerAlertPresenter`, or several, and the wrapper works out `support` from that. An app that
says it saves files therefore has a `saveFile`. The cost: a class that implements a part only some of the time has to
be two classes, and one with an interface whose method does nothing counts as doing it.

### CU-KT-D2: the app's function returns the answer

`saveFile` returns a `SaveOutcome`, and `pickFile` a file or `null`. Both suspend, and the app never sees a completion. The adapter answers it on every path and closes
it with `use`, so an unanswered one doesn't wait for the garbage collector. The calls run in a scope that nothing
cancels: a file being written when the viewer closes is still written to its end. The cost: a `saveFile` that never
returns holds up every later save of that document, and the wrapper can't end it.

### CU-KT-D3: only a returned `CANCELLED` is the user's cancel of a save

Everything `saveFile` throws fails the save. Rust reads the code `operation-cancelled` as a cancel, the engine's `Aborted` too, and the
name `AbortError` under a code it doesn't know. So only the kernel's other eight codes cross, from a `PdfException` that has one. A
`CancellationException`, a `withTimeout` that ran out and any other code cross as `operation-failed` with their own message. Otherwise
a save whose scope ended would look like a choice, and the app would show no error. The cost: an app that already throws
for a cancel in its picker has to return one here. `pickFile` keeps the exception as a cancel, except for the timeout.

### CU-KT-D4: `openUri` and `alert` hold their thread until the app is done

The bindings give each of the two one thread and call one at a time. The adapter blocks it with `runBlocking`, and runs the app's
code on `Dispatchers.Default`. That keeps the order, and never nests a JNA callback in another. The cost is one blocked thread
while a message shows. An exception reaches `observeReportedErrors()` as `openUri failed` or `alert failed`, because
`Platform::failed` in `crates/epdf-kernel/src/platform.rs` keeps the app's text only as the cause, which doesn't
cross to Kotlin. The guide says so.

### CU-KT-D5: new arguments have defaults, not overloads

`sign`, `finish`, `setSigner` and `setCommandsPlatform` got one more argument each. Source that calls them compiles unchanged.
The cost: code compiled against the last release has to be compiled again when it calls `sign` or `finish`, whose JVM signatures changed. The generated
records and enums change in the same release, so keeping the old signatures would have saved nobody the rebuild.

Kotlin's defaults don't reach Java. `setSigner` and `setCommandsPlatform` are plain functions and have `@JvmOverloads`, so Java can
leave the new argument out. `sign` and `finish` suspend: Java has to pass a `Continuation` to call them at all, and an overload for that
would add to the API for a call the library doesn't support. The release notes list those two.

### CU-KT-D6: half a surrogate pair in a claim is `invalid-input`

The generated encoder throws a `CharacterCodingException` for it, which would arrive as `operation-failed`. `SignatureClaims.kt`
refuses it before the call, for the text and the identifier. A provider that throws a `PdfException` keeps its code.

### CU-KT-D7: a commands platform that throws keeps its message

The bindings pass on only a `HostException` whole. `setCommandsPlatform` wraps the app's object, so that any exception fails the
command with its own text and no longer ends the viewer.

### CU-KT-D8: the form hears of a blur before the next focus

Compose may report the next box's focus first. The form then ran the two boxes' actions in the wrong order. `FormLayerModel`
now commits and blurs the other box when a focus comes, and ignores the late blur. The test
`aRequestThatPublishesNothingLeavesTheCursorWhereItIs` described the old order, so it is now
`aLateBlurDoesNotUndoARequestForTheSameBox`. The cost: the model remembers which blurs are still to come.

### CU-KT-D9: a cancelled `prepareSignature` gives the signing up

`onDiscard` compares the id of the pending signing before it cancels, so it never ends one that somebody else prepared. One
window stays, as in `PdfViewer.open` with a URL: a cancel after the answer passed the check and before the caller resumed.

### CU-KT-D10: `setPlatform` after `close` does nothing

The other setters of the viewer do the same. An activity that takes its platform away as it goes needs no check of its own.

### CU-KT-D11: `ViewerFile(resolver, uri)` reads a picked document

It does for a `ViewerFilePicker` what `AnnotationPickedFile(resolver, uri)` does for the annotation tools, with the same size limit.
Swift has no such function, so `kotlin-api-coverage.json`, whose members are Swift's, doesn't list it.

### CU-KT-D12: text from an app is made well formed before it crosses

The generated encoder throws for half a surrogate pair. In an answer to the viewer that left the save unanswered, and every later save of
the document waited for it. `HostFailure(error)` and the text of every reported exception now carry U+FFFD instead, and so do a
picked file's name and type, from a `ViewerFilePicker` or an `AnnotationFilePicker`. An error whose `message` itself throws gets a fixed text. A claim
is different (CU-KT-D6): it is signed, so it is refused and not changed. A sync checkpoint is refused too, with
`storage-unavailable`, because a changed one would be wrong data.
