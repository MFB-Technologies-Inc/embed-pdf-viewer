# Kernel track decisions, upstream catch-up 2026-12-29

One entry per decision, in job order. The jobs' reports are under `reports/`.

### CU-K1-D1: closing a document no longer cancels its download

`download_file` in `crates/epdf-kernel/src/kernel.rs` used to reject a running download as soon as its
document closed, an addition of ours. Upstream cancels it only on the caller's signal, and
`a-late-download-leaves-the-next-one-unsaved` in `kernel/reopen.json.zst` records that: the bytes arrive
after the close, and the document that has the id by then stays unsaved. We took upstream's behaviour.
The cost: a caller who closes a document and wants to stop its download has to abort the signal.

### CU-K1-D2: `on_id_changed` has a type, the other lifecycle events are still JSON

`Documents::on_id_changed()` gives an `EventHookSource<DocumentIdChanged>`, so its native event needs no
parsing. The cost is one event that looks different from its neighbours in `LifecycleEvents`.

### CU-K1-D3: a retry's test stands in for a grant's

`reopen-closing-id.test.ts:331` and `:344` open a grant, which the Rust kernel doesn't have. The first is
ported with the retry of a failed document, which answers through the same `opened_result`. The second,
about the passphrase request a grant shows, has no Rust side and no test. The cost: whoever ports grants
has to port that test with them.

### CU-K1-D4: a finished close always forgets its sync connection

`Connecting::closed` in `crates/epdf-viewer-host/src/sync_connector.rs` kept the entry when another
document had the id, taking it for the newer one's. Now the id can be taken while the old close runs, and
the newer document connects only after it, so the entry is always the old one's. The native API lets
nobody choose a document's id, so today only the unit test reaches this.

### CU-K2-D1: what's shared is the `Rc` that `capability_any` gives

Upstream gives the same view of a document's scope while anyone holds it. In Rust that object is the
`Rc<dyn Any>` from `Kernel::capability_any` and its siblings. The typed lookups (`Kernel::capability`, `ctx.get`)
return a clone of the value inside and drop the `Rc`, so the next lookup builds the view again. Both views we
have, `Documents` and `CommandsCapability`, are handles with no state of their own, so nothing tells the two
apart. The cost: three small allocations per typed lookup, and a plugin's `in_scope` view can't keep state.
Both are noted in the code.

### CU-K2-D2: a freed key goes when the next object is made

`shared-by-key.ts` drops a key with a `FinalizationRegistry`. An `Rc` tells nobody when it goes, so `SharedByKey`
in `crates/epdf-kernel/src/shared_by_key.rs` removes the freed keys each time it makes an object. The cost: up
to one round of dead keys stays until then, and making an object walks the map.
`shared-by-key.test.ts:27`, which refuses an object as a key, is a TypeScript type test and has no Rust side.

### CU-K2-D3: the commands plugin still keeps what it showed for a closed document (closed by CU-P4)

#1331 also makes the commands plugin let go of a closed document's results, and of a removed command. This task only
made an empty string an id there. The leak was real in Rust: the `contexts` cache in
`crates/plugins/commands/src/controller.rs` kept the capabilities a command found, so a closed document's plugins
stayed in memory until somebody asked about that id again. CU-P4 fixed it and ported the three tests
(`crates/plugins/commands/tests/closed_document.rs`). `CU-P4-D1` says how it differs from upstream.

### CU-K3-D1: a host's `open_uri` and `alert` answer `Option<Unwaited>`

The brief's signatures return a plain `bool`. Upstream reports `openUri failed` or `alert failed`, with the
cause, when the host's own function fails, now or later (`callAndReport` in `packages/core/main/src/platform.ts`).
A `bool` has no room for that. So `None` says that this host opens no address or shows no message, and `Some`
holds what an app's function gives too: done, an error, or a promise whose rejection the kernel reports.
`PlatformCapability::open_uri` answers `false` for `None`, so a caller can say that nothing opened. The costs: a
host that is done at once writes `Some(Ok(None))`, and `open_uri` answers `true` before a slow host knows whether
it worked, as upstream does.

### CU-K3-D2: a host's `save_file` gives the function that saves

`documents.save()` refuses `unsupported` before anything runs when nobody saves files, and looks the saver up
again once the file is made. With `save_file(file, cx) -> Option<Promise<()>>`, the kernel would know that nobody
saves only after making the file. So `HostPlatform::save_file(&self)` returns `Option<SaveFile>`, the same type
an app gives. CU-K4 gets it from `PlatformCapability::saver`. The cost: a host clones what the closure needs.
`pick_file` makes nothing first and keeps the brief's shape.

