package com.embedpdf

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Server order with storage through [SyncStorage]: the suspend adapter over the viewer's
 * storage traits, a file-backed storage an app could ship, and the conformance cases every
 * storage must pass (`runSyncStorageConformance`).
 */
class SyncStorageTest {
    @get:Rule val folder = TemporaryFolder()

    private val config = ViewerConfigBuilder(ViewerConfig(interaction = true, annotation = ""))
        .identity(SyncIdentity("ann"))
        .build()

    private suspend fun PdfViewer.openStored(storage: SyncStorage, options: SyncStorageOptions = SyncStorageOptions()): DocumentInfo =
        open(Fixture.bytes("report"), sync = OpenSync.SERVER, syncStorage = storage, syncStorageOptions = options)

    private suspend fun PdfViewer.square(document: DocumentInfo): AnnotationRef =
        annotations(document).create(AnnotationTest.SQUARE, pages(document)[0].page)

    @Test
    fun anEditIsStoredAndRestoredOnTheNextOpen() = viewerTest {
        val storage = FileSyncStorage(folder.root)
        val viewer = started(config)
        val document = viewer.openStored(storage)
        assertEquals("ann", storage.scopes.single().userId)
        val sync = viewer.serverSync(document)
        val recovery = checkNotNull(sync.recovery()) { "a stored document has a recovery" }
        assertEquals(SyncRecoveryState.ACTIVE, recovery.status().state)
        viewer.square(document)
        val waiting = sync.pending().single()
        viewer.destroy()

        // A new viewer over the same files: the edit the server never answered is back.
        val again = started(config)
        val reopened = again.openStored(FileSyncStorage(folder.root))
        val restored = again.serverSync(reopened)
        assertEquals(listOf(waiting.submissionId), restored.pending().map { it.submissionId })
        assertEquals(1, again.annotations(reopened).list().size)
        again.destroy()
    }

    @Test
    fun aDocumentWithoutStorageHasNoRecovery() = viewerTest {
        val viewer = started(config)
        val document = viewer.open(Fixture.bytes("report"), sync = OpenSync.SERVER)
        assertNull(viewer.serverSync(document).recovery())
        viewer.destroy()
    }

    /**
     * A commit that fails twice leaves the edit waiting for a decision while a failure flow is
     * collected; [SyncRecovery.retry] stores the same update, and the edit goes through.
     */
    @Test
    fun aFailedCommitWaitsAndRetryStoresIt() = viewerTest {
        val storage = FileSyncStorage(folder.root)
        val viewer = started(config)
        val document = viewer.openStored(storage)
        val sync = viewer.serverSync(document)
        val recovery = checkNotNull(sync.recovery())
        val failures = subscribed(recovery.failureFlow)
        // The subscription is in once a call after it has answered.
        recovery.status()
        storage.failCommits = true
        val edit = async(start = CoroutineStart.UNDISPATCHED) { viewer.square(document) }
        assertEquals(SyncFailureOutcome.UNKNOWN, withTimeout(10_000) { failures.nextMapped { it } })
        val failed = recovery.status()
        assertEquals(SyncRecoveryState.FAILED, failed.state)
        assertTrue(failed.canRetry)
        assertTrue(storage.failedCommits >= 2)
        delay(100)
        assertFalse("the edit waits for the decision", edit.isCompleted)
        storage.failCommits = false
        recovery.retry()
        assertNotNull(withTimeout(10_000) { edit.await() })
        assertEquals(SyncRecoveryState.ACTIVE, recovery.status().state)
        assertEquals(1, sync.pending().size)
        viewer.destroy()
    }

    /** Reads [SyncRecovery.status] until it is in [state], for up to ten seconds. */
    private suspend fun SyncRecovery.reaches(state: SyncRecoveryState): SyncRecoveryStatus = withTimeout(10_000) {
        var status = status()
        while (status.state != state) {
            delay(10)
            status = status()
        }
        status
    }

