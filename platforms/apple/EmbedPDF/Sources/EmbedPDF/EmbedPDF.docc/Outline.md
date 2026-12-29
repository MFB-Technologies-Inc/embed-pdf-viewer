# Outline

Read a document's bookmarks as a tree, follow them, and add, change, move and delete them.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Outline/EditOutline")

``OutlineCapability`` needs `outline()` in the viewer's configuration.

## Read the outline

Opening a document doesn't read its outline. ``OutlineCapability/ensureLoaded()`` does, and until it
returns every read is empty. An `OutlineModel` calls it for you.

``OutlineCapability/list()`` gives every ``OutlineItem``, depth first. To build a tree of your own,
start with ``OutlineCapability/children(of:)`` for `nil`, the top level, and call it again for each
item. An item's fields:

| Field | What it is |
|---|---|
| `itemRef` | its ``OutlineItemRef``, the same for as long as the item lives, wherever it moves |
| `parent` | the item it sits under, `nil` at the top level |
| `title` | its title, as written |
| `target` | where it goes, `nil` when it goes nowhere |
| `action` | its action, `nil` when it has none |
| `open` | whether the file says its children show at first, always `false` without children |
| `color` | `#rrggbb`, `nil` when the file sets none |
| `bold`, `italic` | the title's style |

A read stops at 50,000 items and 128 levels, and skips a loop in the outline. It then lists what it
got, and ``OutlineCapability/isIncomplete()`` answers `true`. Say so in your interface.

## Show it as a list

``OutlineCapability/rows()`` gives only the rows that show, each with its `depth`, whether it
`hasChildren` and whether it's `expanded`, which is what a list view draws. Items under a collapsed
one are left out. Change that with ``OutlineCapability/expand(_:)``,
``OutlineCapability/collapse(_:)``, ``OutlineCapability/toggle(_:)``,
``OutlineCapability/expandAll()`` and ``OutlineCapability/collapseAll()``, or open the way to one
item with ``OutlineCapability/reveal(_:)``.

Expanding changes what your reader sees, not the file. An item's `open` is the other way round: it's
stored in the PDF, for the next app that opens it, and you change it with an update.

``OutlineCapability/currentItem()`` is the item for where the main view is reading, to highlight as
the reader scrolls. It needs the stage plugin, and is `nil` without it or before the first item.
``OutlineCapability/select(_:)`` and ``OutlineCapability/selectedItems()`` keep a selection for you
to show.

`EmbedPDFUI`'s `OutlinePanel` lists the items, opens and closes them, marks the current one and edits
them, over an `OutlineModel`. <doc:GettingStarted> adds one
to a reader.

## Follow an item

``OutlineCapability/activate(_:)`` follows an item as a click does, and its ``LinkActivation`` says
what happened, or what's left for you:

@Snippet(path: "EmbedPDF/Snippets/Outline/FollowAnOutlineItem")

With the stage plugin installed, a page target moves the view and answers `.revealed`. Without it you
get `.destination`, and moving is up to you. Names such as `NextPage` are yours to act on, unless the actions
plugin is installed.

With the actions plugin installed, an item that has an action answers `.dispatched`, web addresses and
page targets included, and the plugin takes it from there (<doc:LinksAndActions>).

> Important: The address comes from the PDF, so check its scheme before you open it.

## Edit the outline

Every edit needs `doc.outline.modify`, which ``OutlineCapability/canEdit()`` asks about, and throws
``PDFError/Code/permissionDenied`` without it. A certified document can forbid outline edits whatever
your scope says. Each call is one undo step (<doc:UndoAndRedo>).

``OutlineCapability/create(_:options:)`` takes an ``OutlineItemInput``. `parent` and `position` say
where the item goes: `.start`, `.end`, or `.before(item:)` or `.after(item:)` a sibling. Two defaults
are worth knowing. Without a `title`, the item takes the selected text, or else "Untitled". Without a
`target`, it goes to where the main view is, and nowhere when there's no stage. Set `clearTarget` for
a heading that should go nowhere.

Pass `options: OutlineCreateOptions(select: true)` to select the new item and expand the ones above it, so
that you can open your rename field on it.

A `target` you write is a page (`.goto`), a web address (`.uri`) or one of the names `NextPage`,
`PrevPage`, `FirstPage` and `LastPage` (`.named`). The engine reads the other kinds and refuses to
write them, with ``PDFError/Code/invalidInput``. The same goes for a color that isn't `#rrggbb` and a
title past 32,767 characters.

``OutlineCapability/update(_:_:)`` takes an ``OutlineItemPatch``, which changes only what it sets: a
`nil` field keeps its value. To remove an item's target or color, name it in `clear`, as
`clear: [.target, .color]`. `open` holds only on an item with children, so set it after you've added
them.

``OutlineCapability/currentViewTarget()`` is the place the main view shows now, as a target. Write it to an item for
a "Point here" button. It's `nil` without the stage plugin.

``OutlineCapability/move(_:to:position:)`` moves items together, each with the items under it. An item
can't go under itself, be listed twice, or be listed together with one under it.

> Warning: ``OutlineCapability/delete(_:)`` takes everything under an item too. Undo brings it all
> back.

## Bookmarks to deleted pages

Deleting a page keeps the items that went to it. Their `target` reads `.unsupported` once the outline
has been read again, a moment after the deletion, so call ``OutlineCapability/refresh()`` before you
look for them. It goes back to the page if you undo the deletion. That's also what a target the engine can't
interpret reads as, so treat these as broken, not as proof of a deleted page:

```swift
let broken = try await outline.list().filter { $0.target == .unsupported }
```

## Follow changes

``OutlineCapability/events`` delivers `.changed(kind:items:origin:)` for each confirmed change, with a
`kind` of `created`, `updated`, `moved`, `deleted` or `restored`, the last for a deletion that was
undone. `.resynced(outline:)` means the whole outline was read, first or again. An edit of yours shows
in ``OutlineCapability/rows()`` before its event, and goes again if the engine refuses it.