### CU-K3-D3: the app's functions are typed, and the settings hold a handle

The viewer's settings are one JSON value in Rust, and a function isn't JSON. `AppFunctions` goes in through
`KernelOptions::app_functions`, `Kernel::set_app_functions` or, for one,
`Kernel::set_app_function`.
The settings then hold `{"$appFunction": n}`, as they hold a sync connection. `get_settings()` has the six
keys, null unless given, and `Kernel::app_functions` reads them back typed. The same `Rc` gives the same
handle, so giving it again changes nothing. The cost: a host that prints its settings prints a handle, and a
handle written by hand that names no function counts as none.

`Kernel::app_function_setting` gives the handle itself, and stays public for a change that sets functions and
other settings in one write, as a JavaScript `updateSettings` can. The conformance harness needs that now
(`settings_change` in `crates/plugin-conformance/src/platform.rs`) and the browser bridge will. The cost: a
handle that isn't in the very next write is let go, and the setting that names it later counts as none.

### CU-K3-D4: the app's printer is part of this task

The CU-V list put `print.test.ts:401` to `:463` with CU-K4. Those tests need only the `printer` setting and the
follower, both made here, and a `printer` setting that does nothing would be a trap. They are ported, along with
the changed `nobody prints` message. `print.test.ts:383`, a closed print dialog, stays with CU-K4.

### CU-K3-D5: a file's bytes stay as the kernel holds them

`PlatformFile::bytes` is the kernel's JSON value: inline bytes, or a host's own value (`{"$host": n}`), so a
large file isn't copied on its way out. Whoever takes the file hands a host's value back with
`release_host`. The cost: a saver has to handle both forms, and one that forgets keeps the bytes in the host's table.

### CU-K3-D6: a saver or picker that throws at once is a rejected promise

`SaveFile` and `PickFile` return a `Promise`, as `HostFetch` does. In TypeScript one that throws before it returns
a promise is caught without a microtask turn; here it takes one. No vector sees the difference. The cost is that
one turn, for a function that throws synchronously.

### CU-K4-D1: a wrap gets `saving` as a plain `bool`

Upstream calls an `aroundDownload` wrap with `(read, { saving })`. Here it is
`Fn(DownloadRead, bool)`, since the options hold one member. The cost: a second member changes the type of every
wrap. Only the actions plugin and the tests register one today.

### CU-K4-D2: the kernel gives back a file that nobody took

JavaScript forgets a file whose save was stopped. A host here holds its bytes until `release_host`. So the kernel
remembers the files the engine makes for one download or save (`MadeFiles` in `crates/epdf-kernel/src/save.rs`),
and gives them back when the read is cancelled, the document closes, a wrap fails, or the app's saver went away
meanwhile. That covers a file that arrives late, too. From the hand-over on the bytes belong to who saves them, as
`CU-K3-D5` says, and that holds when the save fails or the user cancels. The costs: a saver that fails and forgets
its file keeps the bytes in the host's table, and so does a wrap that reads twice and returns one of the two.

On a native host the file is `{"$hostBytes": n}`, which `release_host` ignored until now. It frees that entry as
it frees a picture's (`crates/epdf-viewer-host/src/host_table.rs`).

### CU-K4-D3: a native host's platform saves files and nothing else, until CU-H

`document:download` saves through the kernel now, so a native viewer needs a `HostPlatform`. `NativePlatform` in
`crates/epdf-viewer-host/src/commands.rs` is one: its `save_file` calls the app's
`StandardCommandsPlatform.save_file`, and its other four methods answer `None`, which is what the kernel did
without a platform.

With no commands platform set, `save_file` answers `None` too. The kernel then refuses the save as `unsupported`
before it makes the file, and the unsaved mark stays, as upstream. Until now `document:download` reported
`executed` there, saved nothing and cleared the mark. The command still shows as enabled, because upstream's
`enabled` asks only `canDownload()`. A file whose bytes the host no longer holds fails with `operation-failed`.

The costs: an app that runs the command without a platform now gets an error, and the three wrappers' docs say
so. The app's `save_file` returns nothing, so a file it got counts as saved even when the app failed to store it.
That is CU-H's to change. Since CU-P4 `snapshot:save` goes the same way, and is refused as `unsupported` too.

### CU-K4-D4: `run_document_verb` still hangs around a save

