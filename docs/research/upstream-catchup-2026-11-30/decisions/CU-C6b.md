# CU-C6b decisions

Decisions made while porting the form and signature plugin layer of upstream #1166 to #1183 and
#1181's realm, on `research/catchup-2026-11-30-c6b` from `d2dc42009` with CU-C6a and CU-C5 merged.
None adds a Rust-only divergence.

## CU-C6b-D1. The day of signing reads the device's calendar, as TypeScript's absent `today` does

Decision: `HostClock` gains `today()` (`CalendarDay`), and `PluginClock::today()` asks it. The
default is `device_today()`: `localtime_r` on unix, `GetLocalTime` on Windows, and on wasm32 the
browser's `new Date()`, which `epdf-web` installs in `start_clock` (`set_device_today`). The
conformance `ScenarioClock` answers the day of its virtual clock in UTC, which is what the
generator's fake `Date` gives under `TZ=UTC`.
Reason: upstream `clock.ts` reads `host.today?.() ?? deviceToday()`, and `deviceToday()` is the
device's local date. Every Rust host can read the same, so the prefill writes the same day as the
TypeScript in every host, and there is nothing to ask the user.
Cost: `epdf-kernel` gains `libc` (unix) and `windows-sys` (Windows) dependencies; the Windows
path was not built here (no `win-x64` toolchain in the container). A host that wants another
calendar overrides `today()`; none does yet, and `core-wasm` passes no `today` from JavaScript.
Reverse: drop `today()` and pass the date in.

## CU-C6b-D2. The security service answers `fieldRights()` in the kernel contract

Decision: `DocumentSecurity::field_rights()` returns the TypeScript `FieldRights` as JSON, with a
default that is the no-scope answer (`doc.forms.fill`, `doc.sign`, no group to set). The
conformance fake answers `fieldRightsOf(rawScope, …)` like the TypeScript fake, the native host
its `SessionAuthority::field_rights()`, `epdf-web` the JavaScript service's own member, and the
guarded and counting wrappers delegate. The form plugin reads `setGroup.all` for an assignment to
anyone (`groups.ts`).
Reason: `canAssign({ kind: 'anyone' })` and `assertMayAssign` read
`ctx.doc.security.fieldRights().setGroup.all`; the Rust contract had no member for it.
Cost: one more member every security implementation answers; an implementation that keeps the
default refuses anyone.
Reverse: none needed.

## CU-C6b-D3. `validateValues` asks whether a scratch realm can be minted without minting one

Decision: `ActionsCapability::can_create_scratch_script_realm()` says whether the TypeScript
`createScratchScriptRealm` member would be present; the form plugin's checker decides by it and
mints the realm only when a field's rule runs (`services/scripting.rs` `in_own_realm`).
Reason: the TypeScript tests the member's presence first and calls it later, inside the check's
turn; minting in Rust is a call with effects (a sandbox build), so asking by minting would build
one realm too many.
Cost: one more host-lens member on the actions plugin.
Reverse: none needed.

## CU-C6b-D4. Generator cases for the new form and signature code