    /**
     * A `STALE` commit drops the batch: another writer holds the slot, so nothing is left to
     * retry. The edit is refused before anything is written, recovery goes to `REOPEN`, and the
     * file and the slot keep no trace of it.
     */
    @Test
    fun aStaleCommitRefusesTheEditAndLeavesTheDocumentAsItWas() = viewerTest {
        val storage = FileSyncStorage(folder.root)
        val viewer = started(config)
        val document = viewer.openStored(storage)
        val recovery = checkNotNull(viewer.serverSync(document).recovery())
        assertEquals(0, viewer.annotations(document).list().size)
        storage.nextCommits.add { SyncCommitOutcome.STALE }
        withTimeout(10_000) { expectCode(PdfException.Code.RECOVERY_REQUIRED) { viewer.square(document) } }
        val status = recovery.status()
        assertEquals(SyncRecoveryState.REOPEN, status.state)
        assertFalse(status.canRetry)
        assertEquals(1, storage.attempts.size)
        expectCode(PdfException.Code.NO_STORAGE_RETRY) { recovery.retry() }
        assertEquals("the PDF is unchanged", 0, viewer.annotations(document).list().size)
        viewer.destroy()

        // The slot and the file as they were: no annotation, nothing waiting.
        val again = started(config)
        val reopened = again.openStored(FileSyncStorage(folder.root))
        assertEquals(0, again.annotations(reopened).list().size)
        assertEquals(0, again.serverSync(reopened).pending().size)
        again.destroy()
    }

    /**
     * A commit answered `ABORTED`, and its automatic retry too: recovery goes to `RETRYING`
     * for the retry, then `FAILED`. With the failure flow collected the edit waits for
     * [SyncRecovery.retry] instead of being refused; the retry stores the same batch, and the
     * annotation is there once throughout.
     */
    @Test
    fun anAbortedCommitRetriesThenFailsAndRetryStoresTheSameBatch() = viewerTest {
        val storage = FileSyncStorage(folder.root)
        val viewer = started(config)
        val document = viewer.openStored(storage)
        val sync = viewer.serverSync(document)
        val recovery = checkNotNull(sync.recovery())
        val failures = subscribed(recovery.failureFlow)
        recovery.status()
        val second = CompletableDeferred<Unit>()
        storage.nextCommits.add { SyncCommitOutcome.ABORTED }
        storage.nextCommits.add {
            second.await()
            SyncCommitOutcome.ABORTED
        }
        val edit = async(start = CoroutineStart.UNDISPATCHED) { viewer.square(document) }
        withTimeout(10_000) { while (storage.attempts.size < 2) delay(10) }
        assertEquals(SyncRecoveryState.RETRYING, recovery.status().state)
        second.complete(Unit)
        assertEquals(SyncFailureOutcome.ABORTED, withTimeout(10_000) { failures.nextMapped { it } })
        assertTrue(recovery.reaches(SyncRecoveryState.FAILED).canRetry)
        assertFalse("the edit waits for the decision", edit.isCompleted)
        assertEquals("the waiting edit is in the PDF once", 1, viewer.annotations(document).list().size)
        recovery.retry()
        assertNotNull(withTimeout(10_000) { edit.await() })
        assertEquals(SyncRecoveryState.ACTIVE, recovery.status().state)
        assertEquals("the retry made no second edit", 1, viewer.annotations(document).list().size)
        assertEquals(1, sync.pending().size)
        assertEquals(3, storage.attempts.size)
        assertEquals("one generation", 1, storage.attempts.map { it.generation }.toSet().size)
        assertTrue("every attempt is the same batch", storage.attempts.all { it == storage.attempts[0] })
        viewer.destroy()
    }

    /**
     * A commit that runs past `storageTimeoutMs` is `UNKNOWN`: its automatic retry times out
     * too, recovery goes `RETRYING`, then `FAILED`, and [SyncRecovery.retry] stores the batch the
     * first attempt sent, without making the edit again.
     */
    @Test
    fun aCommitPastTheStorageTimeoutRetriesThenFailsAndRetryStoresTheSameBatch() = viewerTest {
        val storage = FileSyncStorage(folder.root)
        val viewer = started(config)
        val document = viewer.openStored(storage, SyncStorageOptions(storageTimeoutMs = 300u))
        val sync = viewer.serverSync(document)
        val recovery = checkNotNull(sync.recovery())
        val failures = subscribed(recovery.failureFlow)
        recovery.status()
        repeat(2) {
            storage.nextCommits.add {
                delay(60_000)
                null
            }
        }
        val edit = async(start = CoroutineStart.UNDISPATCHED) { viewer.square(document) }
        withTimeout(10_000) { while (storage.attempts.size < 2) delay(10) }
        assertEquals(SyncRecoveryState.RETRYING, recovery.status().state)
        assertEquals(SyncFailureOutcome.UNKNOWN, withTimeout(10_000) { failures.nextMapped { it } })
        assertTrue(recovery.reaches(SyncRecoveryState.FAILED).canRetry)
        assertFalse("the edit waits for the decision", edit.isCompleted)
        assertEquals("the waiting edit is in the PDF once", 1, viewer.annotations(document).list().size)
        recovery.retry()
        assertNotNull(withTimeout(10_000) { edit.await() })
        assertEquals(SyncRecoveryState.ACTIVE, recovery.status().state)
        assertEquals("the retry made no second edit", 1, viewer.annotations(document).list().size)
        assertEquals(1, sync.pending().size)
        assertEquals(3, storage.attempts.size)
        assertEquals("one generation", 1, storage.attempts.map { it.generation }.toSet().size)
        assertTrue("every attempt is the same batch", storage.attempts.all { it == storage.attempts[0] })
        viewer.destroy()
    }

