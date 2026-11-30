# CU-C4 decisions

Decisions made while porting #1166, #1171, #1173, #1168 and the engine half of #1180 into
`epdf-engine`, on `research/catchup-2026-11-30-c4` from `b77432d9a`. None adds a Rust-only
divergence.

## CU-C4-D1. The `takesImage` read comes forward from CU-C5

Decision: push button rows read `takesImage` (`readButtonTakesImage`, `takesImageOf`) in this job:
`read_button_takes_image` in `crates/epdf-engine/src/features/forms/button_image.rs`, and
`takes_image_of` in the form plugin's prediction of a created push button. Every write of the fact
(a draft's or a patch's `takesImage`, `imageFieldWidgetActions`, the refusals, the undo guard
`canTakeImage`, `fieldOfRows` in copies and imports) stays with CU-C5.
Reason: the regenerated vectors put `takesImage` on every push button row, so `forms_copy`,
`a_fields_purpose_and_format`, `a_push_button_holds_a_picture` and `form_reader` could not pass
on the assignment work alone, and the job's done line is no `epdf-engine` failure.
Cost: CU-C5 starts from a read it didn't write and must keep `is_import_icon_script` and the
plugin's hand-written matcher in step.
Reverse: drop the member from `FormFieldKind::Pushbutton`; the four tests fail again on it.

## CU-C4-D2. `lockedBy` reads the locks once per document version, and every read is handed them

Decision: `DocumentSession::field_locks` caches `fieldLocksOf` by `cache_sequence`, as
`signatureLocks.ts` caches by `cacheSeq`. Every field read takes the locks as an argument
(`read_field`, `read_form_fields`, `read_form`, `read_at`, `read_field_in`), and `FormMutator`
carries them in `locks`, which its `'protect'` write check reads too. The signature reader's own
field reads, the default lock of a signing and the calculation-order undo pass `None`, as
`readStructure` passes `null`.
Reason: reading the protection inside each field read built the signature model 16 times for a
reset of 5 fields, and `signature_protection::named_reset_builds_signature_model_once` holds it to
one.
Cost: a signature parameter on every read function; a caller that forgets the locks reads
`lockedBy: null` without an error.
Reverse: none needed short of a different cache home.

## CU-C4-D3. The form FFI keeps `for_anyone` until CU-C8, translated to the assignment

Decision: `FormField.for_anyone` in `crates/plugins/form/src/ffi.rs` reads `assignment.kind ==
'anyone'`; a create with `for_anyone: Some(true)` sends `{ kind: 'anyone' }`; a patch with
`Some(true)` sends it and drops a `GroupId` clear beside it, and `Some(false)` without a group
sends `unassigned`. The records, the UniFFI surface and the Swift, Kotlin and .NET tests are
unchanged; CU-C8 replaces them with the assignment (D-1, no shim in the released surface).
Reason: the engine no longer reads `forAnyone`, and `epdf-viewer-host`'s
`anyone_fields_and_a_picture_button_survive_save_and_reopen` failed through these records. The
brief asks for the smallest change that keeps the wrappers working.
Cost: until CU-C8, `for_anyone: Some(false)` on a field in a group takes it out of the group, where
`forAnyone: false` used to leave the group alone.
Reverse: CU-C8 removes the translation with the field.

## CU-C4-D4. The new runners are vectors where one session runs them, Rust tests where they hand on

Decision: the change generator's anyone-fields group follows the new `runAnyoneFieldsConformance`
(18 cases, CU-C3-D2), and two groups are new: `field-placeholder.json` (11 cases, the signed page
carried as `fixtures.signed`) and `field-locks.json` (2 cases). A save and reopen, an export and
import, a signing and a `'permit'` session are `crates/epdf-engine/tests/field_placeholder.rs` (7
tests) and `field_locks.rs` (3 tests). `allowsField` is the main thread's, so its lock and
assignment checks are `the_fill_and_sign_checks_answer_as_the_write_does` in
`crates/epdf-viewer-host/src/native_engine.rs`. The anyone-fields group adds one case the runner
doesn't have, `af:n8` (`assignment: null` refused).
Reason: the same split the 2026-11-27b run made for anyone fields.
Cost: `allowsField` after a signing in the same session, and under `'permit'`, have no Rust
test: `NativeEngine` has no `'permit'` policy and its signing test runs no `allowsField`.
Reverse: move cases between the vector and the Rust files.

## CU-C4-D5. A field row read without `assignment` takes its group's, and a draft tells `null` from absent

Decision: `FormFieldBase` deserializes through `FormFieldBaseRead`, which fills a missing
`assignment` from `groupId` (`withAssignment`) and a missing `lockedBy` and `placeholder` with
none. `FormFieldDraft.group_id` and `FormFieldPatch.group_id` became `Patch<Value>`, beside a
`Patch<Value>` `assignment`. A form import completes its bundle (`completeFormBundle`) before it
plans, as `FormImporter.import` now does.
Reason: `schema.test.ts` reads an older row's assignment from its group, and `assignmentAfter`
refuses `groupId: null` beside an `assignment`, which `Option<String>` could not see.
Cost: `FormFieldBaseRead` repeats the base's members; a new member must go in both.
Reverse: none needed.

## CU-C4-D6. The engine's own `form_field_after` doesn't predict the assignment

Decision: `epdf-engine`'s `form_field_after` (`crates/epdf-engine/src/features/forms/field.rs`) is
left as it is; the update writes the assignment and reads the field back. The form plugin's
transcription of `predict.ts` (`crates/plugins/form/src/engine.rs`) does predict `assignment`,
`groupId`, `lockedBy: null` and `placeholder`, which work-order item 1 and item 6 name.
Reason: in the engine, `formFieldAfter` only checks a new default before the write; nothing reads
its assignment.
Cost: none found.
Reverse: none needed.
