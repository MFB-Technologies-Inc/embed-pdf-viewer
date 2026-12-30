# CU-E2: signing without a field

A signature or a certification can now be prepared with no `field`, as a document timestamp could
before. The engine makes a field for it. A change that a signature forbids is now refused as
`ProtectedDocument`, where many kinds said `Forbidden`.

## What changed

`create_signing_field` in `crates/epdf-engine/src/features/signature/mutator.rs` replaces
`create_timestamp_field`. It tries `Signature1` to `Signature1000`, or `Timestamp1` to
`Timestamp1000`. The field and its widget are one object, made with `EPDFForm_CreateMergedField`,
which `crates/pdfium/src/form_write.rs` binds as `create_merged_field`. The widget has no size and no
appearance, sits on the first page, and is set to print and locked. A signing with no field takes
`doc.sign` and can't carry an appearance.

A field that an earlier signature locked is refused by name, with `details.lockedBy`. That goes for a
field the engine has just made too: a lock on names covers it.

`ChangeAuthority::require` in `crates/epdf-engine/src/features/changes/applier.rs` checks what the
signatures forbid before it checks the grants ([CU-E2-D1](../decisions-engine.md)).

The runtime's `/Ff` change moved no form vector. A new test in `crates/pdfium/tests/merged_field.rs`
shows it: under a parent with `/Ff 3`, a field that was there reads 3 and a new one reads 0.

## Tests

| Upstream | Rust |
|---|---|
| `runSignatureConformance.ts:855`, `:895`, `:915`, `:930`, `:951`, `:986`, `:1021` | seven tests in `tests/signature_sign.rs` |
| `signing-field-names.test.ts:43`, `:54` | two in `tests/signature_sign.rs` |
| `packages/core/signature/test/collect.test.ts:497` | one in `tests/signature_sign.rs` |
| `authorizeCapability` | nine in `tests/change_protection.rs`: each kind, its undo and its redo |

One more test has no upstream twin: a refused signing leaves the document, its unsaved edit and a
pending signing as they were. `only_a_document_timestamp_may_leave_the_field_out` is gone, because
upstream dropped the rule it checked.

Before the change 11 tests in `tests/signature_sign.rs` failed, and so did
`a_signature_with_no_field_gets_one_of_its_own` in `tests/signature_ltv.rs`, which replays the 16 cases
of `vectors/signature/signing-field.json` (14 were red). All pass now.

`cargo test -j 4 -p pdfium -p epdf-engine -p epdf-viewer-host --no-fail-fast`: 2,823 passed, 1 failed,
1 ignored (`hot_host_calls`, a measurement). The failure is
`a_second_close_joins_the_close_already_running` in `crates/epdf-viewer-host/src/sync.rs`. It counts
running calls twice and fails when an older call ends in between. It passed when run again.

`epdf-signature-core`, `epdf-plugin-form` and `plugin-conformance` have 17 failing tests, the same 17
with the same scenarios as at `43f8595ccd`. They replay vectors that later tasks port. Clippy with
`-D warnings` on `pdfium` and `epdf-engine`, `cargo fmt` and `cargo check --workspace --all-targets`
are clean.
