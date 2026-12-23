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

## Work with a PDF

- [Search and select text](text.md)
- [Annotations, stamps, measurements and redaction](annotations.md)
- [Fill forms and handle signatures](forms-and-signatures.md)
- [Work with a document's structure](document-structure.md)

## Work with the engine

- [Open and save documents](opening-and-saving.md) covers fetchers, passwords, and saving edits.
- [Sync annotations between devices](sync.md) covers exchanging edits with other copies or your
  server, and recovering what a server hasn't confirmed.
- [Coordinates, identity, permissions and events](concepts.md) covers engine conventions, errors,
  and cancellation.
- [Configure plugins](plugins.md) maps each plugin to its reader feature, capability, model and
  view.
- [Build and consume a local engine](local-engine.md) covers a source build and the demo app.
