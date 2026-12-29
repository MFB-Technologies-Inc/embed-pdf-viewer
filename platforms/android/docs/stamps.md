# Use stamps

A stamp is a picture on the page: a logo, an "Approved" mark, a scanned initial. You can place one
straight from a file, or keep a set of them in a library and offer a picker.

Placing a picture needs only the `interaction` and `annotation` plugins. Libraries need `stamp` too;
see [Build a viewer config](plugins.md#build-a-viewer-config).

## Place a picture

<!-- sample: Stamps.kt#picture -->
```kotlin
// Reads the file on a background thread. With bytes of your own, use AnnotationStampSource(bytes).
val picture = AnnotationStampSource(resolver, uri)
val ref = viewer.annotations(document).drafts.placeStamp(
    picture,
    AnnotationStampPlacement(page = page, center = Point(x = 200.0, y = 300.0)),
    targetWidth = 150.0, // for a PNG or JPEG, the height follows the picture's shape
)
```

A stamp can be made from a PNG, a JPEG or a PDF with exactly one page. The format is read from the
bytes, so a wrong MIME type or file name does no harm. Anything else throws, so convert WebP or HEIC
to PNG first. Reading a URI stops at 64 MiB unless you pass `maxBytes`. A PNG keeps its transparency, a JPEG is stored
as it is, and a PDF stays a vector drawing that's sharp at any zoom, which makes it the best choice for a logo.

Some PDFs with one page are refused too, with `invalid-input`: those whose page has no `MediaBox` of its own and takes
its size from the page tree. Add such a PDF to a library with [`createAsset`](#make-a-stamp) and place it from there. A
signature's mark and a push button's image refuse it the same way. Give them what [`assetBytes`](#get-a-stamps-drawing)
returns for that stamp.

Without `targetWidth`, a PNG or JPEG is one point wide for each pixel, so give a photo a width. A PDF
always gets a square box, 150 points wide unless you set `targetWidth`, with the drawing fitted inside. To
give it its own shape, set the stamp's `box` afterwards, or put the PDF in a
[library](#bring-in-a-stamp-library) and place it from there. A photo's EXIF rotation is ignored, so turn
its pixels upright first. A stamp too large for the page is shrunk to
fit, and one that would hang over an edge is moved in. The same picture placed many times is stored
in the file once, and changing or deleting one of them doesn't touch the others. A picture with more than 14,400 pixels
on a side is scaled down to 14,400 points, the largest page Acrobat takes.

A page of an open document works as well. This needs the `pageEdit` plugin and `doc.download`:

<!-- sample: Stamps.kt#page-as-stamp -->
```kotlin
val drawing = viewer.pageEdit(source).extract(listOf(from)) // a one-page PDF
val ref = viewer.annotations(target).drafts.placeStamp(
    AnnotationStampSource(drawing),
    AnnotationStampPlacement(page = to, center = Point(x = 150.0, y = 150.0)),
    targetWidth = 200.0,
)
```

`center` is for the page before its own rotation. On a page that's turned, as scans often are, the picture lands
in another place and lies on its side, unless you turn it back: give the placement a
`rotation` of minus the page's own. A stamp the user places with a tap is turned upright for you.

To let the user choose the spot, call `drafts.armStamp(source, targetWidth)` instead. Each tap on
an empty part of the page then places the picture until you call `drafts.disarmStamp()`. `drafts.hasArmedStamp()` is
`true` until then, to show a button as on. A tap on an
annotation selects that instead, so nothing lands on top of a highlight or an earlier stamp.

`armStamp` checks the format but not a PDF's pages. With a PDF that has several, or that can't be opened,
as when its page has no size of its own, a tap places nothing. No call throws then: `observeEvents()` on the annotations delivers
`AnnotationEventWriteFailed`.

## Turn, resize or fade a stamp

<!-- sample: Stamps.kt#adjust -->
```kotlin
viewer.annotations(document).update(
    stamp,
    StampAnnotationPatch(
        box = Rect(x = 60.0, y = 80.0, width = 160.0, height = 100.0),
        fit = Nullable.Value(AnnotationStampFit.CONTAIN),
        rotation = Nullable.Value(90.0),
        opacity = 0.5,
    ),
)
```

| Field | What it does |
| --- | --- |
| `box` | The stamp's place and size, before it's turned |
| `fit` | How the picture fills the box: `CONTAIN` shows all of it, `COVER` fills the box and crops, `FILL` stretches |
| `rotation` | Degrees clockwise |
| `opacity` | 0 to 1 |
| `name` | The stamp's name in the file, such as `Approved` |

A placed stamp has the fit `CONTAIN` and keeps its whole picture. A new `box` is filled the same way, and going from
`COVER` back to `CONTAIN` shows all of it again. `opacity` is for the picture as a whole, and a new value replaces the
old one. A stamp from another app can read `null` for `fit`: a new `box` then stretches its picture until you set one.
It keeps the opacity it was saved with.

Other PDF apps show a placed stamp as an ordinary one, turned as it is here, and a stamp turned in Acrobat reads back
with its `rotation`.

You can't swap the picture of a stamp that's on the page. Delete it and place the new one in the same
box.

`duplicate` copies a stamp with its picture, as one step to undo. `offset` moves the copy and `page`
puts it on another page:

<!-- sample: Stamps.kt#copy -->
```kotlin
val copies = viewer.annotations(document).duplicate(listOf(stamp), AnnotationDuplicateOptions(page = page))
println("the copy is ${copies.annotations.first().annotationRef}")
```

## Bring in a stamp library

A stamp library is a PDF: each page is a stamp, and the document's title is the library's name.
Stamp files made with Acrobat import with their names. In a plain PDF, every page becomes a stamp
named by its position (`Stamp1`, `Stamp2` and so on); rename one with
`updateAsset(id, StampAssetPatch(label = "Paid"))`.

No stamps come with the library: there's no built-in "Approved" or "Confidential", in any language.
Ship a library with your app and import it. A ready-made set of 17 standard stamps is published in
English, German, Dutch, French, Spanish, Chinese, Swedish and Japanese as the npm package
[`@embedpdf/default-stamps`](https://www.npmjs.com/package/@embedpdf/default-stamps). Copy the
`stamps.pdf` of the languages you need out of it and into your app's assets.

<!-- sample: Stamps.kt#import -->
```kotlin
val stamps = viewer.stamps()
// An id of your own finds the library again. A restored one is already here.
stamps.library("standard")?.let { return it.id }
val bytes = withContext(Dispatchers.IO) { context.assets.open("stamps-en.pdf").use { it.readBytes() } }
val library = stamps.importLibrary(bytes, StampImportOptions(id = "standard"))
```

The names are the same in every language and only the labels differ. If you ship several files, take the one for the
device:

<!-- sample: Stamps.kt#stamp-language -->
```kotlin
val shipped = setOf("en", "de", "nl", "fr", "es", "zh", "sv", "ja")
val locales = context.resources.configuration.locales
val language = (0 until locales.size()).map { locales[it].language }.firstOrNull { it in shipped } ?: "en"
val bytes = withContext(Dispatchers.IO) { context.assets.open("stamps-$language.pdf").use { it.readBytes() } }
```

The file can come from your server too: pass its bytes to `importLibrary`. `StampImportOptions(libraryKind = "seals")` sets
the library's kind, whatever the file says.

Libraries belong to the viewer, so every open document shares them, and they last only as long as it
does. [Place a stamp](annotations.md#place-a-stamp) shows how to keep them across runs.

`exportLibrary(id)` returns a library as a PDF, for a backup or for Acrobat's stamps folder.
`createLibrary(name)` makes an empty one. Its `kind` sets what it's for: `stamps` unless you say
otherwise, `signatures` for saved signatures, or a word of your own. `libraries(kinds)` filters by it,
which keeps signatures out of a stamp picker. To save a person's signature in one, see
[Keep a person's signature for next time](signatures.md#keep-a-persons-signature-for-next-time).

### Ship new stamps in an update

The sample above keeps the copy a store brought back, so stamps you add to the file in a new version of your app
never show. To avoid that, import the file at every start and keep it out of the store:

1. After `restore`, call `stamps.deleteLibrary("standard")`, in case an earlier version of your app stored it.
2. Import the file under `standard`, without the early return.
3. Add the id to those `persist` leaves out: `stamps.persist(store, except = skipped + "standard")`. The store then
   has only the user's own libraries.

Leave Rename and Delete out of your panel for that id, because the next start undoes both. Nothing in a
`StampLibrary` says that it came with your app, so compare the ids. A stamp the user adds to it is gone at the next
start too: put those in a library of their own.

### Make a library file

Any tool that writes PDFs can make one. The document's title is the library's name, and each page is one stamp, as
large as the page. Give each page an entry in the PDF's page names (`/Names /Pages` in the catalog) of the form
`identifier=label`, such as `Approved=Goedgekeurd`. The part before the first `=` becomes the asset's `name` and that of
the stamps placed from it. The rest becomes the `label`, and the subject of the placed stamps. An empty identifier, or
the same one twice, makes the import throw `invalid-input`. Files from Acrobat and from `exportLibrary` have these
entries already.

### Keep libraries in a store of your own

To keep them in your database, say, implement `StampLibraryStore`. `list` returns each library as a
`StoredStampLibrary`, an id with the bytes of a PDF, `put` writes one and `delete` removes one. The calls come on an engine
thread, never the main thread, and that thread waits for them. So they may block for a disk, but don't wait for a server
in them: write to disk and upload from there. A burst of changes to a library is one `put`, and two writes of the same
library never overlap.

Throw a `HostExceptionFailed` when something goes wrong. From `list` it makes `restore` throw. From `put` or `delete` only
that write is lost, and no call or event tells your app, so let the store itself report it.

### Rename, move and delete

`library` and `archive` are the ids of two libraries, and `asset` is the id of a stamp in the first:

<!-- sample: Stamps.kt#manage -->
```kotlin
val stamps = viewer.stamps()
stamps.updateLibrary(library, StampLibraryPatch(name = "Review 2027"))
// Within its library. Without a label it's "Approved copy", say.
val copy = stamps.duplicateAsset(asset, label = "Approved by legal")
// To another library. The id you had stops working, so keep the one that comes back.
val moved = stamps.moveAsset(asset, archive)
stamps.deleteAsset(copy)
```

A `StampLibraryPatch` also changes the `categories`, and a `StampAssetPatch` the `label`, the `subject` and the
`categories`. An asset's `name` never changes with a patch.

A moved stamp gets a new `name` too, keeps its label, and is put away if it was armed. `deleteLibrary(id)`
deletes a library with every stamp in it. Neither delete asks first or can be undone,
and both ignore an id that doesn't exist. The other calls throw `not-found` for one. None of this touches stamps that are already on a page.

> Note: A library without stamps doesn't survive a store or an export. It comes back with one blank stamp the
> size of a page, named `Stamp1`. Delete the library along with its last stamp.

## Show a picker

<!-- sample: Stamps.kt#picker -->
```kotlin
val stamps = viewer.stamps()
// Signature libraries have a kind of their own, so they stay out of this list.
val choices = stamps.libraries(kinds = listOf("stamps")).flatMap { library ->
    stamps.assets(StampAssetFilter(libraryId = library.id)).map { asset ->
        val preview = stamps.assetPreview(asset.id)
        StampChoice(asset, withContext(Dispatchers.Default) { preview?.toBitmap() })
    }
}
```

Previews are 256 pixels wide. For a larger cell, call `renderAssetPreview(id, width)`, or set
`previewWidth` in `StampConfig`. A cell's caption is the asset's `label`.

When the user picks one, arm it:

<!-- sample: Stamps.kt#arm -->
```kotlin
val stamps = viewer.stamps()
if (stamps.armedAsset(document)?.id == asset.id) {
    stamps.disarm(document)
} else if (stamps.canPlace(document)) {
    // Every tap on an empty spot places one until you disarm it or the user picks another tool.
    stamps.arm(asset.id, document, targetWidth = 120.0)
}
```

A stamp stays armed after it's placed, so the user can place several in a row. Disarming goes back
to the tool that was active before. Choosing another tool also puts the stamp away.

A toolbar button for one stamp finds it by its `name`. `toggleAStamp` is the sample above:

<!-- sample: Stamps.kt#stamp-button -->
```kotlin
@Composable
fun StampButton(session: PdfReaderModel.Session, library: String, name: String) {
    val scope = rememberCoroutineScope()
    var stamp by remember(session, library, name) { mutableStateOf<StampAsset?>(null) }
    var armed by remember(session) { mutableStateOf<String?>(null) }
    LaunchedEffect(session, library, name) {
        try {
            val stamps = session.viewer.stamps()
            suspend fun find() {
                // The name is the same in every language, and the label isn't.
                stamp = stamps.assets(StampAssetFilter(libraryId = library)).firstOrNull { it.name == name }
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    stamps.observeEvents().collect { event ->
                        when (event) {
                            is StampEventLibraryChanged -> find()
                            is StampEventArmChanged -> if (event.documentId == session.document.id) armed = event.asset?.id
                            else -> Unit
                        }
                    }
                }
                find()
                armed = stamps.armedAsset(session.document)?.id
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    val found = stamp ?: return
    FilterChip(
        selected = armed == found.id,
        onClick = {
            scope.launch {
                try {
                    toggleAStamp(session.viewer, session.document, found)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail)
                }
            }
        },
        label = { Text(found.label) },
    )
}
```

Reload the picker when a library changes, and highlight the armed cell:

<!-- sample: Stamps.kt#events -->
```kotlin
launch(start = CoroutineStart.UNDISPATCHED) {
    viewer.stamps().observeEvents().collect { event ->
        when (event) {
            is StampEventLibraryChanged -> reload()
            is StampEventArmChanged -> if (event.documentId == document.id) showArmed(event.asset)
            else -> Unit
        }
    }
}
```

`StampEventLibraryChanged` covers every change to a library and its stamps. It has the `libraryId` and a `reason`:
`CREATED`, `IMPORTED`, `UPDATED`, `DELETED`, `ASSET_CREATED`, `ASSET_UPDATED` or `ASSET_DELETED`. There are also separate
events for each, such as `StampEventAssetCreated`, if you update single cells.

## Make a stamp

A stamp can be typed, drawn, or taken from a picture (`StampMarkImage`) or a page of a PDF
(`StampMarkPdf`). Pass `pageIndex` for a PDF with more than one page; without it, `createAsset`
throws `invalid-input`.

<!-- sample: Stamps.kt#marks -->
```kotlin
val stamps = viewer.stamps()
val library = stamps.createLibrary("Office", StampCreateLibraryOptions(id = "office"))
stamps.createAsset(
    StampAddAssetInput(
        libraryId = library,
        name = "Received",
        label = "Received",
        mark = StampMarkText(text = "RECEIVED", fontFamily = "helvetica-bold", color = "#b91c1c", fontSize = 36.0),
    ),
)
stamps.createAsset(
    StampAddAssetInput(
        libraryId = library,
        label = "My initials",
        kind = StampAssetKind.INITIALS,
        // Points, from the top-left corner of the drawing, y down.
        mark = StampMarkInk(strokes = strokes, color = "#1d2b53", strokeWidth = 2.0),
    ),
)
```

An asset's `name` identifies it, so it's unique in its library: a second "Received" throws
`invalid-input`. Leave `name` out to get a fresh one, in the form Acrobat gives its own custom stamps. Without a
`libraryId`, the stamp gets a library of its own. A stamp placed from the library carries the asset's `name`, so you can
find it again in `annotations.list()` by `info.stamp?.name`.

Typed and drawn stamps are vectors, sharp at any size.

A typed stamp takes one of the [14 built-in fonts](annotation-types.md#fonts), and none of them looks
like handwriting. You can't add a font. For a stamp in another one, draw the text on an Android
`Canvas` and add the picture.

A stamp can also come from annotations, exactly as they look on the page:

<!-- sample: Stamps.kt#from-annotations -->
```kotlin
val stamps = viewer.stamps()
val annotations = viewer.annotations(document)
val selected = annotations.selection.refs().filter { annotations.get(it)?.page == page }
if (selected.isEmpty() || !stamps.canCreateFromAnnotations(document)) return null
val asset = stamps.createAsset(selected, document, page, StampAddAssetInput(libraryId = library, label = "My stamp"))
```

All of them have to be on the same page. It's all or nothing: with one that's hidden or has no drawing, the call throws
`invalid-input`. The new stamp is as large as the box around them.

## Place from a library in code

`place(assetId, document, page, center)` places one stamp and returns its ref. Without a `targetWidth` it has the size of
its page in the library, and it always keeps its proportions. Nothing is selected: pass the ref to
`annotations.selection.select` if the user should go on with it. To put it on several pages, or all of
them:

<!-- sample: Stamps.kt#every-page -->
```kotlin
// Pass a list of page refs in place of null to choose the pages.
val result = viewer.stamps().place(
    asset.id,
    document,
    pages = null,
    center = Point(x = 90.0, y = 40.0),
    targetWidth = 120.0,
    rotation = -10.0,
)
println("stamped ${result.applied.size} pages")
result.failed.forEach { println("no stamp on ${it.page}: ${it.error.detail}") }
```

`center` and `rotation` are for the page before its own rotation. On a page that's turned, as scans
often are, the stamp lands in another corner and lies on its side, so place those pages in a call of
their own.

The stamp goes on one page after another, and a page that fails doesn't stop the rest. Each is an
annotation, and a step to undo, of its own. Cancelling doesn't
stop a call that has started: every page still gets its stamp, and you don't get the result. To let the user
stop halfway, place the stamp on one page at a time.

## Fill in names and dates

Some Acrobat stamps contain form fields with scripts, for the date, the user or the name of the document. The user's name
is the `displayName` of the viewer's `SyncIdentity`, or the `userId` without one, and it stays empty without an identity.
They're
worked out when the stamp is armed or placed, and then become part of the picture, so a placed stamp
doesn't change later. The stamp in the library never changes. This needs [PDF JavaScript](plugins.md#enable-pdf-javascript). Without it, the
stamp is placed as it is in the library. `StampConfig(dynamic = false)` turns it off.

A stamp placed as it is loses the form fields and annotations on its page, although its preview shows them. So
draw everything in the page itself when you make a stamp.

## Get a stamp's drawing

`assetBytes(id)` returns a stamp from a library as a one-page PDF. For a stamp that's already on a
page, make a library stamp of it first:

<!-- sample: Stamps.kt#drawing -->
```kotlin
val stamps = viewer.stamps()
// Without a library, the new asset gets one of its own.
val copy = stamps.createAsset(listOf(stamp), document, page)
val library = stamps.asset(copy)?.libraryId
val pdf = stamps.assetBytes(copy)
library?.let { stamps.deleteLibrary(it) }
```

This gives you the stamp as it looks on the page, not the PNG or JPEG it was made from.

## Check permissions

| Check | True when |
| --- | --- |
| `canPlace(document)` | The user may create annotations there (`annotations:create`) |
| `canImport()` | This viewer can make and import libraries |
| `canCreateFromAnnotations(document)` | The user may download the document (`doc.download`), since this copies content out of it |

Creating, importing and changing libraries needs no permission, because no document changes.

Without the permission, placing and making stamps from annotations throw `permission-denied`.
