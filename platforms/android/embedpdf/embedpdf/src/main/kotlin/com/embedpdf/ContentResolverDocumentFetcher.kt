package com.embedpdf

import android.content.ContentResolver
import android.net.Uri
import java.io.FileNotFoundException
import java.io.InputStream
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/**
 * A transport for `content:`, `file:` and `android.resource:` document sources,
 * read through a [ContentResolver]: what a document picker or a share intent
 * hands an app. Every other scheme goes to [fallback].
 *
 * A missing source or a null stream fails with `not-found`. A provider's
 * `SecurityException` fails with `operation-failed`. Reading runs on a background
 * thread. Cancelling closes the stream, and the open fails with `operation-cancelled`.
 * @sample com.embedpdf.samples.openContentUri
 */
public class ContentResolverDocumentFetcher(
    private val resolver: ContentResolver,
    private val fallback: DocumentFetcher = HttpDocumentFetcher(),
) : DocumentFetcher {
    /**
     * Reads [url] through the resolver on a background thread and answers
     * [completion] once, with status 200 and the whole stream. A scheme the
     * resolver doesn't handle goes to `fallback` unchanged.
     *
     * The viewer calls this; you don't. A missing source, or one the
     * provider has no stream for, fails with `not-found`; a cancelled read
     * with `operation-cancelled`; any other error, such as a provider's
     * `SecurityException`, as [HostFailure] maps it.
     *
     * @param url the document's address, as the caller passed it to
     *   [PdfViewer.open].
     * @return a handle that closes the stream. The viewer cancels it when the
     *   loading tab closes.
     */
    override fun fetch(url: String, completion: DocumentFetchCompletion): DocumentFetchCancellation {
        val uri = Uri.parse(url)
        if (uri.scheme !in schemes) return fallback.fetch(url, completion)
        val read = Read()
        fetchThreads.execute {
            try {
                val stream = resolver.openInputStream(uri)
                    ?: throw FileNotFoundException("The content provider has no stream for $url.")
                read.stream.set(stream)
                if (read.cancelled.get()) stream.close()
                val bytes = stream.use { readChecking(it, read.cancelled) }
                completion.finish(200u, bytes)
            } catch (e: Throwable) {
                // An `Error` too (a source too large for memory fails the open
                // rather than the thread); the first answer wins.
                completion.failWith(
                    when {
                        read.cancelled.get() ->
                            HostFailure(name = "AbortError", code = "operation-cancelled", detail = "operation cancelled")
                        e is FileNotFoundException ->
                            HostFailure(name = "FileNotFoundException", code = "not-found", detail = readable(e))
                        else -> HostFailure(e)
                    },
                )
            }
        }
        return read
    }

    private class Read : DocumentFetchCancellation {
        val cancelled = AtomicBoolean(false)
        val stream = AtomicReference<InputStream?>(null)

        override fun cancel() {
            cancelled.set(true)
            try {
                stream.get()?.close()
            } catch (_: Exception) {
                // The read fails on the closed stream and answers the completion.
            }
        }
    }

    private companion object {
        val schemes = setOf(ContentResolver.SCHEME_CONTENT, ContentResolver.SCHEME_FILE, ContentResolver.SCHEME_ANDROID_RESOURCE)
    }
}
