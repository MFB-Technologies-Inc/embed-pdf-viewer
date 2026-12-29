# Export and import annotations

Turn a document's annotations into text you can store or send, and put them on another copy of the
PDF. Use this to keep annotations in your own database, to load them again, or to copy them between
documents. For people working on the same PDF at the same time, use [sync](sync.md) instead.

Enable `interaction` and `annotation`. The examples are suspend functions that take a started
`viewer` and an open `document`.

## Export

<!-- sample: ImportExport.kt#export -->
```kotlin
// Everything. Pass refs, pages or both for a part.
val bundle = viewer.annotations(document).export()
withContext(Dispatchers.IO) { file.writeText(bundle) }
```

`export(refs)` takes just those annotations and `export(pages = ...)` everything on those pages.
With both, you get the two together. An empty list adds nothing, so check for it if you mean "all".

Some things come along without being asked for: a note's popup, all replies below an annotation you
name, and the comment a named reply answers. You can't leave the replies out. Form fields are never
included: see
[Store values and fill them in later](forms-and-signatures.md#store-values-and-fill-them-in-later).

The call waits for changes still on their way to the engine, so the text is up to date. An ink
stroke that still [waits for the next one](annotations.md#join-and-straighten-ink-strokes), 800 ms by
default, isn't in it.

## Import

<!-- sample: ImportExport.kt#import -->
```kotlin
val bundle = withContext(Dispatchers.IO) { file.readText() }
val result = viewer.annotations(document).import(
    bundle,
    // Not an edit of the user's, so their first undo doesn't remove it.
    """{"history": false}""",
)
println("${result.annotations.size} added")
for (mapping in result.refMap) println("${mapping.from} is now ${mapping.to}")
println("left out: ${result.droppedJson}") // [] when everything came along
```

An import goes through as a whole or not at all, and is one step to undo. Each annotation arrives
with a created event, as if the user had drawn it. Annotations that are already in the document
stay.

`annotations` and `annotationInfos` list what's new, and `refMap` pairs each ref from the exported
document with its new one.

### Choose the pages

By default, each annotation goes to the page with the same object number. That's right for another
copy of the same PDF, also after its pages were moved. For a different file, set `pages` in the
options:

| `pages` | Where each page's annotations go |
|---|---|
| `"same"` | the page with the same number inside the file |
| `"by-position"` | the first page to the first, the second to the second |
| a list of `from` and `to` | the page you name |

An annotation lands as far from the top left corner of its new page as it was from its old one's. Nothing is moved
or scaled to fit, so on a page of another size it can end up in the wrong place, or off the page. To copy inside one
document with an offset, use [`duplicate`](annotations.md#copy-and-reorder).

With any of them, the whole import throws `invalid-input` when an annotation is on a page that has
no match in the document, or links to one. If the other document has fewer pages, export only the
ones it has.

This copies one page's annotations to a page of another document:

<!-- sample: ImportExport.kt#pages -->
```kotlin
val bundle = viewer.annotations(source).export(pages = listOf(from))
fun ref(page: PageRef) = buildJsonObject {
    put("kind", "objectNumber")
    put("objectNumber", page.pageObjectNumber.toLong())
}
val options = buildJsonObject {
    put("attribution", "stamp")
    putJsonArray("pages") {
        addJsonObject {
            put("from", ref(from))
            put("to", ref(to))
        }
    }
}
viewer.annotations(target).import(bundle, options.toString())
```

In a list, name every page the exported text has, once each. A page that's missing or listed twice
throws `invalid-input`, and so does a link in it to a page you left out. A target page the document
doesn't have throws `not-found`.

### Choose whose they are

| `attribution` | Author, dates and names | Needs |
|---|---|---|
| `"restore"`, the default | as they were | `doc.annotate.modify`, `doc.annotate.import` and `annotations:create` |
| `"stamp"` | no author, now, with new names | `annotations:create`, and the right to use the group of an annotation that's in one |

A stamped annotation stays in the group it was exported from. When that isn't the user's own group, the
import needs a [right for that group](permissions.md#groups), and without it the whole call throws
`permission-denied`.

Use `restore` to load what you stored, and `stamp` when a user copies annotations into another
document. Otherwise their paste is signed by somebody else.

Someone with `doc.annotate.import` can add annotations in anyone's name. Give it to code you trust, such as the job
that loads from your own database, and not to end users.

> Important: A stamped annotation should get the viewer's user as its author, but it gets no author and no
> user ID, even when the viewer has an identity. A user who may only change
> [their own annotations](permissions.md#let-people-change-only-their-own-annotations) can't edit what they just pasted.

A user without the rights for `restore`
gets `permission-denied`, not a `stamp`.

### See what was left out

`droppedJson` is a list of what didn't come along. Each entry has the annotation's `ref` and a
`reason`. An entry with a `field` means that the annotation is there and only that part is missing.

| `reason` | Why |
|---|---|
| `name-conflict` | The page already has an annotation with this name |
| `unsupported-kind`, `widget` | A kind that can't be created, or a form field |
| `unsupported-value` | It has a value the engine can't write |
| `parent-missing`, `parent-dropped` | A reply to something that isn't in the text, or was left out itself |
| `popup-taken` | The annotation already has a popup |
| `unsupported-action` | An action the engine can't write. With the `field` `target`, a link's script, launch or remote file. With `actions`, any other: on hover, after another action, or on an annotation that isn't a link. A link can keep its own target then |
| `geospatial`, `unknown-measure` | A scale the engine doesn't write (with a `field`) |

`name-conflict` is why restoring the same text twice doesn't give you everything twice. With
`stamp`, or for annotations without a name, it does. It also takes the replies with it: a new reply
to a comment the document already has is left out as `parent-dropped`. So import into a copy without
annotations, rather than to add what's new.

### Annotations that stop an import

Some annotations made in other apps export fine but can't be created again. One of them makes the whole
import throw `invalid-input`, with nothing added and nothing in `droppedJson`. For example:

- a text box in a font other than the [standard ones](annotation-types.md#fonts), such as Calibri, or without a font
- a stamp without a picture, or an attached file without the file
- a mark on text, such as a highlight, without `quadPoints`
- a text box with a callout line that isn't marked as a callout, or a note with a `state` of its own and no
  `stateModel`

`duplicate` fails on them too. Leave them out with the `refs` of `export`, together with their replies, the
members of their group and their popup, because each of those brings the annotation back into the text. If you
store annotations as JSON, try an import into a copy before you drop them from the PDF.

## Limits

| | At most |
|---|---|
| All of it, and each file or picture in it | 50 MiB |
| The annotations without files and pictures | 16 MiB |
| Annotations | 10,000 |
| Pages | 2,000 |
| Files and pictures | 2,000 |
| A PNG or JPEG | 40,000,000 pixels |

They apply to an export, an import and a `duplicate`. Past one, the call throws `invalid-input`, the same code
as for a malformed text, and only `detail` names the limit. If a document has more, export it in parts, by
page.

Exporting needs `doc.download`. It doesn't check `doc.annotate.read`, so a user who may not see the
annotations could still get them: ask `canRead()` first.

## What the text holds

It's JSON, with every file and picture inside it, so a stamp makes it large. It starts with
`"format": "embedpdf/annotations"` and a `version`. Store it unchanged. The import refuses a field
or a version it doesn't know and a picture whose hash doesn't match, all with `invalid-input`. To
add an annotation of your own, call `create` rather than writing this JSON.

An import draws each annotation again from its data, and only a stamp keeps its own drawing. So a highlight, a
drawing or a text box that another app made can look a little different, and the icon of a note or a file becomes
this library's. To keep the looks, save the PDF.

The `version` is 1 today, and an import takes no other. Nothing promises yet that a later release still reads
what this one wrote, so for something you keep for years, store the PDF as well.

## Keep annotations in your own database

Save the PDF once, and store the annotations beside it. There are three ways to do it.

One text per document is the simplest. Export when the user stops working and import after the open,
on the PDF without annotations. Each save writes everything, and when two people work at once, the
last one to save wins.

One row per thread is finer. Collect `observeEvents()`, and on a created, updated or thread event,
find the thread's first annotation with `threads.thread(ref)` and store `export(listOf(first))`. For a link,
`thread(ref)` is `null`. If its `inReplyTo` is `null` too, store `export(listOf(ref))` for it. A link attached
to another annotation has that one in `inReplyTo`: store the thread of that one again, because its export has
the link in it. Skip a `POPUP`, which comes with its comment. Keep a note of which row holds which refs. On
a deleted event, drop the row or store the thread again. On a resynced event, export everything
again. Deleting a page sends no deleted event for its annotations, so also check your rows on a
`DocumentEventPagesChanged` from `viewer.observeDocumentEvents()`. Don't store a reply by itself: its export brings the comment it answers, and importing that a
second time leaves both out. This design writes far more often, and two people editing one
annotation still overwrite each other.

This sample does all of that. Start it with `launch` once the rows are imported, and wait for the last write before you
close the document:

<!-- sample: ImportExport.kt#mirror-threads -->
```kotlin
/** Your server: the text of one thread, under the page and the name of its first annotation. */
interface ThreadRows {
    suspend fun put(key: String, bundle: String)
    suspend fun delete(key: String)
}

/** Start it when the rows are imported. Runs until the document closes. [userId] is the one in the viewer's identity. */
suspend fun mirrorThreads(viewer: PdfViewer, document: DocumentInfo, userId: String, rows: ThreadRows) {
    val annotations = viewer.annotations(document)
    val rootOf = mutableMapOf<AnnotationRef, AnnotationRef>() // each annotation, and the first one of its thread
    val keyOf = mutableMapOf<AnnotationRef, String>() // that first one, and its row
    val sent = mutableMapOf<String, String>()

    fun field(info: AnnotationInfo, name: String) =
        Json.parseToJsonElement(info.fieldsJson).jsonObject[name]?.jsonPrimitive?.contentOrNull

    suspend fun root(info: AnnotationInfo): AnnotationRef? {
        if (info.subtype == AnnotationSubtype.POPUP) return null // comes with its comment
        val ref = info.annotationRef
        // A link has no thread. One that's attached to an annotation comes with that one.
        val comment = if (info.subtype == AnnotationSubtype.LINK) info.inReplyTo ?: ref else ref
        val first = annotations.get(annotations.threads.thread(comment)?.root?.annotationRef ?: comment) ?: return null
        val name = field(first, "nm") ?: return null // another app's, without a name
        rootOf[ref] = first.annotationRef
        keyOf[first.annotationRef] = "${first.page.pageObjectNumber}/$name"
        return first.annotationRef
    }

    suspend fun drop(root: AnnotationRef) {
        val key = keyOf.remove(root) ?: return
        sent.remove(key)
        rows.delete(key)
    }

    suspend fun store(root: AnnotationRef) {
        val key = keyOf[root] ?: return
        val bundle = try {
            annotations.export(listOf(root))
        } catch (e: PdfException) {
            if (e.code != PdfException.Code.NOT_FOUND) throw e
            return // deleted by now, and its event is on the way
        }
        if (sent.put(key, bundle) != bundle) rows.put(key, bundle)
    }

    suspend fun changed(info: AnnotationInfo) {
        val before = rootOf[info.annotationRef]
        val now = root(info) ?: return
        // Somebody else's change, which came in through sync. Their app stores it.
        val editor = field(info, "modifiedBy")
        if (editor != null && editor != userId) return
        store(now)
        // It left another thread, or its own row went into this one.
        if (before != null && before != now) if (rootOf[before] == before) store(before) else drop(before)
    }

    suspend fun deleted(refs: List<AnnotationRef>) {
        for (root in refs.mapNotNull { rootOf.remove(it) }.toSet()) {
            if (annotations.get(root) == null) drop(root) else store(root)
        }
    }

    coroutineScope {
        val changes = Channel<AnnotationEvent?>(Channel.UNLIMITED) // null: the pages changed
        launch(start = CoroutineStart.UNDISPATCHED) {
            annotations.observeEvents().collect { changes.send(it) }
            changes.close() // the document closed
        }
        val pages = launch(start = CoroutineStart.UNDISPATCHED) {
            viewer.observeDocumentEvents().collect {
                if (it is DocumentEventPagesChanged && it.documentId == document.id) changes.send(null)
            }
        }
        annotations.whenSynced()
        annotations.list().forEach { root(it) }
        for (event in changes) {
            when (event) {
                // A deleted page takes its annotations along without an event. This sends a Resynced.
                null -> annotations.refresh()
                is AnnotationEventCreated -> changed(event.event.annotationInfo)
                is AnnotationEventUpdated -> changed(event.event.annotationInfo)
                is AnnotationEventDeleted -> deleted(event.event.refs)
                is AnnotationEventResynced -> {
                    val filter = (event.pages as? AnnotationResyncedPagesPages)?.let { AnnotationFilter(pages = it.pages) }
                    annotations.list(filter).mapNotNull { root(it) }.toSet().forEach { store(it) }
                    keyOf.keys.filter { annotations.get(it) == null }.forEach { drop(it) }
                }
                else -> Unit
            }
        }
        pages.cancel()
    }
}
```
With [sync](sync.md) on, other people's changes arrive as the same events. The sample skips those by `modifiedBy`, which
is set only when the viewer has a `SyncIdentity`. Without one it stores every change. A `put` or `delete` that throws ends it, so retry inside them. After
a deleted page it exports every thread again and writes only those it hasn't sent since it started.

[Sync](sync.md) handles several people at once: it orders the edits and tells you which one won. It
asks more of your server.

> Note: The saved PDF has the annotations in it too. If you import into a file saved with them, the
> ones in your database are left out as `name-conflict`, and their later edits never show. Keep the
> original PDF.

### Which id to store

An `AnnotationRef` finds an annotation in the open document. Don't use it as a key in your database:
an import gives new refs. Use the name, `nm`, which `restore` keeps. It's unique on its page, so
store the page with it. You read it from the annotation's JSON:

<!-- sample: ImportExport.kt#name -->
```kotlin
val info = viewer.annotations(document).get(ref) ?: return null
val name = Json.parseToJsonElement(info.fieldsJson).jsonObject["nm"]?.jsonPrimitive?.contentOrNull
```

Annotations from other PDF apps may have no name. With sync on, `keyOf(ref)` gives a key that's the
same on every copy, as in [Find an annotation by its key](sync.md#find-an-annotation-by-its-key).
