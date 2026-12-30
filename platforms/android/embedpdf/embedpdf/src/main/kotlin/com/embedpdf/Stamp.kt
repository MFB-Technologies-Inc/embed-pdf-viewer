package com.embedpdf

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_stamp.StampAssetPreview
import uniffi.epdf_plugin_stamp.StampEventListener
import uniffi.epdf_plugin_stamp.StampHandle
import java.io.File
import java.io.IOException
import java.io.FileOutputStream

/**
 * The stamp plugin's live settings: `previewWidth`, the cached preview's width in device pixels,
 * and `dynamic`, whether a form-backed asset is evaluated when it's armed.
 */
public typealias StampSettings = uniffi.epdf_plugin_stamp.StampSettings

/**
 * Installs the stamp plugin: `ViewerConfig(stamp = StampConfig())`. It's also the patch
 * [StampCapability.updateSettings] takes.
 *
 * `previewWidth` is the cached preview's width in device pixels (`null` is 256). `dynamic`
 * evaluates a form-backed asset when it's armed (`null` is `true`); whether its scripts run is the
 * target document's actions plugin's call.
 */
public typealias StampConfig = uniffi.epdf_plugin_stamp.StampConfig
/**
 * A stamp library: a PDF whose pages are its assets.
 *
 * `id` stays the same when you rename it. `kind` is `stamps`, `signatures`, or one of your own, and
 * `assetIds` lists its assets in display order.
 */
public typealias StampLibrary = uniffi.epdf_plugin_stamp.StampLibrary
/**
 * One stamp in a library: a page of the library's PDF.
 *
 * `id` is `libraryId:name`, so it changes when the asset moves to another library. `size` is its
 * own size in PDF points, and `page` is the library page that holds it. `label` is what a picker
 * shows.
 */
public typealias StampAsset = uniffi.epdf_plugin_stamp.StampAsset
/** What an asset is for: `STAMP`, `SIGNATURE` or `INITIALS`. */
public typealias StampAssetKind = uniffi.epdf_plugin_stamp.StampAssetKind
/**
 * New artwork for an asset: [StampMarkInk] strokes in PDF points, [StampMarkText] in a font family,
 * a [StampMarkImage] (PNG or JPEG bytes), or one page of a [StampMarkPdf].
 */
public typealias StampMark = uniffi.epdf_plugin_stamp.StampMark
/** Artwork drawn as ink `strokes`, each a list of points in PDF points. */
public typealias StampMarkInk = uniffi.epdf_plugin_stamp.StampMark.Ink
/** Artwork written as `text` in a font family. */
public typealias StampMarkText = uniffi.epdf_plugin_stamp.StampMark.Text
/** Artwork from an image's PNG or JPEG `bytes`. */
public typealias StampMarkImage = uniffi.epdf_plugin_stamp.StampMark.Image
/** Artwork from one page of a PDF's `bytes`. */
public typealias StampMarkPdf = uniffi.epdf_plugin_stamp.StampMark.Pdf
/**
 * What [StampCapability.createAsset] makes: the artwork, as `source` bytes (PDF, PNG or JPEG) or as
 * a `mark`, and the asset's library, name, label, kind, subject and categories. A `null` member
 * takes the plugin's default.
 */
public typealias StampAddAssetInput = uniffi.epdf_plugin_stamp.StampAddAssetInput
/**
 * How [StampCapability.importLibrary] reads a PDF: the `name` when the file has no title
 * or library name of its own (`null` is `Stamps`), the `categories`, the assets' `kind`, the
 * `libraryKind`, and the `id`. Left out, the file's own id is kept. The library gets a fresh one
 * when the file has none, or when the id is taken.
 */
