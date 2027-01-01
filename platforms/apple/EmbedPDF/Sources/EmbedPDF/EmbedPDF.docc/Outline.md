# Outline

Read a document's bookmarks as a tree, follow them, and add, change, move and delete them.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Outline/EditOutline")

``OutlineCapability`` needs `outline()` in the viewer's configuration.

## Read the outline

Opening a document doesn't read its outline. Call ``OutlineCapability/ensureLoaded()`` in each
view that needs it. The calls share a read in progress and skip a read that's already succeeded.
An `OutlineModel` calls it for you. Reading the outline and following a bookmark's
target directly need no document permission. If the actions plugin runs the bookmark's
action instead, the rules for that action apply.

Check ``OutlineCapability/status()`` and `isIncomplete()` before treating an empty list as final.
`.idle` means no read yet, `.loading` means it's in progress and `.ready` means you can use the
list. `.forbidden` means access was denied. After `.error`, call `ensureLoaded()` again to retry.

``OutlineCapability/list()`` returns each ``OutlineItem`` it could read, depth first.
To build a tree, start with ``OutlineCapability/children(of:)`` for `nil`, the top level.
Call it again for each item. ``OutlineCapability/item(_:)`` returns `nil` for a missing ref.

| Field | What it is |
|---|---|
| `itemRef` | its ``OutlineItemRef``, the same for as long as the item lives, wherever it moves |
| `parent` | the item it sits under, `nil` at the top level |
| `title` | its title, as written |
| `target` | where it goes, `nil` when absent or when a direct destination no longer resolves |
| `action` | its action, `nil` when it has none |
| `open` | whether the file says its children show at first, always `false` without children |
| `color` | `#rrggbb` or `nil`. Use your own text color for `nil`. |
| `bold`, `italic` | the title's style |

Use `target` to show where a bookmark goes. A destination stored directly in `/Dest` can
have a `nil` action. A target you create or replace here is stored as an action in `/A`, so you
get both `target` and `action`.

| Target | Where it goes |
|---|---|
| `.goto(destination:)` | a page of this document, also for an item that points at a named destination |
| `.uri(uri:)` | a web address |
| `.named(name:)` | a named action, such as `NextPage` |
| `.gotoRemote(file:)`, `.launch(path:)` | another file, or a program |
| `.javascript` | a script |
| `.unsupported` | a deleted page, or something the engine can't interpret |

A ``PageDestination`` has the page in each of its cases, so you can put a page number beside a title. There's no filter by a word
either, in the capability or in `OutlinePanel`, so match the titles yourself:

@Snippet(path: "EmbedPDF/Snippets/Outline/BookmarkPageNumbers")

A read stops at 50,000 items and 128 levels, and skips a loop in the outline. An entry that the file doesn't store as an object of its
own is left out, with everything under it. It then lists what it
got, and ``OutlineCapability/isIncomplete()`` answers `true`. Say so in your interface. You can still edit the items it did read.

## Show it as a list

### Check which branches are open

The first read expands items the file marks `open`. Ask ``OutlineCapability/isExpanded(_:)``
about any item by ref, even under a collapsed parent. It returns `false` for a leaf or a missing
item.

``OutlineCapability/rows()`` gives only the rows that show, each with its `depth`, whether it
`hasChildren` and whether it's `expanded`, which is what a list view draws. Items under a collapsed
one are left out. Change that with ``OutlineCapability/expand(_:)``,
``OutlineCapability/collapse(_:)``, ``OutlineCapability/toggle(_:)``,
``OutlineCapability/expandAll()`` and ``OutlineCapability/collapseAll()``, or open the way to one
item with ``OutlineCapability/reveal(_:)``.

Expanding changes the session's rows without changing the file. To set what the next reader sees when opening
the PDF, update `open` on the item.

### Select items

``OutlineCapability/currentItem()`` is the item for where the main view is reading, to highlight as
the reader scrolls: the last one, in page order, that goes to a place at or above the top of the view. It needs the stage plugin, and
is `nil` without it or before the first item.
``OutlineCapability/select(_:)`` and ``OutlineCapability/selectedItems()`` keep refs in selection
order and omit items that are gone. Pass `select([])` to clear the selection.

`EmbedPDFUI`'s `OutlinePanel` lists the items, opens and closes them, marks the current one and edits
them, over an `OutlineModel`. <doc:GettingStarted> adds one
to a reader. Leave its button out when ``OutlineCapability/list()`` is empty, the status is `.ready`,
`isIncomplete()` is `false` and ``OutlineCapability/canEdit()`` is `false`.

## Follow an item

> Important: The PDF supplies web addresses. Check the scheme and show the destination before
> opening one, including in your ``ViewerURIOpener``. Supply `askToOpen` to ask for confirmation.

``OutlineCapability/activate(_:)`` follows an item as a click does, and its ``LinkActivation`` says
what happened, or what's left for you:

@Snippet(path: "EmbedPDF/Snippets/Outline/FollowAnOutlineItem")

