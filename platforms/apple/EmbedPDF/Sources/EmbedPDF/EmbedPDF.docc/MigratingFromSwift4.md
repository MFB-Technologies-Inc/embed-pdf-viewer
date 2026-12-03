# Moving from 0.0.0-swift.4

Update code written against `0.0.0-swift.4`: the changes that need an edit, and the deprecated
spellings with their replacements.

Most renames since `0.0.0-swift.4` keep the old spelling as a deprecated shim, so the compiler
names the replacement for you. The changes below have no shim. Each release's own breaking
changes since then are in its release notes, from `0.0.0-swift.8` on.

## Changes that need an edit

- ``PDFError/code`` is a non-optional ``PDFError/Code``, not `String?`. `error.code ==
  "not-found"` still compiles, because a string literal is a code, but `if let code = error.code`
  doesn't. `error.code == nil` compiles with only a warning and is always `false`, so a branch
  behind it never runs: delete it. Prefer `catch PDFError.Code.notFound`.
- ``AnnotationInfo``, the new read result, types what ``AnnotationRecord`` kept as text:
  `createdAt` and `modifiedAt` are `Date?` (the engine's text is `rawCreatedAt` and
  `rawModifiedAt`), `subtype` is an ``AnnotationSubtype``, and ink, highlight and note colors are
  ``AnnotationColor``. Code that names ``AnnotationRecord`` as the result type still compiles
  against a deprecated overload.
- Counts and indexes are `Int`. An untyped `let count = try await viewer.documentCount()` is now
  an `Int`, so arithmetic that mixed it with `UInt64` or `UInt32` needs a conversion. A value out
  of the engine's range throws ``PDFError/Code/invalidInput`` instead of trapping.
- The read-side `intent` and `borderStyle` members of ``AnnotationInfo``'s details, such as
  `AnnotationInfo.Ink.intent` and `AnnotationInfo.Ink.borderStyle`, are open types,
  `AnnotationIntent?` and `AnnotationInfo.BorderStyle`, not `String?` and `String`. Comparing
  with a string literal still compiles; code that needs a `String` uses `.rawValue`.
  Interpolating the optional `intent` now prints it without quotes: `Optional(ink-highlight)`,
  where it printed `Optional("ink-highlight")`.
- ``AnnotationPatch`` requires `Decodable` as well as `Encodable`, so
  `defaults(for:as:)` can read a tool's defaults typed. Every patch in the package conforms. Only
  a type of your own that conforms to ``AnnotationPatch`` needs an `init(from:)`.
- An ``AnnotationLinkTarget/goto(_:)`` carries a page-space ``PageDestination``, and a link's
  `target` reads one. Before, a goto target dropped its coordinates.

API that first appeared after `0.0.0-swift.7` and was never tagged changed without shims too:

- ``PageGeometry``'s `renderRotation` is ``PageGeometry/turn``, and
  ``PageGeometry/toDisplay(_:)-(CGImage)`` throws.
- `RenderRevisions.task()` and `TextSelectionModel.task()` are gone. Both models observe by
  themselves, so delete the call.
- `TextSelectionModel.dragBegan(at:on:start:)` is synchronous and returns nothing: call it
  without `await` or a `Task`. `dragEnded()` now returns whether the drag began on text.

## Deprecated spellings

| Deprecated | Use |
|---|---|
| `PDFViewer.stateRevisions`, `reportedErrors` | ``PDFViewer/observeStateRevisions()``, ``PDFViewer/observeReportedErrors()`` |
| `PDFError(name:code:detail:)` with a `String?` code | `PDFError(_:detail:name:)` |
| `allows(_:in:)` with a `String` | a ``DocumentPermission``, or a string literal |
| tool ids as `String` | a ``ToolID``, or a string literal |
| annotation subtypes as `String` (`createMarkup`, `previewMarkup`) | an ``AnnotationSubtype``, or `AnnotationSubtype(_:)` for a string |
| `activeToolId()`, `defaultToolId()` | `activeToolID()`, `defaultToolID()`, which return a ``ToolID`` |
| `reorder(_:to:)` with a JSON string | an ``AnnotationPosition`` |
| `Bool?` parameters whose `nil` meant the engine default | a plain `Bool`, or a ``ContentInclusion`` where the default follows the session's scope |
| `UInt32`, `UInt64` and `Int64` counts and indexes | `Int` |
| `SearchModel.activeIndex` | `activeHitIndex` |
| `StageReaderModel.currentPageIndex` | `pageIndex` |
| `AnnotationInfo.fieldsJson`, `groupId` | `fieldsJSON`, `groupID` |
| `get(_:)`, `list(_:)`, `selected()` and `hitTest(at:on:)` returning ``AnnotationRecord`` | the overloads returning ``AnnotationInfo``; its `record` gives the record back |
| `PDFViewer.render(in:)`, `search(in:)` | ``PDFViewer/render(for:)``, ``PDFViewer/search(for:)`` |
| ``PDFDocument`` | ``DocumentInfo`` |
| `Annotation` | ``AnnotationRecord`` |

## When the shims go

A deprecated shim survives at least one tagged release, so you can build against it, read the
warnings and move over before anything is deleted. `0.0.0-swift.5` shipped with every shim above
in place, so none is removed before `0.0.0-swift.6`. `render(in:)` and `search(in:)` were
deprecated after `0.0.0-swift.7` and survive at least the release that followed it. No release
has been picked for removing any of them, and as of `0.0.0-swift.15` all are still there.

``PDFDocument`` and `Annotation` go in a future release, not yet chosen, and their deprecation
messages say so. Until then, they collide with framework names exactly as before:
<doc:NameCollisions> has the details.
