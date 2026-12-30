# CU-E3: what an abort leaves behind

A `signatures.prepare` aborted after the engine had answered left its signing pending, with an id
nobody had, and every later write was refused `SigningPending`. That signing is now cancelled, before
anything that was asked after the prepare.

An open needed no change. `NativeEngine::open` in `crates/epdf-viewer-host/src/native_engine.rs`
already closes the document when its caller has gone (`if stopped.get()`), so
`an_open_aborted_after_the_worker_answered_closes_its_document` passed before we started.

## What changed

`GiveBack` in `native_engine.rs` is upstream's `giveBack` for a signing. `settle_now` uses it when a
prepare's caller doesn't get the answer, and the cancel goes ahead of what waits in the document's
line. For that, every prepare now holds a line ([CU-E3-D1](../decisions-engine.md)). A listener hears
of the abandoned signing and of its end (CU-E3-D2).

An open whose scope names `annotations:*:self` with no `userId` is refused, as upstream does
(CU-E3-D4).

The first commit closes what the CU-E2 review left. `ChangeAuthority::allows` is upstream's
`allowsCapability`, and the three checks of `doc.forms.script` use it. `assert_not_locked` has three
more tests, and `forms.setSignatureAppearance` is in `tests/change_protection.rs`.

## Tests

All are in `crates/epdf-viewer-host/tests/viewer_host.rs`.

| Upstream | Rust |
|---|---|
| `opening.test.ts:297`, `:313`, `:341` | three `abandoned::` tests, with a second engine on the worker (CU-E3-D5) |
| `signing-aborted.test.ts:16` | `a_prepare_aborted_at_any_moment_is_aborted_whole_or_hands_its_signing_over` |
| `signing-events.test.ts:16`, `:56` | two `abandoned::` tests; both passed before the change |
| `worker-queue.test.ts:176` | `cancels_the_signing_of_an_aborted_prepare_before_a_write_asked_after_it`, with and without storage |
| `worker-queue.test.ts:199` | `an_abort_right_after_the_answer_of_a_prepare_changes_nothing`; for an open, the last turn of the `opening.test.ts:313` test |
| `worker-queue.test.ts:222` | `closes_a_document_whose_answer_could_not_be_taken` |
| `signature.test.ts:916` | `a_cancelled_two_phase_signing_leaves_the_document_editable` |

`worker-queue.test.ts:209` has no Rust twin. It aborts while a promise that `take` returned is on its
way, and nothing here returns one. An open aborted while its pages are read is aborted, and its
document closed.

`a_prepare_cancelled_while_it_runs_still_tells_of_the_parked_signing` in
`crates/epdf-viewer-host/src/sync.rs` expected one event. It now expects two, and its name says so.

Before the change these failed: the prepare aborted after its answer, the one asked before a write,
the one aborted at any moment, the one on a stopped document, the two-phase signing, and the refused
open. All pass now, 25 runs in a row.

`cargo test -j 4 -p epdf-engine -p epdf-viewer-host --no-fail-fast`: 2,750 passed, none failed, 1
ignored (`hot_host_calls`, a measurement). `a_second_close_joins_the_close_already_running`, which
the CU-E2 report names, failed in one earlier run and passed in the 13 after it.

`epdf-signature-core`, `epdf-plugin-form` and `plugin-conformance` still have 17 failing tests, which
replay vectors of later tasks. `cargo fmt`, clippy with `-D warnings` on the two crates and
`cargo check --workspace --all-targets` are clean.
