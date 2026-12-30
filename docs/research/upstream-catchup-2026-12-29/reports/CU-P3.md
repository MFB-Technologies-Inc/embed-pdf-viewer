# CU-P3: who asked for what a form's scripts do

Every fill, reset and cursor move of the form plugin now carries its cause, a `StartedBy`, as upstream does. A message,
a print, a submit or a page that its scripts ask for counts for that cause.

The task owned 36 red cases and `reset-recalculates`. `form-asks` (32), `form-actions` (13), `form-fill` (31) and
`form-scripting` (46) replay in full, and so do the other form files. `CU-P3-D1` to `CU-P3-D3` in `decisions-kernel.md`
say where Rust differs.

## Where it is

`the_user()` in `crates/plugins/form/src/services/scripting.rs` is the one place that names the user. A value, a reset
the app asks for, a click, Tab and the arrow keys pass it. A script's writes come in through
`commit_script_form_effects` and a ResetForm action through `reset_form_action`; both require the origin, so a caller
can't forget it. The calculations that run again after the engine refused a value pass `lifecycle` with
`view: stays`: the user's message and submit came with the value.

A control says that it took or lost the cursor, never why. `crates/plugins/form/src/services/cursor.rs` remembers what
put the cursor in a box, or hid the box it was in, until the focus or blur arrives. Those events then run their scripts
for that cause, through `dispatch_with`.

`focus_for_script` keeps the cursor where it is when the script may not move it, and asks the `goto` rule only for a
box that isn't in view. A box asked for that comes in late takes the cursor only while the view is still on its page.
That last rule holds for the user and the app too.

## Upstream tests outside the vectors

`crates/plugins/form/tests/script_origin.rs` ports all of `script-origin.integration.test.ts`, and
`validate-values.integration.test.ts:648`. Its scripts are words a small stand-in runs, since no crate has a JavaScript
engine: what the prelude does with real JavaScript stays with CU-H, as CU-P2 left it. `focus.test.ts` changed only its
stand-in for the Stage. The four new cases of `submit-form.integration.test.ts` are in `form-asks`, and
`packages/plugin/actions/test/detached-realm.test.ts:71` is covered by the actions vectors and
`crates/plugins/actions/tests/behavior.rs:547`.

The same file holds what no vector looks at: undo and redo of a script's write, a script's write the engine refuses,
a calculation that writes its own source, a form that changed while the scripts started, a value typed while a script's
write waits, a fill whose second half is refused, a document closed while its script engine loads, and a document nobody
may fill in.

## What a native app sees change

- `alert` and `print` get the origin that caused a calculation, a format script or a focus script. It was always
  `User`. A document that opens, a page that shows or a pointer that passes no longer prints or submits through a
  calculation under the default policy, and an opening document shows no message that way either.
- When the engine refuses a value after its scripts ran, the calculations run again, and what they ask for
  then counts for `Lifecycle`. Under the default policy the viewer shows no second message and doesn't print or submit
  again. An app's own `ActionUiHandler` is still asked for the message, the print or the page, with `Lifecycle` as the
  origin. For a value that was sent before its scripts ran, they can still ask twice.
- `FormHandle.subscribe_submits` is new. While someone listens, a submit counts as taken: a submit with no handler
  ends `executed`, where it was `blocked` with `no-submit-sink`.
- A script's `setFocus()` follows the `goto` rule and may be refused, with a `ui-effect-suppressed` diagnostic. Under
  `block` or `report` it only reaches a box that is in view.
- A box asked for that isn't drawn yet loses its claim on the cursor when the view goes to another page, also when the
  app called `focus`. It used to keep it for two seconds.

## Open

The wrappers for Swift, Kotlin and C# get `subscribe_submits` in CU-H, which also checks that they tell a blur
before the next focus (`CU-P3-D3`). The bindings need generating again.

A calculation that prints makes one value two steps of the history when the host has a printer. The print sends what
the form still holds before the calculated values join it. Upstream sends it at the same point, so we keep it.