public typealias StampImportOptions = uniffi.epdf_plugin_stamp.StampImportOptions
/** A new library's `id`, `kind` and `categories`. A `null` member takes the plugin's default. */
public typealias StampCreateLibraryOptions = uniffi.epdf_plugin_stamp.StampCreateLibraryOptions
/** A library's new `name` or `categories`. A `null` member keeps its value. */
public typealias StampLibraryPatch = uniffi.epdf_plugin_stamp.StampLibraryPatch
/**
 * An asset's new `label`, `subject` or `categories`. A `null` member keeps its value;
 * `clearSubject` removes the subject.
 */
public typealias StampAssetPatch = uniffi.epdf_plugin_stamp.StampAssetPatch
/**
 * Which assets [StampCapability.assets] lists: those of one library, of a kind, or in a category. A
 * `null` or empty member doesn't filter.
 */
public typealias StampAssetFilter = uniffi.epdf_plugin_stamp.StampAssetFilter
/**
 * What a placement on several pages did: the stamps it placed (`applied`), the pages it `skipped`,
 * and the pages that `failed`, each with its error.
 */
public typealias StampBatchResult = uniffi.epdf_plugin_stamp.StampBatchResult
/** A page a placement failed on, and why. */
public typealias StampBatchFailure = uniffi.epdf_plugin_stamp.StampBatchFailure
/**
 * An error inside a batch result: its kernel `code` (match it against [PdfException.Code]) and a
 * `detail` message.
 */
public typealias StampErrorInfo = uniffi.epdf_plugin_stamp.StampErrorInfo
/**
 * Why a library's bytes changed: it was created, imported, updated or deleted, or one of its assets
 * was created, updated or deleted.
 */
public typealias StampLibraryChangeReason = uniffi.epdf_plugin_stamp.StampLibraryChangeReason
/**
 * What [StampCapability.observeEvents] delivers.
 *
 * [StampEventLibraryChanged] says a library's bytes changed and should be saved. The library and
 * asset events follow libraries and assets as they're created, updated and deleted.
 * [StampEventArmChanged] is a stamp armed on a document, or disarmed when its `asset` is `null`.
 */
public typealias StampEvent = uniffi.epdf_plugin_stamp.StampEvent
/** The library `libraryId`'s bytes changed, for the `reason` given, and should be saved. */
public typealias StampEventLibraryChanged = uniffi.epdf_plugin_stamp.StampEvent.LibraryChanged
/** The library `libraryId` was created or imported; `library` is the new library. */
public typealias StampEventLibraryCreated = uniffi.epdf_plugin_stamp.StampEvent.LibraryCreated
/** The library `libraryId` was renamed or its categories changed; `library` is it now. */
public typealias StampEventLibraryUpdated = uniffi.epdf_plugin_stamp.StampEvent.LibraryUpdated
/** The library `libraryId` was deleted. */
public typealias StampEventLibraryDeleted = uniffi.epdf_plugin_stamp.StampEvent.LibraryDeleted
/** The asset `assetId` was added to the library `libraryId`; `asset` is the new asset. */
public typealias StampEventAssetCreated = uniffi.epdf_plugin_stamp.StampEvent.AssetCreated
/** The asset `assetId`'s label, subject or categories changed; `asset` is it now. */
public typealias StampEventAssetUpdated = uniffi.epdf_plugin_stamp.StampEvent.AssetUpdated
/** The asset `assetId` was removed from the library `libraryId`. */
public typealias StampEventAssetDeleted = uniffi.epdf_plugin_stamp.StampEvent.AssetDeleted
/** A stamp was armed on the document `documentId`, or disarmed when `asset` is `null`. */
public typealias StampEventArmChanged = uniffi.epdf_plugin_stamp.StampEvent.ArmChanged
/** One library as a [StampLibraryStore] holds it: its `id` and its PDF `bytes`. */
public typealias StoredStampLibrary = uniffi.epdf_plugin_stamp.StoredStampLibrary

/**
 * Where [StampCapability.restore] reads libraries and
 * [StampCapability.persist] writes them, one PDF per library id.
 * [FileStampLibraryStore] keeps them in a directory. The calls arrive on an
 * engine thread, never the main thread, and may block there; a failure
 * throws [HostException].
 */
