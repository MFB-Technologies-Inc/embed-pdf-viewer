# Stamps

Place a picture or a PDF page on a document, and keep libraries of stamps to pick from.

There are two ways in. ``AnnotationDraftsCapability/placeStamp(_:at:targetWidth:)`` places bytes you have,
with the annotation plugin alone. ``StampCapability`` adds libraries: named stamps with previews, which the
user picks and you can keep between launches.

## Place an image or a PDF

Convert HEIC or WebP photos to PNG or JPEG first. Turn the pixels upright before encoding.
Placement ignores EXIF orientation. For a picture wider or taller than 14,400 pixels, the
underlying drawing scales proportionally to fit 14,400 points per side. The box you place
can have a different size.

`placeStamp` and both library `place` calls work before the page turns. For an upright stamp,
pass `rotation` in clockwise degrees. Use 0 for an unturned page and 360 minus the page turn
otherwise. A page turned 90 degrees needs 270. Batch pages with the same turn together.

@Snippet(path: "EmbedPDF/Snippets/Stamps/PlaceAnImageStamp")

The bytes are a PNG, a JPEG or a one-page PDF. Anything else throws `invalid-input`, a PDF of several
pages included. The bytes themselves decide which it is, not the `mimeType` you pass. A PNG keeps its transparency, a JPEG
is stored as it is, and a PDF page keeps its drawings and pictures. Without `targetWidth` a PNG or JPEG takes the
picture's own size, one point for each pixel, made smaller where the page has no room, so pass one for a photo. A PDF
always gets a square box, `targetWidth` wide or else 150 points, with the page drawn whole in the middle. Set `box`
afterwards to give it the page's shape, or place it from a library, below, which keeps that shape by itself.
The stamp is kept inside the page's edges, and `rotation` in the ``AnnotationStampPlacement`` turns it, in degrees
clockwise. Annotations and form fields on the PDF's page don't come along.

| On the stamp | What it is |
|---|---|
| `box` | the box before any turn, in points. `rect` on ``AnnotationInfo`` is the box around the turned stamp |
| `rotation` | degrees clockwise. `.null` removes its turn relative to the page |
| `fit` | how the picture fills the box: `.contain` keeps it whole, `.cover` fills the box and crops, `.fill` stretches |
| `opacity` | 0 to 1, initially 1, for the picture as a whole: parts of it that overlap don't show through each other |
| `name` | the name saved in the PDF, such as `Approved`. An empty string throws `invalid-input` |

A placed stamp has the fit `.contain`. It keeps its fit and its whole picture, so a new `box` is filled the same way, and
going from `.cover` back to `.contain` shows all of it again. A stamp from another app reads `nil` for `fit`: a new `box`
stretches its picture until you set one. It keeps the opacity it was saved with until you set another.

To change a placed stamp's opacity without supplying its picture again, pass
`StampAnnotationPatch(opacity: 0.5)` to `update(_:_:)`. The stamp keeps its drawing.

A stamp turned in Acrobat reads its `box` and `rotation` here, and one you turn opens turned there.

To let the user choose where it goes, arm it with ``AnnotationDraftsCapability/armStamp(_:targetWidth:)``.
Arming checks the format. A multipage or unreadable PDF may arm but fail when you tap.
Watch for `.writeFailed` on the annotation events when the engine refuses a write. A tool that
can't read its source may stop before any write. Check the page before reporting success.

Tap an empty spot. A tap on a selectable annotation, even an earlier stamp, selects it instead.
You can keep placing stamps until you call ``AnnotationDraftsCapability/disarmStamp()`` or another tool
becomes active. `disarmStamp()` returns to the previous tool, or the default if that tool is gone.
Another tool the user picks stays active.
``AnnotationDraftsCapability/hasArmedStamp()`` says whether one is armed, to show a stamp button as on.
With nothing armed, the stamp tool asks your file picker; see <doc:AnnotationTools>.