Issue #218 is a different door. A download or a save inside `run_document_verb(Save, ..)` waits for the queue
that its own caller holds. A temporary test ran both after this task, and neither had settled when the runtime ran out of work.
Upstream does the same, so nothing changed there. What this task does settle is the reverse:
`a_download_inside_save_file_returns` reads the document inside the app's save function, with the actions plugin
installed. The cost: an app has to know the difference until #218 is fixed.

### CU-P1-D1: `PlatformCapability::alert` answers whether the host shows one

Upstream's returns nothing, and a message nobody shows is lost. A native host has no way to show one until the app
gives it a function, so there `alert` answers `false` and the actions plugin reports `no-adapter`. A kernel
without any host answers `true` and stays quiet, as `surface-refusals` records. The cost: two hosts that both show
nothing differ, and only a comment in `crates/epdf-kernel/src/platform.rs` says why.

### CU-P1-D2: an address nobody can open is `no-executor`, not `blocked`

Upstream takes a `false` from `platform.openUri` as a refused address, since every host of its opens the rest. A
native host may open none. When `address_of` does give an address, `ActionUi::open_uri` answers `Nobody`, and the
node says `no-executor` as it did before. The cost is a second `address_of` call for an address that didn't open.

### CU-P1-D3: a native host says which addresses may open, now

`NativePlatform::address_of` answered `None` (`CU-K4-D3`). The adapter gets only addresses that pass it now, so
every link would have been refused for an app with only an `ActionUiHandler`. It calls `sanitize_external_uri` with the
default schemes, which was CU-H's to do. The cost: CU-H finds a part of its work done.
`an_app_with_only_the_ui_handler_opens_websites` in `crates/epdf-viewer-host/tests/viewer_host.rs` failed without it.

### CU-P1-D4: `StartedBy` has its `view`, and the form's commit sink gets it, before CU-P2 and CU-P3

The navigator, the cursor and the hide action pass `StartedBy` on, and several of this task's cases record it. A type
without `view` would have changed under its callers one task later. The form plugin ignores the new arguments for
now. The cost: until CU-P2 only a start-up script's requests carry a `view`.

### CU-P1-D5: a stored policy without an `alert` row still reads

An app may keep the policy it read as JSON. `alert` therefore has a serde default, the default row, where the
other rows are required. The cost: a policy that forgot the row by mistake isn't refused.

### CU-P1-D6: `sanitize_external_uri` checks a web address by hand

Upstream lets `new URL` refuse what doesn't parse. We have no URL parser in `Cargo.lock`, so an `http` or `https`
address needs a host and a port that can be one, and that is all. The cost: a malformed IPv4 address or an invalid
IDNA label reaches the app, where upstream refuses it. Its scheme is still an allowed one.

### CU-P2-D1: a sibling plugin says what caused a trigger through `dispatch_with`

Upstream widens `dispatch`'s options for sibling plugins only. Rust has one capability for both, and `dispatch` takes
an `Option<AbortSignal>`. A second method, `dispatch_with(trigger, DispatchOptions)`, leaves every caller of `dispatch`
as it is. The cost: a plugin that forgets it compiles, and a trigger its script caused counts as the user's.

### CU-P2-D2: an app's own executor doesn't learn `view`

`ActionExecutor` in Rust gets a `HostActionContext`, whose `view` says what the action may do with the view. The
foreign `ActionExecutor` in `crates/plugins/actions/src/ffi/ports.rs` still gets the public `ActionContext`, which is
what upstream's public type promises. The cost: an app that replaces the Stage's `goto` in Swift, Kotlin or C# has
only `origin` to go by, and must keep an opening document from moving a reader itself.

### CU-P2-D3: the realm's rules sit on the transaction

Upstream wraps `boot` and `run` in new closures. `ScriptTransaction` in Rust is a type, so it has two hooks,
`with_world` and `with_boot_output`, and `ScriptRealmPort` puts them on every transaction it starts. A caller of the
port can't pass them by. The cost: `epdf-acrojs` has two public methods that only the actions plugin uses.
They hold the plugin weakly, so a realm that outlives its document gets no shown page, and its start-up scripts have
no effects.

### CU-P2-D4: an app that goes to a page inside the document's own navigation chose nothing

The Stage marks a navigation as the document's while it runs. An app that answers `on_page_changed` at once with
`go_to_page` is inside it, so its page doesn't count as chosen and a later start-up script may still move the view.

In scrolling flow its page doesn't stick either. `go_to_target` (`crates/plugins/stage/src/navigation/arrive.rs:73`),
and `reveal_at` (`crates/plugins/stage/src/navigation/reveal.rs:71`), which a document's destination goes through,
set the cursor first, which runs the listener, and then write the camera for their own target. The app's `go_to_page`
runs in between, so the cursor keeps the app's page while the camera lands on the document's: `get_current_page` and
the screen can disagree until the next scroll. Upstream marks the navigation the same way and its `goToTarget` has the
same order, so we keep both.