    /** A checkpoint the bindings can't encode fails the open at once, not at the storage's deadline. */
    @Test
    fun aCheckpointWithHalfASurrogatePairFailsTheOpen() = viewerTest {
        val files = FileSyncStorage(folder.newFolder("half"))
        started(config).let { viewer ->
            viewer.square(viewer.openStored(files))
            viewer.destroy()
        }
        val broken = object : SyncStorage {
            override suspend fun acquire(scope: SyncCheckpointScope): SyncStorageSession? {
                val session = files.acquire(scope) ?: return null
                return object : SyncStorageSession by session {
                    override suspend fun load(): SyncCheckpoint? = session.load()?.copy(format = "\uD83D")
                }
            }
        }
        val viewer = started(config)
        val began = System.nanoTime()
        expectCode(PdfException.Code.STORAGE_UNAVAILABLE) { viewer.openStored(broken) }
        val took = (System.nanoTime() - began) / 1_000_000
        assertTrue("took $took ms", took < 5_000)
        viewer.destroy()
    }

    @Test
    fun aStorageThatThrowsFailsTheOpenWithStorageUnavailable() = viewerTest {
        val viewer = started(config)
        val throwing = object : SyncStorage {
            override suspend fun acquire(scope: SyncCheckpointScope): SyncStorageSession? =
                throw java.io.IOException("the disk is gone")
        }
        expectCode(PdfException.Code.STORAGE_UNAVAILABLE) { viewer.openStored(throwing) }
        viewer.destroy()
    }

    @Test
    fun aSlotAnotherWriterHoldsFailsTheOpenWithStorageBusy() = viewerTest {
        val storage = FileSyncStorage(folder.root)
        val viewer = started(config)
        viewer.openStored(storage)
        expectCode(PdfException.Code.STORAGE_BUSY) { viewer.openStored(storage) }
        viewer.destroy()
    }

    @Test
    fun storageNeedsAnIdentity() = viewerTest {
        val viewer = started(ViewerConfig(interaction = true, annotation = ""))
        expectCode(PdfException.Code.INVALID_INPUT) { viewer.openStored(FileSyncStorage(folder.root)) }
        viewer.destroy()
    }

    // ── conformance (runSyncStorageConformance), over the file-backed storage ──

    private val scope = SyncCheckpointScope(SyncBase("a".repeat(64), 2048uL, null), "ann")

    private fun claim(generation: String = "g1") =
        SyncStorageBatch(version = 1u, owner = "writer", generation = generation, expected = null, changes = null)

    private fun batch(owner: String, expected: String, generation: String, changes: SyncCheckpointChanges?) =
        SyncStorageBatch(version = 1u, owner = owner, generation = generation, expected = expected, changes = changes)

    private fun changes(
        effective: List<SyncCheckpointEntry> = emptyList(),
        keptAside: List<SyncCheckpointEntry> = emptyList(),
        pending: List<SyncStoredSubmissionEntry> = emptyList(),
        resources: List<SyncResource> = emptyList(),
        released: List<String> = emptyList(),
    ) = SyncCheckpointChanges(effective, keptAside, pending, resources, released)

    /** `deletion(name)`: a deleted annotation `name` on page 3, by `ann`, at revision [n]. */
    private fun deletion(name: String, n: Int = 1) = SyncRecord(
        key = null,
        deleted = true,
        json = """{"type":"annotation","key":{"kind":"named","page":{"kind":"objectNumber","objectNumber":3},"name":"$name"},""" +
            """"rev":{"n":$n,"session":"writer"},"data":null,""" +
            """"owner":{"userId":"ann","author":null,"groupId":null,"createdBy":null},"resources":{}}""",
    )

    private fun submission(id: String, position: Long, row: SyncRecord) = StoredSyncSubmission(
        position.toULong(),
        id,
        """{"format":"embedpdf/sync-change","version":1,"base":{"sha256":"${"a".repeat(64)}","sizeBytes":2048},""" +
            """"opId":"$id","records":[${row.json}],"resources":[]}""",
    )