You can't create a stamp with a draft and `create(_:on:)`, because it needs its picture. Nor can you
replace its picture in place. Place a new stamp in the same `box` and verify it before deleting
the old one. Keep the original bytes if you need them. No call gives them back.

A page of an open document works too:

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampFromAPage")

``AnnotationCapability/duplicate(_:options:)`` copies a stamp, onto another page too, and that works for a
stamp from another app, as long as the file holds the stamp's picture. A PDF can name a standard stamp without one, and
then the copy throws ``PDFError/Code/invalidInput``.

Stamps with the same picture share one drawing in the file, copies or not, so a logo on 100 pages is stored
once. Changing or deleting one leaves the others as they are. In one copy operation, a shared
stamp drawing counts once toward the default 50 MiB total for resources. An attached file counts
for each copy. The default per-resource limit is also 50 MiB.

> Note: `placeStamp` refuses a PDF whose page takes its size from the page tree, with "the appearance PDF could not be
> opened". So do a signature's mark and a push button's image. An armed stamp, or a tool with the PDF as its `source`,
> places nothing then, and no call throws. Core Graphics writes such a PDF unless you give the box to
> `beginPDFPage(_:)`, as the bytes of a `CGRect` under `kCGPDFContextMediaBox`.
> ``StampCapability/createAsset(_:)`` takes both sorts: place the stamp from the library, or pass what
> ``StampCapability/assetBytes(_:)`` returns to the others.

## Libraries

A library is a PDF with one stamp, called an asset, on each page. An asset's `name` is what it is, and no patch changes it: a stamp placed
from it carries it as its own `name`, so you can find the placed ones by it. The `label` is what a picker shows, and can
change. One you create without a name gets one in the form Acrobat gives its custom stamps. Install the plugin with
`stamp(StampConfig())` and get ``StampCapability`` from ``PDFViewer/stamps()``. Libraries belong to the viewer,
not to a document, so every open document can use them.

### Keep libraries between launches

Choose a protected folder, especially for signatures. ``FileStampLibraryStore`` writes one PDF
per library atomically and adds no encryption.

> Important: Keep user stamps in their own libraries. Changes to a bundled library excluded
> from persistence disappear at the next launch.

Give each stamp folder one owner in your app. Restore it into one viewer and let only that viewer
save changes to it. Two viewers can restore the same library and overwrite each other's edits. If
you need separate editable libraries, give each viewer its own folder and its own preference key.
Keep the folder under the same ownership during Retry.

1. With the file store, read the ids from `store.list()` before accepting edits and call
   ``StampCapability/restore(from:)`` once. Keep the folder unchanged during both reads.
2. `restore(from:)` throws if the store can't list or read its files. It skips individual PDFs
   it can't import and returns the successful ids in order. Compare that list with the stored ids.
   Another PDF can supply a skipped file's id, so comparing sets can miss a conflict.
   If your own store lists files in no fixed order, import each record separately instead of
   calling `restore`. Compare each imported id with its key.
3. If a read or import fails or the ids differ, leave saving off. Preserve the files for recovery
   and tell the user some stamps may be missing and new ones won't be saved. You can still
   offer bundled stamps.

After a successful restore, choose how to save. The first example exports a library, writes
it to the same store and checks the saved bytes. Pause edits to that library throughout the
save. If the save fails, keep the viewer open and offer Retry or Save a Copy. Don't discard
the only copy.

Start one viewer with `interaction`, `annotation` and `stamp(StampConfig())`. Call `prepareLibrary`
once before accepting edits. `needsRecovery` means the stored libraries didn't restore as expected.
Leave saving off and preserve the files. `choosePaidStamp` means the libraries restored but the
saved choice is missing or invalid. Ask the user to choose a stamp and save its id under
`paidStamp`. Labels can repeat.

