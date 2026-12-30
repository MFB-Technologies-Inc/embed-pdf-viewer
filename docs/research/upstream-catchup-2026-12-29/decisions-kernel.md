# Kernel track decisions, upstream catch-up 2026-12-29

One entry per decision, in job order. The jobs' reports are under `reports/`.

### CU-K1-D1: closing a document no longer cancels its download

`download_file` in `crates/epdf-kernel/src/kernel.rs` used to reject a running download as soon as its
document closed, an addition of ours. Upstream cancels it only on the caller's signal, and
`a-late-download-leaves-the-next-one-unsaved` in `kernel/reopen.json.zst` records that: the bytes arrive
after the close, and the document that has the id by then stays unsaved. We took upstream's behaviour.
The cost: a caller who closes a document and wants to stop its download has to abort the signal.

### CU-K1-D2: `on_id_changed` has a type, the other lifecycle events are still JSON

`Documents::on_id_changed()` gives an `EventHookSource<DocumentIdChanged>`, so its native event needs no
parsing. The cost is one event that looks different from its neighbours in `LifecycleEvents`.

### CU-K1-D3: a retry's test stands in for a grant's

`reopen-closing-id.test.ts:331` and `:344` open a grant, which the Rust kernel doesn't have. The first is
ported with the retry of a failed document, which answers through the same `opened_result`. The second,
about the passphrase request a grant shows, has no Rust side and no test. The cost: whoever ports grants
has to port that test with them.

### CU-K1-D4: a finished close always forgets its sync connection

`Connecting::closed` in `crates/epdf-viewer-host/src/sync_connector.rs` kept the entry when another
document had the id, taking it for the newer one's. Now the id can be taken while the old close runs, and
the newer document connects only after it, so the entry is always the old one's. The native API lets
nobody choose a document's id, so today only the unit test reaches this.