The cost: a Rust app that embeds the plugins directly has to go to its page a turn later. Swift, Kotlin and C# apps
aren't affected. Their calls are posted to the kernel thread, so a `go_to_page` from a listener runs after the
document's navigation is over, and counts as chosen.

### CU-P3-D1: native apps get submits from a subscription of their own

Upstream's `onSubmitted` is one of the form's events. `FormHandle::subscribe` listens to all of its events at once, and
the announcer reports a submit as taken when anyone listens. A `Submitted` case in `FormEvent` would therefore turn
every app that listens to values into one that takes submits, and `no-submit-sink` would never be reported again. So
`FormHandle::subscribe_submits` is separate. The cost: a second listener type to implement, and an app that looks for
submits among the form's events doesn't find them there.

### CU-P3-D2: `on_submitted` fires when the values are in

The plan says it fires once the submission worked. Upstream announces it as soon as the values are resolved, before the
app's submit handler or the document's home gets them, and we do the same. The cost: a listener hears about a submit
that the handler then fails.

### CU-P3-D3: the cursor's cause follows what the controls say, in the order they say it

The cursor service remembers who put the cursor in a box until the control's focus arrives, as upstream does. A native
control that answers `true` from `focus` and never sends its focus event leaves that cause behind, and the next blur of
another box then counts for it. After a script asked, that makes a user's blur the script's: it can lose a message or a
submit. An app avoids it by answering `false` when nothing took
the cursor.

The order counts too. A focus clears the remembered cause, so the blur of the box the cursor left must be told before
the focus of the next one. A blur told after it counts as the user's, also when a script moved the cursor. Browsers keep
that order and upstream relies on it; native controls need not. We keep upstream's rule and state the order in the
comment on `FormHandle::notify_widget_event`. The cost: each native wrapper has to put the two in order itself, and
nothing in Rust notices when one doesn't. CU-H checks the wrappers.

### CU-P4-D1: the commands plugin forgets a document when it closes

Upstream holds what a command showed in `WeakRef`s and a `WeakMap`, and the garbage collector does the rest. Rust has
no collector, so somebody must hold a result between two reads or each read makes a new object. The plugin holds the
results for the open documents and for the active one, and only weakly for any other id. When a document closes or its
id changes, it drops them. The cost: a listener on the kernel's close event that upstream doesn't need, and a second
place that must know when a document goes. The definitions of a settings change that removed them go at the next read.

### CU-P4-D2: a picked file's bytes are copied at the click's end, and the host's go back

A picked file can hold its bytes as a value of the host's (`{"$host": n}`), and `PlatformFile` says that whoever takes
it hands them back. The annotation plugin reads them when it places the file, then hands them back. It also does so
when nobody places the file: the tool or the document is gone, or the bytes can't be read. The history keeps the write,
and an undo and a redo need the bytes later, so holding on to the host's value would have meant following every history
entry. The cost: one copy of the file in the kernel's memory, and in the browser one across the wasm border. Bytes that
the host announces but no longer holds are an error in the log, and place nothing.

### CU-P4-D3: a native host without a file dialog lets the click through

Upstream always asks: in a browser the viewer has a file dialog, and a kernel without a platform refuses, which is
logged. A native host with no picker used to decline the click, and its three guides say that the tap does nothing.
`PlatformCapability::ask_for_file` answers `None` when the host asks for no file, and the click then goes to what is
under it. `pick_file` still refuses, as upstream's does, and so does a kernel without a host. The cost: one more method
on the capability, which only this plugin uses.

### CU-P4-D4: `set_file_picker(None)` takes the picker away

In TypeScript `setFilePickerProvider(null)` now turns the tools off, and the function it returned removes a provider.
The native `set_file_picker` returns no such function, and its guides promise that `nil` or `null` removes the picker.
So it does that, through `clear_file_picker_provider`. Once CU-H gives native apps a `pick_file`, removing a document's
picker brings the app's back. The cost: a native app can't turn the two tools off this way. It can leave them out of its
tools.

### CU-P4-D5: a list's own `save_file` is a function it may not have

Upstream made `saveFile` optional on the platform object of the standard commands. A Rust trait has no optional
methods, so `RenderCommandsPlatform::save_file` returns the function, or `None`, which is the default. `None` saves
through the viewer. The cost: a Rust host that wrote the old method gets a compile error and has to return a closure.