The next three examples belong in one Swift file. Import `EmbedPDF` and `Foundation`. The placement
example below uses the same error type and the id that `prepareLibrary` returns.

@Snippet(path: "EmbedPDF/Snippets/Stamps/BuildAStampLibrary", slice: "restore")

For an empty store, create both stamps and keep their library open until the save succeeds.

@Snippet(path: "EmbedPDF/Snippets/Stamps/BuildAStampLibrary", slice: "create")

Catch `SaveFailure` and show its `cause`. Keep `pending` and the viewer alive. For Retry, start a
fresh task and call `try await pending.save()`. Keep the same `pending` if that call throws. Don't
create another library or rerun restore. If Retry still fails, offer to export the library to a file
the user chooses.

@Snippet(path: "EmbedPDF/Snippets/Stamps/BuildAStampLibrary", slice: "save")

### Save changes automatically

For automatic saves, call ``StampCapability/persist(to:except:)`` with bundled ids in `except`.
Don't run both save strategies against the same files at once. The `AppStamps` example
restores the store, imports bundled stamps and enables saving only if the stored ids match.

@Snippet(path: "EmbedPDF/Snippets/Stamps/ShipYourStamps", slice: "automatic")

Report errors inside `put` and `delete` before rethrowing, as `ReportingStore` does. The plugin
drops a failed write without notifying your app. Export can fail before either call reaches
your store. Keep your own record of which versions still need saving.

@Snippet(path: "EmbedPDF/Snippets/Stamps/ShipYourStamps", slice: "reporting")

Persistence listens for future changes and combines pending changes to one library into a
single write. Keep the registration to stop new requests with `unregister()`.
It doesn't wait for work already queued. Keep the viewer alive while you need
those writes.

In your own ``StampLibraryStore``, `list()` returns `StoredStampLibrary` values with an `id` and
PDF `bytes`. `put(id:bytes:)` replaces one PDF and `delete(id:)` removes it. The engine waits
for each call on its thread. Write locally and upload separately. For tests, implement the
protocol with a synchronized dictionary. Swift ships no in-memory store.

### Import and export libraries

``StampCapability/importLibrary(_:options:)`` takes any PDF that opens without a password. One made as a stamp library keeps its names, and
in any other PDF each page becomes a stamp called `Stamp1`, `Stamp2` and so on. ``StampCapability/canImport()`` is
always `true` with the engine this package ships. ``StampImportOptions`` changes what the file says:

| Option | What it sets |
|---|---|
| `id` | the library's id, in place of the file's |
| `libraryKind` | the library's kind, in place of the file's (see Kinds of library, below) |
| `kind` | the ``StampAssetKind`` of every stamp in it |
| `categories` | the library's categories |
| `name` | the library's name, only when the PDF has no title |

If an imported id is taken, the library gets a new one. Importing a library you also persist
makes copies at every launch. Check the id returned by `importLibrary`. Annotations on a page show in the preview but not on the placed stamp,
unless the page also has form fields that are filled in as it's placed (see the dynamic stamps below).
``StampCapability/exportLibrary(_:)`` returns the complete library as PDF bytes. Save them as a
`.pdf` file to share the library, including its title, stamp identifiers and labels.

### Make a library outside the app

A stamp library follows Acrobat's PDF conventions. You can import Acrobat's stamp files.
The document's title is the library's name, and each page is one stamp, as large as the page. List the pages in the PDF's
page names (`/Names /Pages` in the catalog) as `identifier=label`, such as `Approved=Goedgekeurd`. A placed stamp gets the
identifier as its `name`. Its comment uses `StampAddAssetInput.subject` if supplied, otherwise
the label. An empty identifier, or one used twice, makes the import throw
``PDFError/Code/invalidInput``.

### Ship a library with the app

