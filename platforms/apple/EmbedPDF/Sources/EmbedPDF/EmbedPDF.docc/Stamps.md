# Stamps

Place a picture or a PDF page on a document, and keep libraries of stamps to pick from.

There are two ways in. ``AnnotationDraftsCapability/placeStamp(_:at:targetWidth:)`` places bytes you have,
with the annotation plugin alone. ``StampCapability`` adds libraries: named stamps with previews, which the
user picks and you can keep between launches.

## Place an image or a PDF

@Snippet(path: "EmbedPDF/Snippets/Stamps/PlaceAnImageStamp")

The bytes are a PNG, a JPEG or a one-page PDF. Anything else throws `invalid-input`, a PDF of several
pages included. The bytes themselves decide which it is, not the `mimeType` you pass. A PNG keeps its transparency, a JPEG
is stored as it is, and a PDF page stays a vector drawing, sharp at any zoom. Without `targetWidth` a PNG or JPEG takes the
picture's own size, one point for each pixel, made smaller where the page has no room, so pass one for a photo. A PDF
always gets a square box, `targetWidth` wide or else 150 points, with the page drawn whole in the middle. Set `box`
afterwards to give it the page's shape, or place it from a library, below, which keeps that shape by itself.
The stamp is kept inside the page's edges, and `rotation` in the ``AnnotationStampPlacement`` turns it, in degrees
clockwise. Annotations and form fields on the PDF's page don't come along.

| On the stamp | What it is |
|---|---|
| `box` | the box before any turn, in points. `rect` on ``AnnotationInfo`` is the box around the turned stamp |
| `rotation` | degrees clockwise. `.null` puts it upright |
| `fit` | how the picture fills the box: `.contain` keeps it whole, `.cover` fills the box and crops, `.fill` stretches |
| `opacity` | 0 to 1, for the picture as a whole: parts of it that overlap don't show through each other |
| `name` | the name saved in the PDF, such as `Approved` |

A placed stamp has the fit `.contain`. It keeps its fit and its whole picture, so a new `box` is filled the same way, and
going from `.cover` back to `.contain` shows all of it again. A stamp from another app reads `nil` for `fit`: a new `box`
stretches its picture until you set one. It keeps the opacity it was saved with until you set another.

A stamp turned in Acrobat reads its `box` and `rotation` here, and one you turn opens turned there.

To let the user choose where it goes, arm it with ``AnnotationDraftsCapability/armStamp(_:targetWidth:)``.
Each tap then places one, until you call ``AnnotationDraftsCapability/disarmStamp()`` or another tool
becomes active. `disarmStamp()` goes back to the tool that was active before. Another tool the user picks stays active.
``AnnotationDraftsCapability/hasArmedStamp()`` says whether one is armed, to show a stamp button as on.
With nothing armed, the stamp tool asks your file picker; see <doc:AnnotationTools>.

You can't create a stamp with a draft and `create(_:on:)`, because it needs its picture. Nor can you
replace the picture of a stamp that's placed: delete it and place another in its `box`. No call gives the original
picture back either, so keep the bytes you placed if you may need them.

A page of an open document works too:

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampFromAPage")

``AnnotationCapability/duplicate(_:options:)`` copies a stamp, onto another page too, and that works for a
stamp from another app, as long as the file holds the stamp's picture. A PDF can name a standard stamp without one, and
then the copy throws ``PDFError/Code/invalidInput``.

Stamps with the same picture share one drawing in the file, copies or not, so a logo on 100 pages is stored
once. Changing or deleting one leaves the others as they are.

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

@Snippet(path: "EmbedPDF/Snippets/Stamps/BuildAStampLibrary")

``StampCapability/persist(to:except:)`` writes each change to a ``StampLibraryStore``, and
``StampCapability/restore(from:)`` reads them back at launch. ``FileStampLibraryStore`` keeps a file per
library in a folder. Implement the protocol yourself to keep them elsewhere. A burst of changes is written once for each
library, so your store needs no delay of its own. Persist after the restore,
and list in `except` a library you ship with the app, so it isn't stored twice.

A stored file that isn't a usable library is skipped, but `restore` throws when the store can't list its libraries,
such as when the folder or one of its files can't be read. Catch that on its own, so the stamps you ship still load. Don't persist to that store until a restore succeeds, and don't take the failure for an empty
store: a library made again with the same `id` would replace the stored one. Tell the user their own stamps are missing, and
that new ones won't be kept.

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