    private suspend fun reserve(storage: SyncStorage): SyncStorageSession =
        checkNotNull(storage.acquire(scope)) { "an exclusive storage session" }

    /** `exclusive claim, idempotent retry, stale generation and owner`. */
    @Test
    fun exclusiveClaimIdempotentRetryStaleGenerationAndOwner() = runBlocking {
        val store = FileSyncStorage(folder.newFolder("claims"))
        val first = reserve(store)
        assertNull("a new slot is absent", first.load())
        assertNull("a second writer must not acquire a held slot", store.acquire(scope))
        assertEquals(SyncCommitOutcome.STORED, first.commit(claim()))
        assertEquals("a repeated claim is stored", SyncCommitOutcome.STORED, first.commit(claim()))
        assertEquals(SyncCommitOutcome.STALE, first.commit(claim(generation = "stale")))
        first.release()

        val next = reserve(store)
        assertEquals("g1", next.load()?.generation)
        assertEquals(SyncCommitOutcome.STORED, next.commit(batch("next", "g1", "g2", null)))
        assertEquals("an edit by another owner", SyncCommitOutcome.STALE, next.commit(batch("writer", "g2", "g3", changes())))
        assertEquals("g2", next.load()?.generation)
        next.release()
    }

    /** `updates keep insertion order, removals append on reinsertion and submissions keep their positions`. */
    @Test
    fun updatesKeepInsertionOrderRemovalsAppendOnReinsertionAndSubmissionsKeepTheirPositions() = runBlocking {
        val store = FileSyncStorage(folder.newFolder("order"))
        val (z, a) = deletion("z") to deletion("a")
        val newZ = deletion("z", n = 2)
        val (zk, ak) = "named:3:z" to "named:3:a"
        val (first, second) = submission("z", 3, z) to submission("a", 7, a)
        val id = "sha256-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        val resource = SyncResource(id, byteArrayOf(97, 98, 99))
        val initial = batch(
            "writer", "g1", "g2",
            changes(
                effective = listOf(SyncCheckpointEntry(zk, z), SyncCheckpointEntry(ak, a)),
                pending = listOf(SyncStoredSubmissionEntry("z", first), SyncStoredSubmissionEntry("a", second)),
                resources = listOf(resource),
            ),
        )

        val session = reserve(store)
        assertEquals(SyncCommitOutcome.STORED, session.commit(claim()))
        assertEquals(SyncCommitOutcome.STORED, session.commit(initial))
        assertEquals("a retried batch is stored", SyncCommitOutcome.STORED, session.commit(initial))
        val replaced = changes(effective = listOf(SyncCheckpointEntry(zk, newZ)), keptAside = listOf(SyncCheckpointEntry(zk, z)))
        assertEquals(SyncCommitOutcome.STORED, session.commit(batch("writer", "g2", "g3", replaced)))
        session.release()

        val reopened = reserve(store)
        val loaded = checkNotNull(reopened.load())
        assertEquals("g3", loaded.generation)
        assertEquals(scope.base, loaded.base)
        assertEquals("ann", loaded.userId)
        assertEquals(listOf(newZ.json, a.json), loaded.effective.map { it.json })
        assertEquals(listOf(z.json), loaded.keptAside.map { it.json })
        assertEquals(listOf(first, second), loaded.pending)
        assertEquals(listOf(id), loaded.resources.map { it.id })
        assertEquals(listOf<Byte>(97, 98, 99), loaded.resources.single().bytes.toList())
        assertEquals(SyncCommitOutcome.STORED, reopened.commit(batch("resumed", "g3", "g4", null)))
        val removed = changes(
            effective = listOf(SyncCheckpointEntry(zk, null)),
            keptAside = listOf(SyncCheckpointEntry(zk, null)),
            pending = listOf(SyncStoredSubmissionEntry("z", null)),
            released = listOf(id),
        )
        assertEquals(SyncCommitOutcome.STORED, reopened.commit(batch("resumed", "g4", "g5", removed)))
        assertEquals(SyncCommitOutcome.STORED, reopened.commit(batch("resumed", "g5", "g6", changes(effective = listOf(SyncCheckpointEntry(zk, z))))))
        val last = checkNotNull(reopened.load())
        assertEquals("g6", last.generation)
        assertEquals("a removed key comes back last", listOf(a.json, z.json), last.effective.map { it.json })
        assertEquals(emptyList<SyncRecord>(), last.keptAside)
        assertEquals(listOf(second), last.pending)
        assertTrue("a released resource is gone", last.resources.isEmpty())
        reopened.release()
    }
}