Bundle the PDF and import it at launch under a stable id. Make it read-only in your UI,
including as a destination for new or moved stamps. If an earlier version saved it, check for
user changes after restore. Preserve those in a separate library and verify the saved copy first.
Once it's safe to replace the old library, call `deleteLibrary(_:)` before importing under the
same id. When persistence excludes that id, removing the in-memory copy leaves the old file in the
store. Migrate that file separately. This example keeps a conflicting library for review.
Reserve the returned ids too so automatic saves leave those libraries alone.

@Snippet(path: "EmbedPDF/Snippets/Stamps/ShipYourStamps", slice: "bundled")

### Rename, copy, move and delete

Ask before deleting a library. It removes every asset at once, without undo. Stamps already on
pages stay put. Create a library with its first asset and remove the library with its last.
An empty library can come back from export or storage with one blank stamp named `Stamp1`.

Before moving or removing an armed stamp, stop placement and new arming requests. Wait for
pending arms and disarms across all documents. Call `disarm(in:)` in each affected document
and check that `hasArmedStamp()` on its annotation drafts is false. Removing an asset can
leave its picture in the annotation tool. Use `changeLibrary` below to keep input paused.

> Important: `moveAsset` removes the original once the copy exists in memory. The libraries
> save separately. If only the source saves, you can lose the stamp at the next launch.

To keep the stamp and its name, pause edits to both libraries and copy it first.

1. Read `assetBytes(_:)` and pass the bytes as `source` to `createAsset(_:)` in the destination.
   Copy `name`, `label`, `kind`, `subject` and `categories`. The name must be nonempty, unique
   in that library and free of `=`. A conflict throws `invalid-input`.
2. Verify the new asset and save the destination library. Check the stored PDF against the
   export that contains the copy. With automatic persistence, wait for your store to confirm
   that version. If you can't confirm it, keep the original.
3. Check that the original hasn't changed. Delete it and save the source library. If it was the last
   stamp, delete the empty library and verify removal from the store instead. Keep a backup until
   you've checked both stored results. After an error or cancellation, inspect both libraries before
   retrying.

Use disposable libraries for this example. It moves a stamp without confirming a save.

@Snippet(path: "EmbedPDF/Snippets/Stamps/ManageLibraries")

A patch changes only what you set. Categories, on a library or an asset, and an asset's subject change the same way, and
`clearSubject` takes the subject away. ``StampCapability/library(_:)`` reads one library, and a ``StampAssetFilter`` with a
`libraryId` or a `category` narrows ``StampCapability/assets(_:)``. An asset's ID carries its library, so a moved asset gets
a new one. Replace any you stored. Like `duplicateAsset`, `moveAsset` generates a new `name`,
so code that looks for `Approved` no longer finds it.

For an unknown id, `deleteAsset(_:)` and `deleteLibrary(_:)` do nothing. `asset(_:)`,
`assetBytes(_:)` and `library(_:)` return `nil`. Updating a missing asset throws `not-found`.

### Kinds of library

A library has a `kind`: `stamps` by default, `signatures`, or a name of your own such as `review`.
Pass `StampCreateLibraryOptions(kind: "review")` at creation, as in the library example.
``StampCapability/libraries(kinds:)`` lists only the ones you name. Each asset also has a
``StampAssetKind``, `.stamp`, `.signature` or `.initials`. Saved signatures live here too, so filter by
kind in a stamp picker; <doc:Signatures> uses the others.

### Draw or type a stamp

``StampCapability/createAsset(_:)`` takes PNG, JPEG or PDF bytes in `source`, or a ``StampMark``:

| ``StampMark`` | What it makes |
|---|---|
| `.ink(strokes:color:strokeWidth:)` | a drawing, from points with y down |
| `.text(text:fontFamily:color:fontSize:)` | a line of text |
| `.image(bytes:)` | a picture |
| `.pdf(bytes:pageIndex:)` | one page of a PDF. Count from 0. Omitting `pageIndex` for a multipage PDF throws `invalid-input` |