public typealias StampLibraryStore = uniffi.epdf_plugin_stamp.StampLibraryStore

/**
 * A stamp preview: the encoded bytes, as the engine cached or rendered them,
 * and their MIME type.
 */
public class StampPreview internal constructor(preview: StampAssetPreview) {
    /** The encoded image, or `null` when the asset has none. */
    public val bytes: ByteArray? = preview.bytes

    /** The encoding of [bytes], such as `image/png`, when the engine named one. */
    public val mimeType: String? = preview.mimeType

    /** The decoded image, or `null` when there are no bytes or `BitmapFactory` can't read them. */
    public fun toBitmap(): Bitmap? = bytes?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
}

/**
 * The workspace's stamp libraries. Get it with [PdfViewer.stamps]; the viewer
 * needs `ViewerConfig(stamp = StampConfig())`, plus
 * `interaction = true, annotation = ""` to place. One capability for the
 * whole viewer, and it keeps the viewer alive. After the viewer is destroyed,
 * operations fail with `instance-closed` and [observeEvents] completes.
 *
 * Libraries open on their own engine thread. On that engine an asset can come
 * from PDF bytes (a library, or [uniffi.epdf_plugin_stamp.StampAddAssetInput.source]), from ink and
 * text marks, or from a document's annotations ([createAsset] with a list of
 * annotations); the last two export through the engine's
 * `page.annotations.exportAppearance`.
 *
 * Without the annotation plugin, placing throws `permission-denied` and
 * [canPlace] reads `false`.
 *
 * A library or asset change, an import or an arm that started
 * lands even when the caller is cancelled, and the caller then sees its
 * cancellation rather than the new id (see the
 * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)). Read [libraries] or [assets] again after a cancelled one.
 * Cancelling a placement stops it unless its stamp is already being written, so read the page's
 * annotations again to see whether it's there. On several pages it stops at the page being stamped:
 * the stamps already placed stay.
 * @sample com.embedpdf.samples.placeAStamp
 */
