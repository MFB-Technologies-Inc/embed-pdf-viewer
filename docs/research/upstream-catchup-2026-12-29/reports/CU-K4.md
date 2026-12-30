# CU-K4: save, download and a closed print dialog

`documents.save()` now reads the file, gives it to who saves it, and clears the unsaved mark only once that
worked. `kernel/save.json.zst` replays 25 of 25 and `plugins/actions-save.json.zst` 5 of 5. What used to be called
`save` and returned bytes is `download`, as upstream names it. The public `save` of the native wrappers keeps its
name and its answer.

The save is in `save_document` in `crates/epdf-kernel/src/kernel.rs`, and what belongs to one save is in
`crates/epdf-kernel/src/save.rs`. The actions plugin runs will-save with the read and did-save after the hand-over,
as two turns of its queue, so links and buttons work during a long upload. `CU-K4-D1` to `CU-K4-D4` in
`decisions-kernel.md` say where Rust differs from upstream or needs more than it.

`document:download` calls `save`. A native app's `StandardCommandsPlatform.save_file` gets the same bytes, name
and content type, now by way of the kernel (`document_download_gives_the_platform_set_last_what_save_answers` in
`crates/epdf-viewer-host/tests/viewer_host.rs`). Four things changed for the app:

- Without a commands platform the command fails with `unsupported`, and the document stays unsaved. It used to
  report that it ran, save nothing and clear the unsaved mark. `CU-K4-D3` has the details.
- Closing the document while its file is read stops the save, and the command fails with `operation-cancelled`.
- The did-save script runs, and the unsaved mark clears, after the app's `save_file` was called. Both came before
  it.
- Two downloads of one document run one after the other.

A printer that rejects with an `AbortError` ends the print. Until now a user who closed such a PDF dialog got a
second one, for the same pages as pictures.

## Upstream tests outside the vectors

| Upstream | Rust |
|---|---|
| `print.test.ts:383` | `crates/epdf-kernel/tests/print.rs` |
| `testing.test.ts:93` | `crates/epdf-kernel/tests/save.rs`, with a close in place of the test context's teardown |
| `commands.test.ts:46` | `crates/plugins/commands/tests/behavior.rs` |

The harness changed in one place: a `cancel` step now aborts with the reason `controller.abort()` gives
(`cadbfed048`). Two of the 25 cases compare that message.

## Open

A save function that waits for a `save()` of the same document never returns, as upstream. The documentation of
`SaveFile` says so. A download or a save inside `run_document_verb` hangs as before; that is #218.

No wrapper calls the new save yet. `saveDocument` is CU-H's, and so is a native app's say in whether a save
worked: `StandardCommandsPlatform.save_file` returns nothing, so the kernel takes every file it got as saved.