Without a `libraryId`, `createAsset` makes a library named after the label, which defaults to the
asset name. Drawings and text are vectors, sharp at any size.
Colors are `#rrggbb`. `fontFamily` takes only the standard PDF fonts, such as `helvetica` or
`times-italic`; any other name throws `invalid-input`. For a handwriting font, draw the text yourself with
Core Text and pass the image or PDF.

### Make a stamp from annotations

``StampCapability/createAsset(from:in:on:input:)`` turns annotations on one page into a stamp as they look.
It needs the `doc.download` permission, which ``StampCapability/canCreateFromAnnotations(in:)`` checks. It's
also how you get the drawing of a stamp that's already placed, if the file holds one: make an asset from it, then read
``StampCapability/assetBytes(_:)``, a one-page PDF. That's the stamp as it looks, with its fit, turn and opacity.
The export puts the selected appearances, including any pictures, into the contents of a new
one-page PDF. It leaves the original annotations in place. You can't edit the individual
annotations inside the resulting stamp.

Use a fresh selection. If you select in code, clear and check it first as in <doc:AnnotationTools>.
This makes one stamp from the selected annotations.

```swift
let selected = try await annotations.selected()
guard let page = selected.first?.page, selected.allSatisfy({ $0.page == page }) else { return }
_ = try await stamps.createAsset(
  from: selected.map(\.annotationRef), in: document, on: page,
  input: StampAddAssetInput(libraryId: library, label: "My stamp"))
```

It's all or nothing. One annotation that's hidden, on another page or without a drawing makes the call throw
``PDFError/Code/invalidInput``. The new stamp is as large as the box around them all.

## Show a picker

`assets(_:)` lists assets in picker order, by library and then in the library's own order.

Create `StampActions(viewer: session.viewer)` once for each viewer. Keep it outside the picker. Pass
only documents belonging to that viewer to its library operations.

Keep it across view changes. Pass it to every picker and use it for every arm, disarm and library
switch. Disable page taps and placement shortcuts while `actions.busy` is true. Wait for pending work
before closing a document. The controller increments `revision` after each action so an old button
can't arm a replacement picture.
The extensions under Standard stamps add the library operations.

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampPicker", slice: "perform")

Give the reader and its stamp controls a new identity for each session. Use
`ObjectIdentifier(session.reader)`. Two viewers can give their documents the same id. The picker
reads the armed stamp, listens for changes and clears its previews on reload. It ignores taps until
it has read the current list.

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampPicker", slice: "picker")

The cached preview is 256 pixels wide, which `previewWidth` in ``StampConfig`` changes.
``StampCapability/renderAssetPreview(_:width:)`` draws a sharper one.

For the reader, install the plugin with `PDFReaderModel(configure: { $0.stamp(StampConfig()) })`.

An asset id is `libraryId:name`. If you own the library id and know the name, pass
`"house-stamps:Approved"` directly to `arm(_:in:targetWidth:)`. This button looks up
that asset first and requests a width of 120 points.

Show the button only after verifying that `house-stamps` is your bundled library. The button
checks the asset kind too. Capture the revision when you build it.

```swift
let revision = actions.revision
PDFReaderView(model: model)
  .allowsHitTesting(!actions.busy)
  .disabled(actions.busy)
  .safeAreaInset(edge: .bottom) {
    HStack {
      StampPickerView(actions: actions, session: session)
      ApprovedButton(
        session: session, revision: revision, busy: actions.busy
      ) { asset, arm, width in
        actions.perform(
          asset, in: session, revision: revision,
          arm: arm, width: width)
      }
    }
  }
  .id(ObjectIdentifier(session.reader))
```

@Snippet(path: "EmbedPDF/Snippets/Stamps/ApprovedButton", slice: "button")

## Place from code

