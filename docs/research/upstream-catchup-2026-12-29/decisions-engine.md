# Decisions of the engine track, upstream catch-up 2026-12-29

CU-E1, CU-E2 and CU-E3 add their entries here. The shared ones are in [`decisions.md`](decisions.md).

### CU-E1-D1: `SIGNATURE_WITHOUT_FIELD_SINCE` is ported without a vector

Upstream added it beside `API_VERSION` 3.11 as `'3.10'`. `crates/epdf-engine/src/features/changes/kinds.rs`
has it too, so the list of versions stays complete. `kinds.json` doesn't record it and nothing in the
Rust reads it yet. The cost: no test notices if upstream changes the value.

### CU-E1-D2: `sync-capacity.test.ts` is ported only where upstream changed it

No Rust test named that file before. `crates/epdf-engine/tests/sync_capacity.rs` now holds the six
tests CU-V lists, as seven Rust tests, and "loads a trusted client snapshot larger than the encoded
manifest limit", which upstream didn't change and no Rust test covered. Two more that upstream didn't
change are not ported:

- "another writer can continue before a deferred change is replayed with its author". Rust tests cover
  that the refusal is atomic. None covers the other writer going on, or the replay.
- "rollback after %s restores usage, bytes and events before retry". Covered in pieces, by
  `crates/epdf-engine/src/features/sync/tests/record_store.rs` and
  `crates/epdf-engine/tests/sync_rollback.rs`. Neither checks the events, or an apply tried again
  while bytes wait.

### CU-E2-D1: what the signatures forbid is checked beside the grants

`ChangeAuthority` in `crates/epdf-engine/src/features/changes/applier.rs` has a `protection` of its own,
as upstream's has. It was part of `grants` before, so a request with `grants: null` and a protection
wasn't held to the protection. Upstream holds it. We found no caller in upstream that sends the two
together, so this matters only to a host that builds its own requests.

`require` now answers `ProtectedDocument` when a signature took the capability away, and `Forbidden`
when the grants never gave it. The kinds whose answer changed are the metadata, attachment, outline and
page changes, `pages.setScale`, `annotations.reorder`, an `annotations.import` that restores
authorship, the form design changes, `forms.import`, `forms.importValues` and `forms.reset`. The cost:
an app that looks for `Forbidden` on a signed document has to look for `ProtectedDocument` as well.

### CU-E2-D2: the refusal per change kind has tests, not vectors

One vector sees the new answer, `a-certification-that-allows-signing-takes-a-seal` in
`tooling/engine-conformance/vectors/signature/signing-field.json`, for `forms.createField`. The other
kinds are in `crates/epdf-engine/tests/change_protection.rs`, whose code and message we took from
upstream's `packages/engine/core/src/auth/scope/authority.ts`. The cost: if upstream changes the rule
for one kind, no replay notices.
