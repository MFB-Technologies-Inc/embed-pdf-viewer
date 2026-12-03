# Text

Search a document's text, step through the hits, and select and read text.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Text/SearchAndSelect")

Two plugins work with text. Search finds it and keeps a find bar's state, and selection selects
it and reads it back. Install interaction beside selection.

## Search

A ``SearchCapability`` holds one search session per document.
``SearchCapability/search(_:from:)`` starts a search, superseding one that's running, and
returns when the scan completes, is superseded or is cancelled. Cancelling keeps the hits found
so far. An empty query text clears the session.

Step through the hits the way a find bar does, with ``SearchCapability/nextHit(reveal:)``,
``SearchCapability/previousHit(reveal:)`` and ``SearchCapability/goToHit(_:reveal:)-(Int,_)``.
``SearchCapability/activeHit()`` is the hit the session is on. With the stage plugin installed
too, search reveals each hit it moves to, and the scan starts from the stage's current page.

Each ``SearchHit`` carries its page and its bounds in page space, ready to draw over a render.

When you want every match without touching the session, for an index or an export, use
``SearchCapability/findAll(_:snippets:)-(_,ContentInclusion)``.

> Note: A hit's snippet, the text around the match, needs the `doc.text.copy` permission. With
> ``ContentInclusion/whenPermitted``, the default, a document that forbids copying gives you hits
> without snippets. With ``ContentInclusion/always`` the same document throws
> ``PDFError/Code/permissionDenied`` instead.

## Select text

A ``SelectionCapability`` selects by range, character span, word, line or page, and reads back
the selection's geometry and text. ``SelectionCapability/select(_:)-(SearchHit)`` selects a
search hit's characters, as the snippet above does.

``SelectionCapability/rects(on:)`` gives the selection's boxes on one page, in page space, to
draw a highlight. ``SelectionCapability/readText()`` reads the selected text, pages joined with
a newline. Reading text needs `doc.text.copy`; selecting needs `doc.text.select`.

Indices are PDFium character indices, the space search hits use, not offsets into a Swift
`String`.

## Gestures and events

To select by dragging, bracket the drag with ``SelectionCapability/beginGesture(at:on:)`` and
``SelectionCapability/endGesture()``, extending with ``SelectionCapability/extend(to:on:)`` as
the pointer moves. ``SelectionCapability/events`` delivers `.changed` as the range changes,
`.cleared` when it goes from a range to nothing, and `.committed` when a gesture ends with a
selection.

> Important: Only ``SelectionCapability/endGesture()`` commits.
> ``SelectionCapability/select(_:)-(SelectionInput)`` and the other select calls never fire
> `.committed`, so don't wait for one after selecting from code.

For a find bar or a drag-to-select overlay in your own interface, `EmbedPDFModels` has
`SearchModel` and `TextSelectionModel`, and `EmbedPDFUI` has `SearchBar`,
`SearchHighlightOverlay` and `TextSelectionOverlay` built on them.