``StampCapability/place(_:in:on:center:targetWidth:rotation:)`` puts an asset on a page.
``StampCapability/place(_:in:onPages:center:targetWidth:rotation:)`` puts it on the pages you list, or on
every page for `nil`, and answers which were applied, skipped and failed instead of throwing for one page.
A page missing at the initial check throws `not-found` before placement starts.
Inspect `applied`, `skipped` and `failed`. If cancellation stops the batch, you get
`operationCancelled` instead of a result. Completed placements stay. Refresh the annotations
and check which pages still need a stamp before retrying.
Without a `targetWidth` it takes the asset's own size, and it stays inside the page. Nothing is selected: pass the refs to
``AnnotationSelectionCapability/select(_:adding:)`` if the user should go on with them.
Each page is its own undo step: <doc:UndoAndRedo>.

Pass the id from `prepareLibrary` to stamp every page with the Paid stamp.

@Snippet(path: "EmbedPDF/Snippets/Stamps/BuildAStampLibrary", slice: "place")

## Standard stamps

The Swift package ships no stamps. The npm package `@embedpdf/default-stamps` holds a standard set
(Approved, Draft, Confidential and others) as plain PDFs, one for each of eight languages: `de`, `en`, `es`,
`fr`, `ja`, `nl`, `sv` and `zh-CN`. Copy the `stamps.pdf` of the languages you need into your app, choose
one by the user's locale, and import it. The names are the same in every language and only the labels differ, so a button
that looks for `Approved` works with each. If the files are called `Stamps-de.pdf`, `Stamps-en.pdf` and so on, this picks
one:

```swift
let shipped = ["de", "en", "es", "fr", "ja", "nl", "sv", "zh-CN"]
let language = Bundle.preferredLocalizations(from: shipped, forPreferences: Locale.preferredLanguages).first ?? "en"
let url = Bundle.main.url(forResource: "Stamps-\(language)", withExtension: "pdf")
```

To switch languages, load the replacement bytes first. Stop accepting placement and arming
requests. Wait for every pending arm or disarm, including requests from other buttons and
documents. Pass every affected document to `changeLibrary`. It disarms each one and checks
the annotation drafts before changing the library.

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampPicker", slice: "change")

Replace only an unchanged bundled library. Keep the original bytes. Delete the library and
import its replacement under the same id. Importing first assigns another id. Check the returned
id, clear cached previews and reload the picker before accepting taps again. After an error or
cancellation, inspect the library. If import failed, offer Retry or reload the original bytes.

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampPicker", slice: "replace")

## Dynamic stamps

A stamp page can carry form fields that a script fills in, such as the user's name and today's date. That
happens as it's armed, or placed from code, when the actions plugin runs with JavaScript on; see <doc:LinksAndActions>. Without
it, or with `StampConfig(dynamic: false)`, nothing is filled in and the placed stamp loses its fields, with any
text drawn in them. The preview still shows that text, so draw what must always appear on the page itself.

The user's name is the `displayName` of the ``SyncIdentity`` the viewer was built with, or the `userId` without one. With no
identity it stays empty. The stamp in the library never changes, only the one that's placed.

One arming fills the fields once. Every stamp placed with it shows the same time, so arm again for a new one.

## Follow changes

``StampCapability/events`` delivers `.libraryChanged` for any change to a library, a finer event for each
library and asset created, updated or deleted, and `.armChanged` when a stamp is armed or dropped. `.libraryChanged` has the
library's id and a reason: `.created`, `.imported`, `.updated`, `.deleted`, `.assetCreated`, `.assetUpdated` or
`.assetDeleted`.

Library events carry the library id. Asset events carry both ids. Creation and update can
include the corresponding library or asset. It may already be gone, so handle `nil`.
Deletion carries only ids. Match `.armChanged` to the document whose picker you're showing.

## Permissions

Placing needs the permission to create annotations, which ``StampCapability/canPlace(in:)`` checks. Changing or
deleting a placed stamp follows the annotation rules in <doc:Permissions>. The libraries themselves have
no permissions.