public class StampCapability internal constructor(
    private val handle: StampHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): StampSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. A `null` field leaves that setting as it is. */
    public suspend fun updateSettings(patch: StampConfig) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /** Whether [document] (the active document when `null`) can make a stamp from its annotations. */
    public suspend fun canCreateFromAnnotations(document: DocumentInfo? = null): Boolean =
        viewer.call { handle.canCreateFromAnnotations(document?.id) }

    /** Every library, or those of the given kinds (`stamps`, `signatures`). */
    public suspend fun libraries(kinds: List<String>? = null): List<StampLibrary> = viewer.call { handle.libraries(kinds) }

    /**
     * One library, or `null` when none has that id.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun library(id: String): StampLibrary? = viewer.call { handle.library(id) }

    /**
     * Assets in library order, and in each library in display order.
     *
     * @param filter which library, kind or category to list; `null` lists every asset.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun assets(filter: StampAssetFilter? = null): List<StampAsset> = viewer.call { handle.assets(filter) }

    /**
     * One asset, or `null` when none has that id.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun asset(id: String): StampAsset? = viewer.call { handle.asset(id) }

    /** The preview cached at import. `null` for an unknown asset. */
    public suspend fun assetPreview(id: String): StampPreview? = viewer.call { handle.assetPreview(id) }?.let(::StampPreview)

    /** A fresh render [width] device pixels wide. Cancelling the calling coroutine cancels the render. */
    public suspend fun renderAssetPreview(id: String, width: Double): StampPreview? =
        viewer.callCancellable { token -> handle.renderAssetPreview(id, width, token) }?.let(::StampPreview)

    /** The asset's own one-page PDF. */
    public suspend fun assetBytes(id: String): ByteArray? = viewer.call { handle.readAssetBytes(id) }

    /** The library's canonical PDF. Cancelling the calling coroutine cancels the export. */
    public suspend fun exportLibrary(id: String): ByteArray = viewer.callCancellable { token -> handle.exportLibrary(id, token) }

    /** Whether [document] (the active document when `null`) can take a stamp. */
    public suspend fun canPlace(document: DocumentInfo? = null): Boolean = viewer.call { handle.canPlace(document?.id) }

    /**
     * Whether importing a library can work. It's `true` until an import finds the asset engine
     * isn't a local one, and `true` again once the asset engine setting changes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun canImport(): Boolean = viewer.call { handle.canImport() }

    /** Returns the new library's id. */
    public suspend fun createLibrary(name: String, options: StampCreateLibraryOptions = StampCreateLibraryOptions()): String =
        viewer.callCancellable { token -> handle.createLibrary(name, options, token) }

    /**
     * Renames a library or changes its categories, and rewrites its PDF.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when no library has that id,
     *   [PdfException.Code.OPERATION_FAILED] when the library's stored PDF is missing or the engine
     *   fails to rewrite it, or [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun updateLibrary(id: String, patch: StampLibraryPatch) {
        viewer.callCancellable { token -> handle.updateLibrary(id, patch, token) }
    }

    /**
     * Returns the library's id. A PDF without a `/Names /Pages` registry
     * imports one asset per page. Throws `invalid-input` for bytes that aren't
     * a PDF.
     */
    public suspend fun importLibrary(bytes: ByteArray, options: StampImportOptions = StampImportOptions()): String =
        viewer.callCancellable { token -> handle.importLibrary(bytes, options, token) }

    /**
     * Deletes a library with all its assets. An unknown id deletes nothing and doesn't throw.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun deleteLibrary(id: String) {
        viewer.callCancellable { token -> handle.deleteLibrary(id, token) }
    }

    /** Returns the new asset's id. */
    public suspend fun createAsset(input: StampAddAssetInput): String =
        viewer.callCancellable { token -> handle.createAsset(input, token) }

    /**
     * [annotations] on [page] of [document] become one stamp, through the
     * engine's `page.annotations.exportAppearance`. Returns the new asset's
     * id. An empty list throws `invalid-input`.
     */
    public suspend fun createAsset(
        annotations: List<AnnotationRef>,
        document: DocumentInfo,
        page: PageRef,
        input: StampAddAssetInput = StampAddAssetInput(),
    ): String = viewer.callCancellable { token ->
        handle.createAssetFromAnnotations(document.id, page, annotations, input, token)
    }

    /**
     * Changes an asset's label, subject or categories. Its id never changes.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when no asset has that id,
     *   [PdfException.Code.OPERATION_FAILED] when its library's stored PDF is missing or the engine
     *   fails to rewrite it, or [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun updateAsset(id: String, patch: StampAssetPatch) {
        viewer.callCancellable { token -> handle.updateAsset(id, patch, token) }
    }

    /**
     * Removes an asset from its library. An unknown id removes nothing and doesn't throw.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun deleteAsset(id: String) {
        viewer.callCancellable { token -> handle.deleteAsset(id, token) }
    }

    /** Returns the asset's new id (ids carry the library). */
    public suspend fun moveAsset(id: String, libraryId: String): String =
        viewer.callCancellable { token -> handle.moveAsset(id, libraryId, token) }

    /**
     * Copies an asset within its library.
     *
     * @param id the asset to copy.
     * @param label the copy's label; `null` is the original's label with ` copy` after it.
     * @return the copy's id.
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when no asset has that id,
     *   [PdfException.Code.UNSUPPORTED] for a raster asset when the asset engine can't flatten pages,
     *   [PdfException.Code.INVALID_INPUT] when the stored bytes no longer pass the asset checks,
     *   [PdfException.Code.OPERATION_FAILED] when the library's stored PDF is missing or the engine
     *   fails to write the copy, or [PdfException.Code.INSTANCE_CLOSED] after the viewer is
     *   destroyed.
     */
    public suspend fun duplicateAsset(id: String, label: String? = null): String =
        viewer.callCancellable { token -> handle.duplicateAsset(id, label, token) }

    /**
     * Arms the asset: each tap on an empty spot in [document] places it, until [disarm] or another
     * tool. A tap on an annotation selects that.
     */
    public suspend fun arm(assetId: String, document: DocumentInfo, targetWidth: Double? = null) {
        viewer.callCancellable { token -> handle.armAsset(document.id, assetId, targetWidth, token) }
    }

    /** Places the asset with its middle on [center] (page space) and returns the annotation. */
    public suspend fun place(
        assetId: String,
        document: DocumentInfo,
        page: PageRef,
        center: Point,
        targetWidth: Double? = null,
        rotation: Double? = null,
    ): AnnotationRef = viewer.callCancellable { token ->
        handle.placeAsset(document.id, assetId, page, center, targetWidth, rotation, token)
    }

    /**
     * The same placement on every page (`null`) or those listed. Cancelling it stops at the page
     * being stamped: the stamps already placed stay.
     */
    public suspend fun place(
        assetId: String,
        document: DocumentInfo,
        pages: List<PageRef>?,
        center: Point,
        targetWidth: Double? = null,
        rotation: Double? = null,
    ): StampBatchResult = viewer.callCancellable { token ->
        handle.placeAssetOnPages(document.id, assetId, pages, center, targetWidth, rotation, token)
    }

    /**
     * Drops the stamp armed on [document], so the next tap places nothing. If the stamp tool is
     * still active, the tool from before the arm comes back. With nothing armed, nothing changes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun disarm(document: DocumentInfo) {
        viewer.call { handle.disarm(document.id) }
    }

    /**
     * The asset the next tap on [document] places, or `null` when none is armed. An arm the
     * annotation plugin already dropped reads as `null`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the viewer is destroyed.
     */
    public suspend fun armedAsset(document: DocumentInfo): StampAsset? = viewer.call { handle.armedAsset(document.id) }

    /**
     * Imports every library [store] holds and returns their ids. One that
     * fails to import is skipped; a store that throws fails the restore with
     * its [HostException] as a `HostError`.
     */
    public suspend fun restore(store: StampLibraryStore): List<String> =
        viewer.callCancellable { token -> handle.restore(store, token) }

    /**
     * Writes each changed library to [store], except the ids in [except]: one
     * line of store work per library, a burst of changes one save. Runs until
     * [Registration.unregister] (work already asked for still finishes) or
     * until the viewer is destroyed. Dropping the registration keeps it
     * writing, as every [Registration] does.
     */
    public suspend fun persist(store: StampLibraryStore, except: List<String> = emptyList()): Registration =
        Registration(viewer.call { handle.persist(store, except) })

    /**
     * Library, asset and arming changes. Completes when the viewer is
     * destroyed. Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<StampEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : StampEventListener {
                override fun onEvent(event: StampEvent) {
                    channel.trySend(event)
                }
            },
        )
    }
}

/**
 * The viewer's stamp libraries. Throws `unsupported` when the viewer was
 * built without the stamp plugin.
 */
