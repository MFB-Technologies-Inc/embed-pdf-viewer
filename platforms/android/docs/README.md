# EmbedPDF for Android

Use these guides to install the SDK, show a PDF, and choose the viewer capabilities your app needs.
The [Android API reference] covers the Kotlin types and members. The examples in these guides
come from the compiled Android samples.

[Android API reference]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/

## Start here

- [Getting started](getting-started.md) covers requirements, installation, and showing a PDF in
  the ready-made reader, then adding tools, bookmarks and form input.

## Build your interface

- [Build a Compose reader](compose-reader.md)
- [Use the models with Android Views](views-without-compose.md)
- [Move around and render pages](viewing.md) covers zoom, layout, page navigation and page images.
- [Show several documents](tabs.md) covers tabs and documents side by side.
- [Colors, layout and languages](appearance.md)
- [Add commands, panels and tools](commands-and-tools.md) covers toolbars, keyboard shortcuts and
  tools of your own.
- [Handle links and actions](links-and-actions.md) covers checking an address before you open it,
  what a PDF may do by itself, and every network request.

## Read and change a document

- [Open and save documents](opening-and-saving.md) covers fetchers, passwords, saving edits, sharing
  and printing.
- [Search and select text](text.md)
- [Work with a document's structure](document-structure.md) covers pages, bookmarks, attachments,
  metadata and undo.

## Annotate

- [Annotations, stamps, measurements and redaction](annotations.md) has the calls every kind shares.
- [Annotation types](annotation-types.md) has the fields of each kind.
- [Comments and reviews](comments.md)
- [Use stamps](stamps.md)
- [Measure on a page](measurements.md)
- [Redact a document](redaction.md)
- [Export and import annotations](import-export.md)
- [Sync annotations between devices](sync.md) covers exchanging edits with other copies or your
  server, and recovering what a server hasn't confirmed.

## Work with forms and signatures

- [Fill forms and handle signatures](forms-and-signatures.md)
- [Build forms](build-forms.md)
- [Sign, check and trust signatures](signatures.md)
- [Build a signing flow](signing-flow.md) covers several people who each sign their own part.

## Work with the engine

- [Coordinates, identity, permissions and events](concepts.md) covers engine conventions, errors,
  and cancellation, and lists what the reader has and what you build.
- [Permissions](permissions.md) covers limiting what a user may do.
- [Configure plugins](plugins.md) maps each plugin to its reader feature, capability, model and
  view.
- [Build and consume a local engine](local-engine.md) covers a source build and the demo app.
