# CU-P4: what the plugins ask the viewer for

Links and outline entries open websites with the app's `open_uri`. The stamp and attachment tools get their file from
the app's `pick_file`, and `snapshot:save` goes through `save_file`. `reveal(field)` brings a signature field into
view, and the commands plugin lets go of a closed document. `CU-P4-D1` to `CU-P4-D5` in `decisions-kernel.md` say where
Rust differs. This is the last plugin task: its 23 cases are green.

## Who is asked

An opener, a picker or a platform installed the old way goes before the viewer's own, except for a link: there the
app's `open_uri` goes before the framework's opener, as upstream. An address the viewer opens passes `address_of` first.
The framework's opener gets the link's address as it is, and checks it itself, as upstream.

A document's own picker (`set_file_picker_provider`) is one install, not one function: its remover takes away only
itself, also when the same function was set twice. Installing `None` turns the tools off.

The picked file goes to the spot that was clicked. It's dropped when the user switched to another tool meanwhile, also
when they switched back, or closed the document. Picking the same tool again keeps it.

## Harness

The TypeScript hands the engine a picked `File` whole, and Rust hands it the file's bytes. The vectors record the
`File`, so the comparison in `crates/plugin-conformance/src/canonical.rs` takes the bytes for it in one place, the
`resources.file` of an op, and only when the op's `data.file` says the file's name and type. The cost: a case can't show
that the engine got a `File` and not its bytes, and another resource that carries a `File` will need the same rule.

## Tests the vectors don't cover

| Subject | Where |
|---|---|
| a host's bytes after a placement, a tool switch, a close, no file, a refused stamp | `crates/plugins/annotation/tests/click_then_pick.rs` |
| a page deleted while the user picks | the same file |
| a native host with no picker | the same file, and `crates/epdf-viewer-host/tests/viewer_host.rs` |
| `reveal` on all four page rotations, before the first layout, for a field with two boxes and one of no size | `crates/plugins/signature/tests/behavior.rs` |
| `reveal` through the native handle | `crates/plugins/signature/tests/ffi.rs` |
| a closed document's plugins, a removed command | `crates/plugins/commands/tests/closed_document.rs` |
| a snapshot with and without an app's platform | `crates/epdf-viewer-host/tests/render_snapshot.rs` |

## What a native app sees change

- `snapshot:save` without a commands platform fails with `unsupported`. It used to say that it ran, and saved nothing.
- A stamp or attachment whose tool the user left and came back to while picking isn't placed. It used to be.
- A picker that fails is logged as `[annotation] picking a file failed:`.
- `SignatureHandle` has `reveal(field)`. The Swift, Kotlin and .NET packages don't pass it on yet.

A file picker that an app has set works as before, and so does taking it away.

## Open

- CU-W gives the plugin a picked browser `File` as `{"$bytes": ...}`, or as `{"$host": n}` with `$hostBytes`. A bare
  `{"$host": n}` can't be read.
- CU-W adds `reveal` to the three packages and their API coverage lists.
- When CU-H gives native apps an `open_uri`, a wrapper must not open the address that `activate` returns a second time:
  a `uri` status is also the answer for a website that was opened.
- The website's generated pages under `docs/content/native` and `website/src/content/docs/native` still have the old
  text about `snapshot:save`. The guides they come from are right.