public suspend fun PdfViewer.stamps(): StampCapability = StampCapability(call { host.stamp() }, this)

/**
 * A [StampLibraryStore] over one file per library in [directory], named
 * after the library's id with every character but an ASCII letter or digit
 * percent-encoded, plus `.pdf`. The constructor
 * creates the directory; one it can't create throws `IOException`. A write
 * goes to a temporary file first, synced to the disk, and then replaces the
 * library's file, so a reader sees the old library or the new one, never a
 * partial file. The directory is not synced after the rename, so a power loss
 * right after a write can leave the old library in place. [list] skips a file whose name this store would not have
 * given, so a stray file in the directory never fails a restore. Each call
 * throws [HostException] for a file it can't read, write or delete.
 * @sample com.embedpdf.samples.keepStampLibraries
 * @property directory the folder holding the libraries, one file each.
 */
public class FileStampLibraryStore(public val directory: File) : StampLibraryStore {
    init {
        if (!directory.isDirectory && !directory.mkdirs()) throw IOException("can't create $directory")
    }

    /** Every byte of the id's UTF-8 but an ASCII letter or digit is `%XX`; an ASCII id gets the name the Swift store gives it. */
    private fun file(id: String): File {
        val name = buildString {
            for (byte in id.toByteArray(Charsets.UTF_8)) {
                val char = (byte.toInt() and 0xff).toChar()
                if (char in 'a'..'z' || char in 'A'..'Z' || char in '0'..'9') append(char) else append("%%%02X".format(byte.toInt() and 0xff))
            }
        }
        return directory.resolve("$name.pdf")
    }

