# Document structure

This page covers the parts of a document around its content: its pages, its outline, the files
attached to it, its Info metadata, and the undo history of your edits. Each is its own plugin
except the page list, which every viewer has.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

| Part | What a change needs |
|---|---|
| Pages | `doc.pages.assemble` to edit, `doc.download` to extract |
| Outline | `doc.outline.modify` |
| Attachments | `doc.attachments.modify` to add and remove, `doc.download` to download |
| Metadata | `doc.metadata.modify` |

Reading any of them needs only `doc.open`, except a file pinned to a page, which also needs
`doc.annotate.read`. Removing a pinned file takes the right to delete that annotation instead, such
as `doc.annotate.modify`. Each capability has `Can...Async` methods that ask, and a call without the
permission throws `permission-denied`. [Permissions](permissions.md) has the rest.

## Pages

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#pages)]

Each <xref:EmbedPDF.PageInfo> has the page's <xref:EmbedPDF.PageRef>, which survives page moves,
and its current `Index`. Sizes are unrotated, in PDF points. [Concepts](concepts.md#coordinates)
shows how to map them to the rotated page you display. The list loads no page content, so it's quick
for a long document too.

`GetPageAsync` gives one page by its ref and `GetPageAtAsync` by its position, `null` when there's
none. `GetPageIndexAsync` is a page's position now, or -1 once it's gone, and `GetPageRevisionAsync` is
a number that rises whenever the list changes.

The size is the visible part of the page, its crop box. The viewer's API doesn't have the other page
boxes, a page's `UserUnit`, its keyboard order, its name, or its label (the `iv` or `A-3` some PDFs
number their pages with), so show `Index + 1`. The [engine package](engine-reader.md) reads the
boxes, the user unit, the keyboard order and the labels. [Known gaps](known-gaps.md#pages) has the
rest.

## Edit pages

The `PageEdit` plugin rotates, moves, deletes, inserts, copies and extracts pages:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#page-edit)]

Every edit names pages by their refs, and a <xref:EmbedPDF.PageEditPlacement> names a neighbour
page or an end of the document, never an index, so an edit means the same thing whatever moved
before it. After an edit, read the page list again for the new order and the page count, and make a
new <xref:EmbedPDF.Models.ThumbnailModel>. The stage lays the pages out again by itself.

`PageEditTurn` also has `CounterClockwise` and `Half`. Turns add up: two calls with `Clockwise` make a
half turn, also when the second starts before the first has returned. Annotations, links and form
fields go with their page, and their coordinates in page space don't change.

This moves a page one place toward the front, where `pageEdit` is the capability. For the page your
user is on, take `page` from the stage's `GetCurrentPageAsync`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#move-one-place)]

A turn, a move, a delete, a blank page or a copy shows in the page list before the call returns, and
goes back if the engine refuses it. Pages from another PDF show only once they're in. An edit can be
canceled only before it starts, so read the list again after a cancel.

Several pages move as one block, in the order you name them. An empty list throws `invalid-input`,
and so does one that repeats a page, except in `DuplicateAsync`, or a move next to one of the pages
that move. A page the document doesn't have throws `not-found`. An edit that throws leaves the
document as it was and adds no undo step.

A deleted page takes its annotations with it. A form field on it stays in the form with its value,
but shows nowhere.

> [!WARNING]
> Deleting a page doesn't reliably remove its content from the file, even with `SaveMode.Rewrite`:
> the text and pictures stay when anything else in the file still refers to the page, such as a
> bookmark, a link, a form field or a tag, and a picture or drawing also when something else lists
> it. If nobody may read it again, share [pictures of the pages you
> keep](redaction.md#when-a-rewrite-isnt-enough).

> [!NOTE]
> Deleting every page throws and keeps them all.

A saved copy keeps the document's page labels, which the viewer can't show or change. A section of
labels stays with the page it starts at, or starts at the next one when that page is deleted. A page you
move or insert takes the numbering of the section it lands in, and one you put before every other page
joins the first section.

A page organizer can keep its selection in the plugin: `SelectAsync` replaces it, with an empty list to
clear it, and `GetSelectedAsync` reads it, in the order you gave and not in page order. It names the
same pages after a move, and a page that's deleted leaves it. No event says that it changed: read it
again on <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*>.

### Build a page organizer

This class holds what an organizer does with its pages. Your view draws `Pages` with the pictures of
`Thumbnails`, and calls the methods from its clicks, buttons, keys and drops. `pages` is the
document's <xref:EmbedPDF.PageEditCapability>. Create it and call it on the UI thread:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#page-organizer)]

`show` redraws the list. Each edit throws a <xref:EmbedPDF.PdfException> when it's refused, so catch
it where your button calls it. `at` counts the gaps between the pages, 0 being the one before the
first. When someone starts to drag a page that isn't selected, select it first, or the drop moves the
others.

| Key people expect | What to call |
|---|---|
| Left and Right, with Shift to extend | `ClickAsync` with the page beside the last one clicked |
| Mod+A | `SelectAsync` with every page |
| Alt with an arrow | `MoveAsync`, with the gap before the page before the first selected one, or after the page after the last |
| Delete | `DeleteAsync` |

### Insert and copy pages

Here `pageEdit` is the capability, `page` the <xref:EmbedPDF.PageRef> of a page, and `appendix` the
bytes of another PDF:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#insert-pages)]

Without a placement, inserted pages go at the end and copies go after the last page you name. Each
call returns the new pages' refs and the whole new list. To merge several files, insert them one
after the other. `InsertBlankAsync` takes 1 to 100 pages a call, 1 when you leave `Count` out,
and without a size they're as large as the page they go next to, before its rotation. An A4 page is
`new PdfSize(595, 842)`.

`DuplicateAsync` copies a page twice when you name it twice. A copy has the page as it is now, with the
edits you haven't saved, and so does an extract.

To insert after the page on screen and go to what came in:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#insert-here)]

When the other PDF is open in the same viewer, pass its page refs and its `DocumentInfo` to
<xref:EmbedPDF.PageEditCapability.InsertAsync*> instead of bytes. That needs `doc.download` too,
because the pages leave their document.

The pages bring their annotations and form fields. A field whose name is taken gets a number:
`email` comes in as `email_2`, with a value of its own, so filling one doesn't fill the other. In a
nested name the first part gets it, so `buyer.email` becomes `buyer_2.email`. The same goes for
copies. A script that came along still looks for the old name, and finds the open document's field.
The form plugin's own list follows a moment after the call returns, so read the
fields again on <xref:EmbedPDF.FormEvent.Resynced>.

The other PDF's outline and attached files don't come along. Two more things change on the way:

- A link from page to page keeps working only when it leads to its own page or to one copied earlier
  in the same call. So a table of contents at the front of a merged file leads nowhere, and no error
  says so. An inserted link to a named destination goes to the open document's place of that name, if
  it has one, and a duplicated one to the original's target. Web links still work.
- Every [layer](known-gaps.md) shows, also one the source hides, such as a draft note or a price
  list that's switched off. Look at the new pages before you pass the file on.

> [!WARNING]
> Inserting only some pages of a PDF can bring along [content of the pages you left
> out](#extract-pages), as an extract can.

> [!NOTE]
> The bytes of a PDF that needs a password to open can't be inserted: the call throws
> `permission-denied`. Open that PDF, unlock it, and insert its pages from the open document. One that
> opens without a password is inserted even when its own permissions forbid copying, so check that
> yourself if it matters to you.

### Extract pages

`ExtractAsync` returns a new PDF of the pages you name and leaves the open document as it was.
Splitting a document is a loop. Here `directory` is where the files go:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#split)]

For one file with several pages, pass them all, such as the ones from `GetSelectedAsync`.

The new file keeps the form fields and annotations of its pages. A field with boxes on several pages
keeps only the ones on yours. The file never has a password, even when
the source did. The outline, the attached files and all metadata but the title stay behind, and
`Creator` and `Producer` become `PDFium`. A link from page to page keeps working only when it leads to
its own page or to one you name earlier in the call, and a link to a named destination never does.

> [!WARNING]
> An extract can hold more than its pages show. Something a page you left out draws, such as a
> picture, is in it when one of its pages lists it too, shown there or not. When a button, a link or
> a signature refers to a field or an annotation on another page, that one is in the file as well,
> with its value. An extract also shows every layer, including text the source hides on one that's
> off. If people may see only their part, give them [pictures of their
> pages](rendering.md#save-a-picture) instead.

There's no call that flattens pages, painting annotations and form fields into them. For a copy
nobody can edit, [render the pages](rendering.md) to pictures.

## Outline

The outline is the document's bookmarks, a tree you read one level at a time:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#outline)]

`ListAsync` returns every item at once instead, a parent before its children. An
<xref:EmbedPDF.OutlineItem> has its `Title`, its `Parent`, its `Target`, and how to draw it: `Color`
as `#rrggbb`, `Bold` and `Italic`. A `Color` of `null` means your own text color. `Open` is whether the
file says to show its children at first, and always `false` for an item without any. Its `ItemRef` stays
the same wherever the item moves, so use it as the key in your list.

`Target` is where the item goes: a place, also when the place goes by a name in the file, or a web
address. An item stored in the file as an action has its `Action` as well, the tree that
[Actions](actions.md#run-or-replace-an-action) explains. That includes each target you write, so look
at `Target` to tell a place from an address.

`GetStatusAsync` tells an empty outline from one that's `Loading`, `Forbidden` or in `Error`, and
`RefreshAsync` reads it from the document again.
`IsIncompleteAsync` answers `true` when part of the outline couldn't be read, because it loops,
goes past 50,000 items or 128 levels, or has an entry that isn't an object of its own, which is left
out with everything under it. You can still change what was read.

> [!IMPORTANT]
> Reading an item whose target the engine can't follow throws `invalid-state`, and so does any list
> that contains one. Files nobody edited can have such a bookmark: one that runs JavaScript, submits
> or resets a form, hides a field, switches a layer, opens a PDF attached to this one, or plays
> sound or video, one whose destination has no page, one with a go-to action whose name the file
> doesn't define, and one with any other action the viewer doesn't know or that lacks a part, such
> as a web link without an address. Deleting a page makes one of each of its bookmarks, so point
> them elsewhere or remove them first. It's a defect in the .NET package. Catch it and show the
> outline as unavailable.

### Show it as a tree

`ListRowsAsync` gives the rows a list view shows, in order, each with its depth and whether it's
expanded. Items under a collapsed one are left out. Here `outline` is the loaded capability and
`clicked` the row whose arrow was pressed:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#outline-rows)]

Expanding a row here doesn't change the file. The rows start as the file's `Open` flags say, and
`ExpandAsync`, `CollapseAsync`, `ExpandAllAsync`, `CollapseAllAsync` and `RevealAsync`, which opens an
item's parents, move on from there. `IsExpandedAsync` answers for one item.

`GetCurrentItemAsync` is the bookmark for where the person is reading, and needs the
[stage](viewing.md). Going by page and then down the page, it's the last one that goes to a place at or
above the top of the view. The plugin also keeps a selection, with `SelectAsync` and `GetSelectedAsync`.
No call filters the outline: search the titles of `ListAsync` yourself, show the matches with their
parents, and call `RevealAsync` for the one picked.
<xref:EmbedPDF.Models.OutlineModel> has all of this ready to [bind](binding-models.md).

### Follow a bookmark

`ActivateAsync` follows a bookmark the way a click does. With the stage plugin installed, the view
goes to the bookmark's page and there's nothing left to do. Anything else comes back for your app.
Here `confirm` shows the address in a dialog of yours and answers whether to go on:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#outline-activate)]

| <xref:EmbedPDF.LinkActivation> | What happened |
|---|---|
| `Revealed` | The stage went there. |
| `Destination` | The item has a place to go, and there's no stage to go there. |
| `Uri` | A web address, not opened and not checked. |
| `OpenedUri` | A web address that went to [your viewer platform](opening-and-saving.md#save-through-your-own-dialog). Don't open it again. |
| `Named` | A command such as `NextPage` or `Print`, for your app to carry out. |
| `Reported` | A target the viewer doesn't follow: a script, another file, a program to launch, or a page that's gone. |
| `Dispatched` | The `Actions` plugin is installed and ran the item's action. Web addresses go to its handlers. |
| `None` | The item goes nowhere. |

[Open web links safely](actions.md#open-web-links-safely) explains the checks a web address needs.

### Change the outline

Here `outline` is the capability and `page` the <xref:EmbedPDF.PageRef> the new items go to:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#outline-edit)]

Leave `Target` out of a new item and it takes the current view when there's a stage, or no target
when there isn't. Set `ClearTarget` for an item that goes nowhere, such as a heading. A target you
write can be a place in the document, a web address, or `NextPage`, `PrevPage`, `FirstPage` or
`LastPage`. Without a `Title` the item is called "Untitled", or after the selected text. That word is in
the `I18n` plugin's language, under the key `outline.untitled`. A title longer than 32,767 characters is
refused.

`Position` is `Start`, `End`, `Before(item)` or `After(item)`, and `End` when you leave it out. Without a
`Parent` the item goes to the top level. For an Add button, pass
`new OutlineCreateOptions { Select = true }`: that selects the new item and unfolds its parents, ready to
rename. For a button that points a bookmark at the place on screen, set its `Target` to what
`GetCurrentViewTargetAsync` returns. `OutlinePatchKey.Target` in `Clear` leaves an item that goes
nowhere.

`Open` in a patch only counts for an item that has others under it, so create those first and then
update the parent. When the last of them goes, it's `false` again.

A move takes the items under each one along. Moving an item under itself throws `invalid-input`, and so
does naming an item twice, or together with one under it, or a neighbour that is moving too.
A parent or neighbour the outline doesn't have throws `not-found`.

A change shows in the lists at once and goes back if the engine refuses it. `CreateAsync` returns only
the new item and `MoveAsync` nothing, so read `ListRowsAsync` again for the order. When the list is
empty and `CanEditAsync` answers `false`, leave the outline's button out.

## Attachments

Here `directory` is a folder you write the attached files to:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#attachments)]

Loading reads the names and facts of the files and not their content, so it's quick with large files
too. The document's own files come first, in the order of the names they're filed under, and then the
ones pinned to pages, page by page. `GetStatusAsync` tells an empty list from one that's `Loading`,
`Forbidden` or in `Error`, and `RefreshAsync` reads the files again.

> [!IMPORTANT]
> An attachment's name comes from the document, so treat it like any input from outside: it can hold
> `../` or a drive letter. Don't open a downloaded file for the person without asking.

The example cleans each name before it writes anything:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#safe-file-name)]

`AttachmentContent.Name` has control characters and the marks that reverse text direction removed,
but not path separators. <xref:EmbedPDF.AttachedFile>'s own `Name` is raw. A name with a hidden
right-to-left mark can show `invoice.exe` as something harmless, so clean it with `SafeFileName`
before you display it.

An <xref:EmbedPDF.AttachedFile> also has a `MimeType`, `Description`, `SizeBytes`, `Md5`,
`CreatedAt` and `ModifiedAt`, each `null` when the file doesn't say. They're the document's claims,
not measurements. Its `Home` says where the file lives. `AttachmentHome.Document` is the document's
own list. `AttachmentHome.Page` is a file pinned to a page as an annotation, listed only when the
`Annotation` plugin is installed and the scope has `doc.annotate.read`. Nothing tells you one was
left out. `RevealAsync` selects that annotation and, with the stage plugin, scrolls to it. To make
one, see [Attach a file to a page](stamps.md#attach-a-file-to-a-page).

`Id` names a file within the list, for `GetAsync` and as the key of your rows. To find a file of the
document's own list again later, keep the key of the `AttachmentRef` in its `Home`. Don't look it up by
`Name`, which can differ from the key.

A panel can keep its selected rows in the plugin. `SelectAsync` replaces the selection, an empty list
clears it, and `GetSelectedAsync` returns the files in the order you gave them, without any that were
removed since. It isn't the page's selection: only `RevealAsync` selects the annotation.

`DownloadAsync` throws `invalid-input` for a file that unpacks to more than 256 MB, and for an entry
that names a file but holds no content.

### Add and remove files

Here `attachments` is the capability and `csv` the bytes to attach:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#attachments-edit)]

Every file needs a `Name`, or the call throws `invalid-input`. A name that's taken gets a number,
such as `data (2).csv`, so nothing is replaced. The `MimeType` is never guessed. The size, the MD5
checksum and the time are recorded for you.

Your additions and removals show in `ListAsync` at once. `IsPendingAsync` is `true` for a file you added
until the engine has stored it. Don't ask it about a removed file: the answer stays `true`.
<xref:EmbedPDF.Models.AttachmentModel> has `PendingIds` for a spinner.
When the list is empty and `CanAddAsync` answers `false`, leave the button for the panel out.

> [!WARNING]
> A removed file is still inside an incremental save. A save with `SaveMode.Rewrite` drops it,
> unless the PDF also lists it as an associated file, as PDF/A-3 and e-invoice files do. When it has
> to be gone, see [When a rewrite isn't enough](redaction.md#when-a-rewrite-isnt-enough).

## Metadata

The `Metadata` plugin reads and edits the document's Info dictionary: title, author, subject,
keywords and the rest of its entries.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#metadata)]

Nothing reads the fields until you ask, so a viewer that never shows them never pays for the
read. `UpdateAsync` returns once the change has reached the snapshot and the plugin's events. A
member you leave `null` in the <xref:EmbedPDF.MetadataPatch> keeps its value; to remove a field,
name it in the patch's `Clear`. A patch that sets and clears the same field throws `invalid-input`.
An empty string isn't a clear: the field stays in the file, empty, and reads back as `""`. When you
fill a patch from text boxes, turn an empty one into a `Clear`.

| Field | What it is |
|---|---|
| `Title`, `Author`, `Subject`, `Keywords` | Text. `Keywords` is one string, often separated by commas. |
| `Creator` | The app the document was made in. |
| `Producer` | The app that turned it into a PDF. |
| `CreatedAt`, `ModifiedAt` | ISO 8601 text, such as `2009-04-01T16:39:25-07:00`. The offset is missing when the file gives none. |
| `Trapped` | A print-shop setting: `True`, `False` or `Unknown`, which is also what you get when the file doesn't say. |

To add to a field, build on its value. This adds a keyword:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#add-keyword)]

`GetStatusAsync` is `Idle`, `Loading`, `Ready`, `Forbidden` or `Error`, for a loading text, and
`GetCustomStatusAsync` is the same for [your own fields](#your-own-fields).

A field the file doesn't set is `null`. The dates are strings, so parse one with
`DateTimeOffset.Parse` to compute with it. Pass `DateTimeStyles.AssumeUniversal`, or a date with no
offset is read in the machine's own time zone. Writing one drops its fractions of a second, and text
that isn't an ISO date and time throws.

Nothing updates `ModifiedAt` for you, neither an edit nor a save, so set it before you save if it
should be right.

A document with an XMP packet, a second copy of its metadata, has the fields you
change updated there too. A document without one doesn't get one. A field you set is added to a packet
that lacks it, since PDF/A wants both copies to match, and one you clear is taken out:

| Field | In the packet |
|---|---|
| `Title`, `Author`, `Subject` | `dc:title`, `dc:creator`, `dc:description` |
| `Keywords` | `pdf:Keywords`, and `dc:subject` when the packet has it |
| `Creator`, `Producer` | `xmp:CreatorTool`, `pdf:Producer` |
| `CreatedAt`, `ModifiedAt` | `xmp:CreateDate`, `xmp:ModifyDate` |
| `Trapped` | `pdf:Trapped` |

A field of your own changes there only when the packet already has it. Reads look at the Info dictionary
alone: a title that's only in the packet reads as `null`, and naming it in `Clear` still takes it out. A
packet that isn't well-formed XML is left alone, so the two copies can differ then.

`InsertAsync` and `DuplicateAsync` set `Producer` to `PDFium`, unless the document has no Info
dictionary at all: then it stays without one. No metadata event tells you, and
undoing the copy doesn't bring the old value back. Call `RefreshAsync` to read it again.

> [!WARNING]
> An incremental save keeps the old values in the file. To take a former author or title out of
> these fields for good, clear it and save with `SaveMode.Rewrite`. That doesn't make a file
> anonymous. The rest of the XMP packet stays as it is, also after a rewrite, and an editing history
> in it can still name people and apps. A packet that isn't well-formed keeps the old author too.

### Your own fields

Other entries, such as a contract number, have calls of their own. Here `metadata` is the
capability:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#custom-metadata)]

A key is 1 to 127 printable ASCII characters with no leading slash. A standard name such as `Title`
throws `invalid-input` here: set it with `UpdateAsync`. One bad key fails the whole call, which names it
and writes nothing. Otherwise the call returns all these fields as they are now. Other apps can show
them, as custom document properties, so put nothing private in one.

## Follow changes

Your own edits and an undo arrive as events. Nobody else's do, because [sync](sync.md) carries
annotations only. A file attached to a page is an annotation, so it does sync. It raises annotation
events, not attachment events, and one from another person can appear in the list. Page changes come
on the viewer's document events, and every other part has an `ObserveEvents` of its own. Here
`reloadPages` and `reloadOutline` read the lists again, and `stop` is a token you cancel when the
view goes away. The outline reports nothing until it's loaded, your own edits included, so call its
`EnsureLoadedAsync` once you follow it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#events)]

| Stream | Events |
|---|---|
| <xref:EmbedPDF.PdfViewer.ObserveDocumentEvents*> | `PagesChanged`, for every document in the viewer |
| <xref:EmbedPDF.OutlineCapability.ObserveEvents*> | `Changed` with a `Kind` of `created`, `updated`, `moved`, `deleted` or `restored`; `Resynced` |
| <xref:EmbedPDF.AttachmentCapability.ObserveEvents*> | `Changed` with a `Kind` of `created`, `deleted` or `restored`; `Resynced` |
| <xref:EmbedPDF.MetadataCapability.ObserveEvents*> | `Updated`, `CustomUpdated`, `Resynced`, `CustomResynced` |

`restored` is the undo of a delete. A `Resynced` event means the part was read from the document,
the first time or again.

`PagesChanged` has only the document's id, and comes for a turn, a move, a delete, an insert and an undo
alike. To know what changed, compare the new page list with the one you had. For a deletion, the
outline's `Items` name the deleted item first and then those under it, and the attachments' `Files` are
the files as they were. The metadata events hold the fields after the change, `Previous` when they were
loaded before it, and `ChangedKeys`, such as `title`.

## History

The `History` plugin records the document's changes so they can be undone and redone:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#history)]

A <xref:EmbedPDF.HistoryChangeLabel> names the change as a localization key and the values it
interpolates, not as display text, so you build the menu item's text in your own language.

`RedoAsync` works the same way, after `CanRedoAsync`. Its result arrives as
<xref:EmbedPDF.HistoryEvent.Undone> too, with `Redo` set to `true`. With nothing to undo, `UndoAsync`
does nothing and no event comes.

> [!TIP]
> For an undo button bound to your UI, <xref:EmbedPDF.Models.HistoryModel> follows the history and
> gives you `CanUndo` and `UndoTitle` to bind. See [Bind undo and
> redo](binding-models.md#bind-undo-and-redo).

### What an undo covers

Page, outline, attachment, annotation and form edits are recorded, and so is a change to a page's
measuring scale, but only what this viewer changed. Each call is one step, however many pages or
items it names, with three exceptions. A page turn, a page move or a bookmark update adds a step even
when it changes nothing, so leave such a call out. Each [redaction mark](redaction.md#review-the-marks) is a
step, and so is each page when you mark selected text or place a stamp on several pages. You can't
join several calls into one step, or make them succeed or fail together: when the third of five
fails, the first two stay.

Some changes can't be undone. Metadata edits and
[a button's picture](designing-forms.md) aren't recorded at all, so an undo after one takes back the
change before it, and neither is `AddValidationInfoAsync` on the signature capability. Applying
redactions, signing and [repairing a form](designing-forms.md) clear the
whole history, because what came before can't be put back. Edits after that are recorded as usual.

`UndoAsync` takes back the newest step and `RedoAsync` the last undone one. No call undoes an earlier
change by itself.

The undo of a delete brings back the same thing: a page under its ref with its annotations, a bookmark
under its ref in its old place, a file with its bytes, description and dates, an annotation with its
replies, its popup and its author. The undo of an insert or a copy removes those pages and the form
fields that came with them.

An undo puts back only what still is as the change left it. What someone changed since stays, and
`Skipped` counts the parts that were left alone, without saying which. It compares values, so a field
that was changed and set back counts as unchanged. What it leaves alone:

| The change | Stays as it is when |
|---|---|
| To an annotation or a field | It's gone. When only some of its values changed since, the others go back |
| A new annotation, field or bookmark | Someone changed it since, or replied to it |
| A deleted form field | Another field has its name by then, or a name above or under it, such as `buyer` for `buyer.email` |
| A file added or removed | Another file has its name by then |
| A new page | Someone annotated or turned it since, or it's the only page left |
| A page move | The page moved again, another page came directly before it, or the page it used to follow is gone. The others go back to follow the page they followed |
| A page turn | The page has another turn by now |
| A new stacking order | The annotation moved again |

`UndoFailed` has a `Reason`: `Unavailable` when the change can no longer be undone, and `Refused` when
the engine turned it down, as it does when the person has lost the permission the edit needs. A refused
step stays in the history.

The history belongs to the open document. It survives a save and ends with the close. It keeps 100
steps; change that with `UpdateSettingsAsync`, for every document in the viewer at once. The engine
keeps the last 4,096 changes, whatever limit you set. It also keeps at most 64 MB of what your changes replaced, and past that the oldest steps fail with
`Unavailable`. What an undo replaces counts too, so a run of large undos can stop after about half
of that: of twelve removed files of 5 MB, six came back. `ClearAsync` forgets every step.

Edits always apply to the document as it is now. No option makes one conditional on what the person
last saw, so in one viewer the last edit wins. Between [synced
copies](sync.md#exchange-changes-in-client-order), one person's whole version of an annotation wins,
and it may not be the last one made.
