# Browser bridge decisions, upstream catch-up 2026-12-29

One entry per decision. The task's report is `reports/CU-W.md`.

### CU-W-D1: an app function crosses as a pin, and an object as one pin

`packages/core-wasm/src/app-functions.ts` gives each JavaScript function one pin for as long as a setting holds it, so
giving the same function again is no change, as upstream. A platform or a printer is one pin, called with the member's
name. Functions are called without a `this`, a host's members with the host. The value read back from `getSettings()`
is the app's own function. The cost: the Rust table (`JsFunctions` in `crates/epdf-web/src/platform.rs`) has to be
pruned after every settings write, and waits for the outermost one when a function replaces itself in its own call.

### CU-W-D2: a file JavaScript asked for never leaves JavaScript

A pick from the platform capability answers the very `File` the host gave. A pick for a Rust plugin is read first and
crosses as `$host` with `$hostBytes`. Whoever takes the file hands it back, and one that nobody takes is released. The
cost: a pick for a plugin reads the whole file before the plugin can refuse it.

### CU-W-D3: a printed page's picture is the printer's from `stage()` on

The kernel hands back the pictures no printer got (`UnstagedSheets` in `crates/epdf-kernel/src/kernel.rs`), also one
that arrives when the print is already over. The bridge releases the others once it has read each into a `Blob` of its
own, before it calls the printer. The cost: while it reads, every page's picture is in memory twice.

### CU-W-D4: these differences in errors stay

A host whose `addressOf` throws is reported to the console, and the address doesn't open; upstream lets the error
through. An error an app function throws reaches the kernel as a copy, so a later `cause` is equal to the app's error
and not the same object. The reason of an app's `abort()` reaches its printer as a copy too: name, message and members
are the app's, but `signal.reason === mine` is false, and an error of a class of the app's own is a plain `Error`. All of
it comes from the Rust signatures, which have no place for a foreign object.

### CU-W-D5: an installed UI adapter is read at each call

Upstream looks an adapter's members up when it needs them, and frameworks change them after installing.
`ActionsCapability::follow_ui_adapter` takes a function that reads the adapter. `set_ui_adapter` still takes a fixed one,
which is what the native hosts use. The cost is a second way to install.

### CU-W-D6: `actions.dispatch` has one row in the signal inventory

`ActionsHostCapability` declares `dispatch` again with more options, and one function serves both declarations. So
`packages/core-wasm/test/aborted-signal.test.ts` counts a member once per plugin. `documents.save`, `preparePrint` and
`print` have rows now, and no member of `documents` is skipped. The cost: an overload that behaved differently under an
aborted signal wouldn't be noticed.

### CU-W-D7: a typed mark's font is registered by the bridge

The Rust stamp plugin has no `fonts` setting, so saving a typed signature failed in the Rust viewer:
`fontFamily 'allura' is not a standard font, one of the engine's fonts or one of the document's`. Upstream's stamp
source didn't change in this catch-up, so the gap is older. `packages/core-wasm/src/stamp-fonts.ts` registers the font
before the `createAsset` call crosses. The cost: only the fonts given to `stampPlugin` count. `updateSettings({ fonts })`
has no effect, `getSettings()` doesn't list them, and native apps still have no such setting. The setting belongs in
`crates/plugins/stamp`, together with an engine member that registers a font.

### CU-W-D8: the bundle is checked with upstream's own CSP test

`test:csp` in `packages/rust-viewer-bundle` puts the bundle where the viewer's build goes and runs
`packages/viewer/main/test/strict-csp.test.ts` unchanged. A copy of the test would drift. The cost: it refuses to run
while `packages/viewer/main/dist` exists, and it isn't part of CI.

### CU-W-D9: a custom printer doesn't hear an abort that comes after `preparePrint()` resolved

The bridge forwards an app's signal while the call runs, and takes its listener off when the call settles
(`Wire.invoke` in `packages/core-wasm/src/proxy.ts`). Upstream gives the printer the signal itself, so there it can still abort
between `preparePrint(id, { signal })` and `print()`. Keeping the listener would hold the signal for as long as the app
holds the prepared print. The cost: an app that wants to cancel late has to call the prepared print's `destroy()`, or
give `print()` a signal.

### CU-W-D10: a kernel freed while a print is staged again rejects that print

A prepared print is staged again when its document changed since. If the app frees the kernel during that, the Rust
bridge rejects `print()`, and upstream resolves it. Nothing was printed, so we kept the rejection. The cost: an app that
tears its viewer down in the middle of a print has a rejection to catch.
