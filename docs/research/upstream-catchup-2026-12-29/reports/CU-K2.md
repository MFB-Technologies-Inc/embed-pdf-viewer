# CU-K2: a scope keeps to its document

Upstream #1327, and the kernel's half of #1331, are ported. `kernel/scope.json.zst` replays 3 of 3 and
`plugins/commands/plugin.json.zst` 32 of 32; they had 3 red cases each.
`only-an-open-document-downloads` in `plugins/commands/lists.json.zst` is green too. The two cases still red
there need the host's platform, CU-K3.

A workspace capability resolved for a document is now a view that depends only on the id
(`workspace_view_of` in `crates/epdf-kernel/src/kernel.rs`, over the new
`crates/epdf-kernel/src/shared_by_key.rs`). It's there before the document opens and after it closes, and a
changed id or a reopen leaves it alone. It never falls back to the active document. In the commands plugin an
empty string is an id as well, where it used to mean the active document.

## Issue #220

`document:download` and `document:print` are enabled only when `can_download()` and `can_print()` say so.
[#220](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/220) reproduced before the change:
`document_download_is_off_once_its_document_has_closed` in `crates/epdf-viewer-host/tests/viewer_host.rs`
found the download enabled after the close. It passes now, and
`a_document_is_downloaded_and_printed_only_while_it_is_open` in `crates/plugins/commands/tests/behavior.rs`
covers both commands. The issue expected a small difference from upstream. There is none: upstream made the
same change.

The cost: `document:print` is also off where the host has no printer, which is every native app today. It was
already refused there, because its `allowed` asks `can_print()` too.

## Upstream tests outside the vectors

| Upstream | Rust |
|---|---|
| `in-scope.test.ts:95` | `crates/epdf-kernel/tests/lifecycle_current.rs` |
| `shared-by-key.test.ts:7`, `:16` | `crates/epdf-kernel/src/shared_by_key.rs` |
| `shared-by-key.test.ts:27` | none, a TypeScript type test (CU-K2-D2) |
| `commands.test.ts:41`, `commands.plugin.test.ts:248` | `crates/plugins/commands/tests/behavior.rs` |

## Also fixed

The kernel panicked at `expect("committed")` when a store subscriber closed a document in the write that
publishes it. `commit_ready` now tells `on_opened` with the document it published, as upstream does. The test is
`a_document_closed_by_the_write_that_publishes_it_was_still_opened` in
`crates/epdf-kernel/tests/lifecycle_current.rs`.

Two tests cover what CU-K1 changed: a reopen after a close that couldn't store its last write
(`crates/epdf-viewer-host/tests/sync_storage.rs`), and a save still running when its document closes
(`crates/epdf-viewer-host/src/sync.rs`).

## Open

For CU-W: `Memo` in `crates/epdf-web/src/exports.rs` holds every view it has described, and evicts only the
capabilities of document plugins. A page that asks for views under ever new ids keeps one for each. This is from
reading the code; no test shows it.
