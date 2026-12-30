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
