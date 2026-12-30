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

### CU-K2-D1: what's shared is the `Rc` that `capability_any` gives

Upstream gives the same view of a document's scope while anyone holds it. In Rust that object is the
`Rc<dyn Any>` from `Kernel::capability_any` and its siblings. The typed lookups (`Kernel::capability`, `ctx.get`)
return a clone of the value inside and drop the `Rc`, so the next lookup builds the view again. Both views we
have, `Documents` and `CommandsCapability`, are handles with no state of their own, so nothing tells the two
apart. The cost: three small allocations per typed lookup, and a plugin's `in_scope` view can't keep state.
Both are noted in the code.

### CU-K2-D2: a freed key goes when the next object is made

`shared-by-key.ts` drops a key with a `FinalizationRegistry`. An `Rc` tells nobody when it goes, so `SharedByKey`
in `crates/epdf-kernel/src/shared_by_key.rs` removes the freed keys each time it makes an object. The cost: up
to one round of dead keys stays until then, and making an object walks the map.
`shared-by-key.test.ts:27`, which refuses an object as a key, is a TypeScript type test and has no Rust side.

### CU-K2-D3: the commands plugin still keeps what it showed for a closed document

#1331 also makes the commands plugin let go of a closed document's results, and of a removed command. The three
tests for that are on CU-P4's list in `reports/CU-V.md`, so the change is CU-P4's. This task only made an empty
string an id there. The cost until CU-P4: one set of results stays per id somebody asked about, and more than
that. The `contexts` cache in `crates/plugins/commands/src/controller.rs` also keeps the capabilities a command
found, so a closed document's plugins stay in memory until somebody asks about that id again. That leak is older
than this work.