An imported id that's
taken gets a new one, so importing the same file at every launch makes copies of a library you also persist. List
its id in `except` to avoid that. Annotations on a page show in the preview but not on the placed stamp,
unless the page also has form fields that are filled in as it's placed (see the dynamic stamps below).
``StampCapability/exportLibrary(_:)`` gives the PDF back.

### Make a library outside the app

A stamp library is a plain PDF that follows Acrobat's rules, so Acrobat's own stamp files import as they are, and so does
what you export here. The document's title is the library's name, and each page is one stamp, as large as the page. List the pages in the PDF's
page names (`/Names /Pages` in the catalog) as `identifier=label`, such as `Approved=Goedgekeurd`. A placed stamp gets the
identifier as its `name` and the label as its subject. An empty identifier, or one used twice, makes the import throw
``PDFError/Code/invalidInput``.

### Ship a library with the app

Put the PDF in your app's bundle and import it at every launch under an id of your own. Name that id in `except`, and leave
Rename and Delete out for it, because the next launch brings it back:

@Snippet(path: "EmbedPDF/Snippets/Stamps/ShipYourStamps")

### Rename, copy, move and delete

@Snippet(path: "EmbedPDF/Snippets/Stamps/ManageLibraries")

A patch changes only what you set. Categories, on a library or an asset, and an asset's subject change the same way, and
`clearSubject` takes the subject away. ``StampCapability/library(_:)`` reads one library, and a ``StampAssetFilter`` with a
`libraryId` or a `category` narrows ``StampCapability/assets(_:)``. An asset's ID carries its library, so a moved asset gets
a new one: replace any you stored. It also gets a new generated `name`, as a duplicate does, so code that looks for
`Approved` no longer finds it. Deleting a library deletes every stamp in it, at once and with no undo, so ask first.
Stamps already placed on a page stay as they are.

### Kinds of library

A library has a `kind`: `stamps` by default, `signatures`, or a name of your own such as `review`.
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
| `.pdf(bytes:pageIndex:)` | one page of a PDF |

Drawings and text are vectors, sharp at any size.
Colors are `#rrggbb`. `fontFamily` takes only the standard PDF fonts, such as `helvetica` or
`times-italic`; any other name throws `invalid-input`. For a handwriting font, draw the text yourself with
Core Text and pass the image or PDF.

### Make a stamp from annotations

``StampCapability/createAsset(from:in:on:input:)`` turns annotations on one page into a stamp as they look.
It needs the `doc.download` permission, which ``StampCapability/canCreateFromAnnotations(in:)`` checks. It's
also how you get the drawing of a stamp that's already placed, if the file holds one: make an asset from it, then read
``StampCapability/assetBytes(_:)``, a one-page PDF. That's the stamp as it looks, with its fit, turn and opacity. Without a
`libraryId` in the input, each call makes a new
library for its asset.

This makes one from what the user selected:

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

@Snippet(path: "EmbedPDF/Snippets/Stamps/StampPicker")

The cached preview is 256 pixels wide, which `previewWidth` in ``StampConfig`` changes.
``StampCapability/renderAssetPreview(_:width:)`` draws a sharper one.

For the reader, install the plugin with `PDFReaderModel(configure: { $0.stamp(StampConfig()) })`.

A fixed button for one stamp finds it by its name:

@Snippet(path: "EmbedPDF/Snippets/Stamps/ApprovedButton")

## Place from code

``StampCapability/place(_:in:on:center:targetWidth:rotation:)`` puts an asset on a page.
``StampCapability/place(_:in:onPages:center:targetWidth:rotation:)`` puts it on the pages you list, or on
every page for `nil`, and answers which were applied, skipped and failed instead of throwing for one page.
A page that isn't in the document throws `not-found`, and nothing is placed.
Without a `targetWidth` it takes the asset's own size, and it stays inside the page. Nothing is selected: pass the refs to
``AnnotationSelectionCapability/select(_:adding:)`` if the user should go on with them.
Each page is its own undo step: <doc:UndoAndRedo>.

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

## Permissions

Placing needs the permission to create annotations, which ``StampCapability/canPlace(in:)`` checks. Changing or
deleting a placed stamp follows the annotation rules in <doc:Permissions>. The libraries themselves have
no permissions.
