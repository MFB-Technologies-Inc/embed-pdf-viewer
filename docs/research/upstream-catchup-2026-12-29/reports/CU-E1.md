# CU-E1: sync drops and held changes

A dropped sync record now names the user whose apply brought it, and two users' waiting changes with
one revision are both held. `API_VERSION` is 3.11. This ports upstream's `380affdcc1`, `b5550207a8`
and `3ee68f9606`.

## What changed

`SyncDrop` in `crates/epdf-engine/src/sync/types.rs` has `author_id`, serialized as `authorId` and
`null` for trusted input. The planner (`crates/epdf-engine/src/sync/plan.rs`) keeps it with each drop
through its passes, so a change refused in a later call still names its first sender.
`hold_unconfirmed` takes a record as a repeat only when the revision and the user id are both equal.
Rights and display name don't count, as upstream. Held changes with equal revisions are checked in
the order they arrived.

The UniFFI record in `crates/epdf-viewer-host/src/sync.rs` has the field, with a default of none.
Swift and Kotlin show it as soon as their bindings are generated again. C# has a wrapper type of its
own, which CU-H changes.

## Tests

| Upstream file | Rust |
|---|---|
| `plan.test.ts:515`, `plan.test.ts:536`, `plan.test.ts:545`, `plan.test.ts:561` | seven new tests in `src/sync/tests/plan.rs` |
| `plan.test.ts:464` | already ported; it asserts no drop, so nothing changed |
| `waiting.test.ts` | the existing tests in `src/sync/tests/waiting.rs` check the author |
| `sync-author.test.ts:351`, `sync-author.test.ts:382`, `sync-author.test.ts:616` | one new and two changed in `tests/sync_author.rs` |
| `sync-capacity.test.ts`, the six listed and `sync-capacity.test.ts:288` | new `tests/sync_capacity.rs` |
| `sync-acceptance.test.ts:246` | new in `tests/sync_acceptance.rs` |
| `sync-record-store.test.ts:122` | `src/features/sync/tests/record_store.rs` checks the author |

CU-V's list lacks `plan.test.ts:545`, "counts a waiting change once when its author sends it again
with %s". Its three rows are ported. They fail when a repeat is matched on the whole author.

Before the change the tests didn't compile, for want of the field. With the field alone, the
moderator's edit and delete (`plan.test.ts:515`), the waiting delete (`sync-author.test.ts:382`) and
`every_change_kind_has_the_version_it_arrived_in` failed. All pass now.

`cargo test -j 4 -p epdf-engine -p epdf-viewer-host --no-fail-fast`: 2,712 passed, 1 failed, 1 ignored
(`hot_host_calls`, a measurement). The failure is `a_signature_with_no_field_gets_one_of_its_own`,
which CU-V gives to CU-E2. Clippy with `-D warnings`, `cargo fmt` and `cargo check --workspace
--all-targets` are clean. Without `-j 4` the linker was killed for memory while other tracks built.
