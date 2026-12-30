# Native surface decisions, upstream catch-up 2026-12-29

One entry per decision of CU-H, the uniffi surface. The report is `reports/CU-H.md`.

### CU-H-D1: every member of `ViewerPlatform` can throw, `support()` too

A foreign method that returns no `Result` panics in Rust when the app throws, and a panic in a job ends the
kernel's thread. So all five members return `Result<_, HostError>`. `ViewerHost::set_platform` reads `support()`
once, on the caller's thread, and returns a `Result`: when `support()` throws, the caller gets the error and the
old platform stays. The cost: an app that implements another member later has to set its platform again.

### CU-H-D2: the platform is the app's functions, not the host's way

`Link` and `Outline` ask `is_replaced(OpenUri)`, which is true only for an app function. A platform that lived in
the kernel's `HostPlatform` alone would never get a plain link. `crates/epdf-viewer-host/src/platform.rs` therefore
turns it into `AppFunctions`. The kernel keeps those among the settings, so `Session::reset_settings` puts them
back after a reset. `HostPlatform` still says which addresses may open.

Each function holds the platform it was made for. An app that replaces or removes its platform during a call ends
that call with the platform that began it, and the answer counts.

### CU-H-D3: the app is never called on the kernel's thread

`open_uri` and `alert` each have one thread, so their calls keep their order. `save_file` and `pick_file` get a
thread per call, because either may wait for the user. A member may block on a viewer call. One wait can't end:
`save_file` waiting for another save of the same document, because saves of one document take turns. The trait's
doc comment says so. A call of `open_uri` or `alert` that still waits its turn when the platform or the viewer goes
away is dropped, and the viewer reports it while it lives. The cost: an app that swaps platforms while a message
shows loses the ones behind it. Another cost is up to two
threads that live as long as the platform, and one more per open dialog.

### CU-H-D4: only `saved()` counts as saved

| The app | `save_document` | The document |
|---|---|---|
| `saved()` | `Saved` | saved, except for changes made since |
| `cancelled()`, or `fail_with` the code `operation-cancelled` | `Cancelled` | unsaved |
| `fail_with`, or throws | the app's error | unsaved |
| drops the completion | `operation-failed` | unsaved |
| answers twice | the first answer | as the first answer says |

The bytes leave the `HostTable` before the app is called, so none of these can leave them there. A completion that
is kept and never answered holds up the next save of that document, `document:download` too, as upstream. There is no
timeout, because a dialog may stay open for an hour. Cancelling that save, closing the document and setting another
platform don't end it. A save that waits can be cancelled itself, and closing the document cancels it. Answering, dropping the completion and shutting the viewer down do. A document opened
again has a new id here, so it doesn't wait. `ViewerHost::save` gives the bytes all the while, and leaves the document
unsaved. `only_an_answer_lets_the_next_save_of_a_document_run` in `crates/epdf-viewer-host/tests/platform.rs` holds all
of this.

### CU-H-D5: a picked file is in the `HostTable` under both names

`{"$host": n, "$hostBytes": n}`: whoever reads the file takes it by the second, and whoever drops it unread
releases it by the first. A file that comes after the user left the tool, closed the document or answered already
is released.

### CU-H-D6: the old handlers go first, and one flag lets go of saving

`StandardCommandsPlatform.save_file` gets the files of `document:download` and `snapshot:save` also when there is a
`ViewerPlatform`. But that trait also carries the clipboard, and an app that wants only that would swallow every
download. `set_commands_platform(platform, saves_files)` has the flag for it, `true` by default.
`save_document` is new, so nobody relies on it: it asks the `ViewerPlatform` first, and the old handler without
one. What the old handler returns from counts as saved.

When the old handler goes away while a download's file is being made, the `ViewerPlatform` gets the file.

### CU-H-D7: "nobody saves files" names what a native app can do

The kernel's text tells a developer to pass `createKernel({ platform })`. `HostPlatform::nobody_does` lets a host
say it in its own words, and by default the text is the kernel's. Rust only.

### CU-H-D8: an address the viewer opened is `LinkActivation::OpenedUri`

Upstream returns the same `uri` status whether or not the app's `openUri` got the address. A native app that opens
every `Uri` it hears about would open it twice. `OpenedUri` is the last case of the native enum, and `Uri` means
what it meant: nobody opened it. "Opened" means handed over: a failure after that is reported, not returned. The
address is the text as the file writes it, and the platform gets the absolute one. The kernel's `LinkActivation::Uri` carries `opened`, which its JSON leaves out, so
the vectors are unchanged. Its field is `address`: a field named `uri` beside the case `Uri` doesn't compile in the
generated C# (`CS8866`). The cost: an exhaustive `switch` over the enum needs a new case.

### CU-H-D9: claims come from a second trait, beside the signer

`SignatureClaimsProvider` is optional and passed beside the `SignatureSigner`, so no existing signer has to change.
The name `SignatureSignerClaims` was taken by a record. `sign`, `finish` and `ViewerHost::set_signature_signer`
take it as their last argument, `None` by default. It is read once, on the kernel's thread, as the signing starts.
A provider that throws, or states what can't be written, ends the signing before the key is asked.

Claims without a signer in the same call fail with `invalid-input`. The other choice was to add them to the
viewer's signer, but then a call would put words in the mouth of a key it didn't name.

`prepare_signature` takes none: whoever builds the CMS states its claims there.

### CU-H-D10: a signing with no field takes `doc.sign`

With no `field` the engine makes one that shows nowhere. There is no field group to allow, so
`crates/plugins/signature/src/write/sign.rs` asks for `doc.sign` before the key or the engine is asked. The engine
refuses a `mark` on it. `SignaturePrepared` has gained `field`, the one that was made, so an app can name it before
it seals. `finish` with no field still means the first field left to sign.

### CU-H-D11: the commands platform can fail

`save_file`, `copy_text` and `copy_image` of `StandardCommandsPlatform` return `Result<(), HostError>`. Without one, a
Kotlin exception ended the kernel's thread, and .NET logged the exception and the save counted as stored. Now the command
fails with the app's error, and the document stays unsaved. `SaveSnapshot` in `crates/plugins/render/src/commands.rs`
returns a `Result` for the same reason, as what `saveFile` throws rejects `snapshot:save` upstream. The cost: code that
calls these members itself has to handle an error, and `HostError` can't say that the user cancelled.

### CU-H-D12: an action handler says whether it opens addresses

`ActionUiSupport` has `open_uri`, `true` by default and last in the record, so positional C# calls keep their meaning. A
handler that an app installs only to print would take every address of its document and keep it from the
`ViewerPlatform`. With `open_uri` false the address goes to the handler before it, and then to the platform.