If the item has an action and you installed the actions plugin, activation returns `.dispatched`
even for a page or web address. That means the plugin took the action. It doesn't confirm that
the view moved (<doc:LinksAndActions>).

Otherwise the viewer follows the target. A target that names a missing page returns `.reported`
and the view stays put. A bookmark whose destination can no longer be read can have no target
at all. Activating it returns `.none`. A missing bookmark itself throws ``PDFError/Code/notFound``.
A valid page target moves the view with the stage plugin (`.revealed`). Without it you get
`.destination` and move the view yourself. Handle names such as `NextPage` in your app. If the viewer
queues a web address for your `ViewerURIOpener`, you get `.openedUri`. Don't open it again.

## Edit the outline

Every edit needs `doc.outline.modify`, which ``OutlineCapability/canEdit()`` asks about, and throws
``PDFError/Code/permissionDenied`` without it. A certified document can forbid outline edits whatever
your scope says. Each edit is one undo step (<doc:UndoAndRedo>).

``OutlineCapability/create(_:options:)`` takes an ``OutlineItemInput``. `parent` and `position` say
where the item goes. Use `.start` or `.end`, or name a sibling with `.before(item:)` or
`.after(item:)`. The default is last at the top level. A missing parent or sibling throws
``PDFError/Code/notFound``.

Set `bold: true, italic: true` together for a bold italic title. Without a `title`, the item
takes the selected text or else “Untitled”, in the viewer's language with the translation plugin
installed. Without a `target`, it goes to the current view, or nowhere if there's no stage or
the stage has no page yet. Set `clearTarget` for a heading that should go nowhere.

Pass `options: OutlineCreateOptions(select: true)` to select the new item and expand the ones above it, so
that you can open your rename field on it.

A `target` you write is a page (`.goto`), a web address (`.uri`) or one of the names `NextPage`,
`PrevPage`, `FirstPage` and `LastPage` (`.named`). The engine reads the other kinds and refuses to
write them, with ``PDFError/Code/invalidInput``. The same goes for a color that isn't `#rrggbb` and a
title past 32,767 UTF-16 code units.

``OutlineCapability/update(_:_:)`` takes an ``OutlineItemPatch``, which changes only what it sets: a
`nil` field keeps its value. To remove an item's target or color, name it in `clear`, as
`clear: [.target, .color]`. `open` holds only on an item with children, so set it after you've added
them. To rename a bookmark, set only `title`. This preserves even an action the viewer can't
interpret.

The PDF stores bookmarks in a tree under `/Outlines`. The engine writes the fields you change
and maintains the links between parents, children and siblings. For example, `/Count` of
`-3` marks a closed branch that would show three descendants if opened. An open branch has a
positive count, and a leaf has none.

``OutlineCapability/currentViewTarget()`` is the place the main view shows now, as a target. Write it to an item for
a "Point here" button. It's `nil` without the stage plugin.

``OutlineCapability/move(_:to:position:)`` moves items in the order you pass
them, each with its descendants. You can't put an item under itself or any descendant, use a
moving item as the neighbor, name an item twice or move a parent and its descendant together.
Each throws ``PDFError/Code/invalidInput``.

A create returns only the new item, and a move returns nothing. Read ``OutlineCapability/rows()`` or
``OutlineCapability/children(of:)`` again for the new order.

> Warning: ``OutlineCapability/delete(_:)`` deletes a bookmark and its descendants. Check
> `isIncomplete()` before offering deletion. With an incomplete outline you may be unable to
> show everything that would go.

Keep the bookmark with the viewer and document you read it from. Two PDFs can use the same
bookmark ref. Pause edits before showing the whole branch for confirmation and until deletion
finishes. If the reader switches documents, dismiss the confirmation. Checking the selected
ref alone won't detect a new child.

If the task is cancelled during deletion, refresh the outline and check its status before
retrying. The deletion may already have reached the document.

Undo restores the branch with its original refs while its parent still exists. If the preceding
sibling is no longer under that parent, the branch comes back first.

@Snippet(path: "EmbedPDF/Snippets/Outline/DeleteBookmark")

## Bookmarks to deleted pages

After deleting a page, call ``OutlineCapability/refresh()`` and check for `.ready`.
If `isIncomplete()` is true, the search covers only the items that loaded. Undoing the page
deletion restores the page.

```swift
let possibleBroken = try await outline.list().filter {
  $0.target == .unsupported || ($0.target == nil && $0.action == nil)
}
```

This also finds other unreadable targets and headings that deliberately go nowhere.
Ask the reader to review the results before changing them.

## Follow changes

Load the outline and check for `.ready` before relying on ``OutlineCapability/events``.
Changes before the first read, even your own, can go unreported. The stream delivers
`.changed(kind:items:origin:)` for each confirmed change, with a
`kind` of `created`, `updated`, `moved`, `deleted` or `restored`, the last for a deletion that was
undone. For a deletion, `items` has the deleted item first and then all that was under it. `.resynced(outline:)` means the whole outline was read, first or again. An edit of yours shows
in ``OutlineCapability/rows()`` before its event, and goes again if the engine refuses it.