Decision: a new suite `src/suites/form-purposes.ts` (`plugins/form-purposes.json`, 16 cases)
drives the design assignment, `assign`, the create and update checks, purposes, placeholders and
the box dress, `prefill` with and without an identity, a date field's own check without
JavaScript, `validateValues` with and without a scratch realm, `setButtonImage`, the design tools
and the `tools` setting; `signature-plugin.ts` gains `an-armed-mark-goes-into-an-image-field`.
`crates/plugins/form/tests/conformance.rs` replays the new file.
Reason: no vector reached the new code (CU-C3's coverage gaps), and these cases are how the port
is held to the TypeScript: on their first replay 14 of the 16 passed, and the 2 that didn't found
the scenario clock's missing `today()`.
Cost: 17 cases more to regenerate; the date cases depend on the generator running with `TZ=UTC`,
as every vector run already does.
Reverse: drop the suite and the case.

## CU-C6b-D5. A widget's actions are read in annotation-core, and a submit-form write is kept as written

Decision: `readValueOf`'s `actions` case (`widgetActionsAfter`, `actionReadOf`) is in
`epdf-annotation-core` (`engine/text.rs`, called from `engine/resolve.rs`), where every
prediction of a widget row passes; the form plugin's `form_field_of_draft` and
`form_field_after` predict `takesImage` (`takesImageWriteOf`, `assertTakesImageDraft`,
`imageFieldWidgetActions`, `withTakesImage`) through it, and `updateWidget`, `deleteWidget`,
`addWidget` and the `forms.widgetUpdated` fold end in `withTakesImageRead`. The import-icon
matcher takes JavaScript's white space (CU-C5-D6), and a format's script tree reads in
`actionReadOf`'s member order.
Reason: CU-C5's follow-ups; `annotation-core` cannot depend on `epdf-engine`, which links PDFium.
Cost: `node_read_of` copies a `submit-form` write's members as given instead of normalising its
flags (`decodeSubmitFormFlags(encodeSubmitFormFlags(…))`). No plugin predicts a submit-form
widget action, and no vector holds one.
Reverse: transcribe the flag codec when a plugin writes one.

## CU-C6b-D6. The FFI keeps its released surface until CU-C8

Decision: `FormHandle::field_settings` leaves out the two controls the wrappers don't name yet
(`assignment`, `format`); the form FFI's `design_group` and `set_design_group` stay; the FFI test
fixtures gain each field's `assignment`, and the picture session a wildcard scope. The viewer-host
test that lent a widget under a drawing tool lends it under `form-edit`, since only the form's
design tools lend now (#1182).
Reason: `uniffi` enums and records are the Swift, Kotlin and .NET surface, which CU-C8 changes
with D-1; a new variant in this job would break those builds now.
Cost: until CU-C8 a native settings panel can't offer who fills a field in or its format.
Reverse: CU-C8 adds the controls.

## CU-C6b-D7. The evidence archives are re-pinned by the 2026-11-27 sequence, and the catch-up's new cases are recorded

Decision: `srcpins.py --write` (against `4fd07c5f4`), `owners.py --write` (range
`cda9e82a4..2011f746d`), the ten C-series captures, `restamp.mts` on `task-12b2b3-v` then
Prettier, `chainpins.py`, `repin-loop.sh` on the files whose digests moved, and `chainpins.py`
again. The cases this catch-up added (CU-C6a's and this job's, 33, none removed) are recorded in
`historical/catchup-2026-11-30/additions.json` by `scripts/cu-c6b/additions.mjs` and read through
`test/catchup-additions.ts` (`caughtUp20261130`). Six witnesses change: the C-series totals count
the re-captured new cases, `annotation-current-pure` leaves the new `set-ghost-in` out of its
historical migration, the actions rejection list names `scratch-script-realm`, and the form
session's state and `validate()` answer have upstream's members (`designAssignment`, `required`).
Reason: CU-C3-D5 left the re-pin here; every failure was a digest, a count of cases this catch-up
added, or a recorded shape upstream changed.
Cost: the archives move another step from the bytes they were cut from, and seven test files
change, where 27b changed none.
Reverse: revert the re-pin commit.

## CU-C6b-D8. The stamp plugin's `disarm` stays `()`

Decision: CU-C6a-D1 stands: the signature crate's armed mark calls the stamp plugin's `disarm`,
which drops the annotation disarm's error.
Reason: the switch back is to a tool `has_tool` just found; no case reaches the error.
Cost: as CU-C6a-D1.
Reverse: as CU-C6a-D1.

## CU-C6b-D9. Work left for CU-C8

Decision: the wrapper surface stays as it is: the FFI's `assignment` (D-1), the form handle's
`assign`, `can_assign`, `design_assignment`, `set_design_assignment`, `is_designing`,
`layer_mode`, `list_purposes`, `validate_values`, `prefill` and the plugin-level
`set_button_image`, the settings controls of D6, the new `FormSettings` members (`tintColor`,
`anyoneTintColor`, `placeholder`, `required`, `tools`), the widget item's new members (`yours`,
`assignment`, `purpose`, `format`, `placeholder`, `placeholderAlign`, `hint`, the `image`
control), `WidgetHit.imageBox`, and `epdf-ffi`'s `RecordAccent.setting` and page items'
`placeholder` and `outline` (CU-C6a-D6).
Reason: the brief keeps the wrappers for CU-C8.
Cost: none of these reach Swift, Kotlin or .NET until then; `core-wasm` reaches them now through
the harness member list.
Reverse: none needed.
