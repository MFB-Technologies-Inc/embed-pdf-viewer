# .NET decisions, upstream catch-up 2026-12-29

One entry per decision of CU-NET, the .NET wrapper. The report is `reports/CU-NET.md`.

### CU-NET-D1: an event nobody mapped is logged and dropped

`Ffi.ToPublic(DocumentEvent)` still throws for a case it doesn't know, so that `EnumMirrorTests` finds a missing one.
`PdfViewer.DocumentListener` and the plugins' `EventRelay` catch that on the kernel's callback, log a warning and go on
with the next event. The cost: an app on an older package misses the event, and only its log says so.

### CU-NET-D2: a platform is one marker interface and four parts

`SetPlatform` takes an `IViewerPlatform`, and the adapter asks with `is` which of `IViewerUriOpener`, `IViewerFileSaver`,
`IViewerFilePicker` and `IViewerAlertPresenter` the object has. An app can't claim a part that it didn't write, and no reflection
is needed, so NativeAOT stays supported. An object with none of the four throws `ArgumentException`: it would do nothing,
without an error. The save and the pick return a `Task`, so an app never holds Rust's completion.

### CU-NET-D3: the user's cancel of a save is returned, and everything thrown fails it

`SaveFileAsync` returns `Task<SaveOutcome>`. An `OperationCanceledException` looks the same whether the user cancelled or a
time limit of the app's ran out, so an exception can't mean a cancel without hiding a failed upload. Rust reads the code
`operation-cancelled` as a cancel, the engine's `Aborted` too, and the name `AbortError` under a code it doesn't
know. The adapter therefore passes on only the kernel's other eight codes, from a `PdfException` that has one. Everything else gets the
code `operation-failed` and keeps the message. A value that is no `SaveOutcome` fails the save too. The cost: an app that
throws for a cancelled dialog shows its user an error until it returns `Cancelled`.

A pick keeps its rule: `null` and `OperationCanceledException` both mean that the user picked nothing, except `HttpClient`'s
timeout, which fails the pick. `IStandardCommandsPlatform.SaveFile` returns nothing, so it can't report a cancel.

### CU-NET-D4: the wrapper logs what an opener or an alerter throws

`crates/epdf-kernel/src/platform.rs` reports only "openUri failed" or "alert failed". `ObserveReportedErrors` therefore
loses the app's own message, and `PdfViewerOptions.Logger` gets the exception.

### CU-NET-D5: claims are an `init` property, not an overload

`SignatureSignInput.Claims` and `SignatureFinishOptions.Claims` hold them. An overload of `SignAsync` with a claims
parameter makes `SignAsync(input, signer, default)`, which compiles today, ambiguous. `SetSigner(signer, claims)` is an
overload, since `SetSigner` has no optional parameter. Claims without a signer are refused.

### CU-NET-D6: half a surrogate pair is refused in C#

The marshaller writes U+FFFD in its place, so Rust would sign a text the app never gave. `SignatureClaimedAttribute`
throws `invalid-input` for its text and its identifier before anything crosses.

### CU-NET-D7: `SetCommandsPlatform` has an overload with `savesFiles`

`IStandardCommandsPlatform.SaveFile` has no default body, so every app that wants the clipboard also takes the saves and
would keep them from its `IViewerFileSaver`. With `savesFiles: false` they go to the platform. The one-parameter call
behaves as before.

### CU-NET-D8: a control starts its blur before the next focus, and doesn't wait in between

A text box can't wait for the blur's call, because its toolkit raises the next box's focus event right after. Calls started
from one thread reach the kernel in order, which is enough, and Rust's comment on `notify_widget_event` says so now: the blur's
script sees the written value and has the right origin. `ABlurToldBeforeTheNextFocusCountsForWhatMovedTheCursor` in
`ScriptOriginTests.cs` holds it, with the other order as its opposite.

### CU-NET-D9: the app's logger is guarded once, where the viewer takes it

`GuardedLogger` wraps `PdfViewerOptions.Logger` in the constructor of `PdfViewer`, before any adapter gets it. A logger that
threw on the kernel's thread ended the viewer, and one that threw as a save failed left the save without an answer.

### CU-NET-D10: disposal doesn't wait for a save that the app has

`DisposeCore` gives calls 5 seconds to end before it shuts the engine down. A save whose file the app is storing can't end
in that time while a dialog is open, so `CallsInFlight` leaves it out. The shutdown then ends it with `instance-closed`, as it
did after the 5 seconds. Other calls keep their time.
