# CU-K1: reopening a closing document, changed ids, one active event

Upstream #1312 is ported to `epdf-kernel`. `kernel/reopen.json.zst` replays 29 of 29, `kernel/lifecycle.json.zst`
95 of 95 and `plugins/view-manager/plugin.json.zst` 13 of 13. Before the change they had 28, 9 and 1 red cases.

A document can be opened under the id of one that is still closing. It gets its tab at once, `loading`, and the
engine opens it when the old close has finished (`claim_id` and `wait_for_close` in
`crates/epdf-kernel/src/kernel.rs`). An id that is open is refused with `document already open: <id>`, code
`conflict`, wherever the second one comes from. An old document's late answers go through `has_id` and
`published_of`, so they never reach the document that has the id by then.

`Documents::on_id_changed()` says when a tab gets its own id, before a store subscriber reads anything.
`on_active_changed` comes once per outermost write, also when a subscriber selects another tab on the way.

With storage, a reopen waits for the slot:
`a_document_opened_again_under_a_closing_id_waits_for_the_slot` in
`crates/epdf-viewer-host/tests/sync_storage.rs` holds the last write back, sees no second `acquire` until the
first `release`, and finds that write in the reopened document. `native_engine.rs` needed no change.

## Upstream tests outside the vectors

| Upstream | Rust |
|---|---|
| `reopen-closing-id.test.ts:85`, `:103` with `loading`; `:331`, `:385`, `:423` | `crates/epdf-kernel/tests/reopen_closing_id.rs` |
| `reopen-closing-id.test.ts:344` | none, the Rust kernel has no grants (CU-K1-D3) |
| `event-hook.test.ts:57`, `:70` | `crates/epdf-kernel/src/event_hook.rs` |
| `documents-events.test.ts:144`, `sync-connection.test.ts:966`, `:996` | `crates/epdf-kernel/tests/sync_connection.rs` |

## The harness

The Rust harness dropped a returned `undefined` from the `@@called` entry of a scripted callback, and the
TypeScript records it (`scriptedFn` in `tooling/plugin-conformance/src/scenario.ts`). Three `kernel/reopen` cases
show the difference. The fix has its own commit, and every other vector file keeps the red cases `CU-V.md` lists.

## Open

`kernel/scope`, `kernel/platform` and `kernel/save` stay red for CU-K2, CU-K3 and CU-K4.

`a_valid_outcome_through_the_same_abi_path_is_stored` in
`crates/epdf-viewer-host/tests/sync_storage_foreign.rs` failed once in a full run, then passed 20 of 20 alone.
Its storage thread records the answer's code at `crates/epdf-viewer-host/tests/sync_storage_foreign.rs:297`, after
the call that lets the edit finish, so the test can read the list too early. We left it as it is.