    /** The names [file] gives: ASCII letters, digits and `%XX`, then `.pdf`. */
    private val storedName = Regex("[A-Za-z0-9%]*\\.pdf")

    /**
     * Every `.pdf` file in [directory] whose name this store would have given, sorted by file name,
     * with its id read back from the name.
     *
     * @throws HostExceptionFailed when the folder or a file can't be read.
     */
    override fun list(): List<StoredStampLibrary> = hostFailure {
        val files = directory.listFiles() ?: throw IOException("can't list $directory")
        files.filter { it.isFile && storedName.matches(it.name) }
            .sortedBy { it.name }
            .mapNotNull { file -> decodedId(file.nameWithoutExtension)?.let { StoredStampLibrary(it, file.readBytes()) } }
    }

    /**
     * The id a stored name encodes, or `null` for a name this store would
     * not have written: a `%` not followed by two hex digits, a byte encoded
     * that needs no encoding, or bytes that aren't UTF-8.
     */
    private fun decodedId(name: String): String? {
        val bytes = java.io.ByteArrayOutputStream()
        var index = 0
        while (index < name.length) {
            val char = name[index]
            if (char != '%') {
                bytes.write(char.code)
                index += 1
                continue
            }
            val hex = name.substring(index + 1, (index + 3).coerceAtMost(name.length))
            if (hex.length != 2 || !hex.all { it in '0'..'9' || it in 'A'..'F' }) return null
            bytes.write(hex.toInt(16))
            index += 3
        }
        val decoder = Charsets.UTF_8.newDecoder()
            .onMalformedInput(java.nio.charset.CodingErrorAction.REPORT)
            .onUnmappableCharacter(java.nio.charset.CodingErrorAction.REPORT)
        val id = try {
            decoder.decode(java.nio.ByteBuffer.wrap(bytes.toByteArray())).toString()
        } catch (e: java.nio.charset.CharacterCodingException) {
            return null
        }
        // Only the name this store gives the id round-trips.
        return id.takeIf { file(it).nameWithoutExtension == name }
    }

    /**
     * Writes a library's bytes to its file: to a temporary file in [directory] first, synced to the
     * disk, then renamed over the library's file.
     *
     * @throws HostExceptionFailed when the write or the rename fails.
     */
    override fun put(id: String, bytes: ByteArray) {
        hostFailure {
            val target = file(id)
            // A short name of its own: the id's encoding can be up to three
            // times the id, near the file system's name limit already.
            val temporary = File.createTempFile(".stamp-", ".tmp", directory)
            try {
                FileOutputStream(temporary).use { output ->
                    output.write(bytes)
                    output.flush()
                    output.fd.sync()
                }
                if (!temporary.renameTo(target)) throw IOException("can't replace $target")
            } finally {
                temporary.delete()
            }
        }
    }

    /**
     * Removes a library's file. A file that's already gone isn't an error.
     *
     * @throws HostExceptionFailed when the file can't be removed.
     */
    override fun delete(id: String) {
        hostFailure {
            val target = file(id)
            if (target.exists() && !target.delete()) throw IOException("can't delete $target")
        }
    }

    private inline fun <T> hostFailure(body: () -> T): T = try {
        body()
    } catch (e: Exception) {
        throw HostExceptionFailed(e.toString())
    }
}
