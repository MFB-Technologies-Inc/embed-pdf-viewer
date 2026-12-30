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

### CU-E3-D1: a prepare holds its document's line

In upstream every call waits in `WorkerQueue`, so the cancel of an abandoned signing can take the
prepare's place. Our worker takes calls first in, first out, and only a storage-backed document had a
line on the kernel thread. Now `signatures.prepare` opens one for any document
(`crates/epdf-viewer-host/src/native_engine.rs`), and what is asked after it waits until its answer is
read. Without storage, that line takes no more calls once the prepare and its cancel are done. The cost: a call behind a prepare takes one more trip
to the kernel thread, and an engine destroyed while a prepare runs refuses the calls behind it, as
upstream does, where they used to run.

### CU-E3-D2: divergence, an abandoned signing is announced, and so is its end

Upstream announces only a signing it hands over. ER-D1 has us tell of a prepare that finished after
its cancel, and we keep that. The cancel we now send is told of too, so a listener hears
`signatures.prepared` and then `signatures.cancelled` for one id. The cost: an app can get two events
for a call it was told is cancelled.

### CU-E3-D3: divergence, a stopped document still gives a signing back

Upstream rejects the cancel on a document whose storage stopped. We send it. We found no real way for
the two to meet, since nothing else of the document runs beside a prepare, so this only keeps the
engine clean if one turns up. The test has to make up an answer to get there.

### CU-E3-D4: a `:self` scope with no `userId` is refused

`annotations:*:self` matches nothing without `identity.userId`, and upstream refuses such an open
with `InvalidArg` (`packages/engine/main/src/scope/buildHandleScopeContext.ts`). The native engine
opened the document and then refused each annotation write. `opening.test.ts:341` depends on the
refusal, so we ported it. The cost: an app with that mistake in its settings can no longer open a
document. The three permissions guides said such a document opens, and now name the error
(`invalid-input`, which is what the wrappers make of `InvalidArg`). The Swift snippet
`Concepts/ExplainARefusedEdit` opened with such a scope and no identity. It has one now.

### CU-E3-D5: opening the same id again is tested with a second engine

The native engine makes its own ids (`doc-1`, `doc-2`) and never uses one twice, so an open can't
meet the one abandoned before it. The tests put a second engine on the same worker. It counts from
`doc-1` again, and its open works only if the first document was closed.
