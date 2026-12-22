package com.embedpdf

import java.io.File
import java.io.ObjectInputStream
import java.io.ObjectOutputStream
import java.io.Serializable

/**
 * A [SyncStorage] that keeps each slot in a file of its own under [directory], the way an app
 * keeps checkpoints on disk: a slot survives the viewer, and a second storage over the same
 * directory reads what the first wrote.
 *
 * Reservations are held in memory, one writer per slot. [failCommits] makes every commit of
 * an edit throw, as a full disk would; a claim still goes through, so a document opens.
 * [nextCommits] decides the next commits of an edit one at a time, and [attempts] keeps every
 * batch with changes the storage was asked to commit.
 */
class FileSyncStorage(private val directory: File) : SyncStorage {
    /** Commits with changes throw while this is set. */
    @Volatile var failCommits: Boolean = false

    /** How many commits of an edit failed. */
    @Volatile var failedCommits: Int = 0

    /**
     * One commit of an edit, decided by the test: an outcome to answer without storing, or
     * `null` to store as usual. It may suspend, as a slow disk does; the viewer cancels it at
     * `storageTimeoutMs`.
     */
    fun interface CommitStep {
        suspend fun decide(): SyncCommitOutcome?
    }

    /** The steps the next commits of an edit take, first first; an empty queue stores. */
    val nextCommits: java.util.concurrent.ConcurrentLinkedQueue<CommitStep> = java.util.concurrent.ConcurrentLinkedQueue()

    /** Every batch with changes a commit was asked to store, in order. */
    val attempts: MutableList<SyncStorageBatch> = java.util.Collections.synchronizedList(mutableListOf())

    /** The scopes every acquire asked for, in order. */
    val scopes: MutableList<SyncCheckpointScope> = java.util.Collections.synchronizedList(mutableListOf())

    private val held = HashSet<String>()

    override suspend fun acquire(scope: SyncCheckpointScope): SyncStorageSession? {
        scopes.add(scope)
        val slot = slotName(scope)
        synchronized(held) {
            if (!held.add(slot)) return null
        }
        return Session(scope, directory.resolve(slot))
    }

    private fun slotName(scope: SyncCheckpointScope): String =
        listOf(scope.base.sha256, scope.base.sizeBytes.toString(), scope.base.layerSha256 ?: "-", scope.userId)
            .joinToString("_") { part -> part.map { if (it.isLetterOrDigit()) it else '_' }.joinToString("") }

    private inner class Session(private val scope: SyncCheckpointScope, private val file: File) : SyncStorageSession {
        private var released = false

        override suspend fun load(): SyncCheckpoint? = synchronized(this) {
            check(!released) { "load after release" }
            read()?.checkpoint(scope)
        }

        override suspend fun commit(batch: SyncStorageBatch): SyncCommitOutcome {
            if (batch.changes != null) {
                attempts.add(batch)
                nextCommits.poll()?.decide()?.let { return it }
            }
            return store(batch)
        }

        private fun store(batch: SyncStorageBatch): SyncCommitOutcome = synchronized(this) {
            check(!released) { "commit after release" }
            val changes = batch.changes
            if (changes != null && failCommits) {
                failedCommits++
                throw java.io.IOException("no space left on device")
            }
            val slot = read()
            if (slot != null && slot.version != batch.version.toLong()) return SyncCommitOutcome.STALE
            if (slot?.generation != batch.expected) {
                // A retry of what is installed is stored; anything else lost the race.
                val retried = slot != null && slot.generation == batch.generation && slot.owner == batch.owner
                return if (retried) SyncCommitOutcome.STORED else SyncCommitOutcome.STALE
            }
            if (changes != null && slot != null && slot.owner != batch.owner) return SyncCommitOutcome.STALE
            val next = (slot ?: Slot(batch.version.toLong())).copyOf()
            next.owner = batch.owner
            next.generation = batch.generation
            if (changes != null) {
                changes.effective.forEach { next.effective.put(it.key, it.record?.json) }
                changes.keptAside.forEach { next.keptAside.put(it.key, it.record?.json) }
                changes.pending.forEach { entry ->
                    next.pending.put(entry.key, entry.submission?.let { Stored(it.position.toLong(), it.submissionId, it.changeJson) })
                }
                changes.resources.forEach { next.resources[it.id] = it.bytes }
                changes.released.forEach { next.resources.remove(it) }
            }
            write(next)
            SyncCommitOutcome.STORED
        }

        override fun release() {
            synchronized(this) { released = true }
            synchronized(held) { held.remove(file.name) }
        }

        private fun read(): Slot? =
            if (!file.isFile) null else ObjectInputStream(file.inputStream()).use { it.readObject() as Slot }

        private fun write(slot: Slot) {
            val temporary = File(file.path + ".part")
            ObjectOutputStream(temporary.outputStream()).use { it.writeObject(slot) }
            check(temporary.renameTo(file)) { "could not install $file" }
        }
    }

    /** One stored submission, as plain values. */
    private data class Stored(val position: Long, val submissionId: String, val changeJson: String) : Serializable

    /**
     * One slot as plain values. The tables are insertion-ordered maps: a key written again keeps
     * its place, a removed key comes back last, and a removal is a key with no value, dropped
     * before the slot is read back.
     */
    private class Slot(val version: Long) : Serializable {
        var owner: String = ""
        var generation: String = ""
        val effective = LinkedHashMap<String, String?>()
        val keptAside = LinkedHashMap<String, String?>()
        val pending = LinkedHashMap<String, Stored?>()
        val resources = LinkedHashMap<String, ByteArray>()

        fun copyOf(): Slot = Slot(version).also { copy ->
            copy.owner = owner
            copy.generation = generation
            copy.effective.putAll(effective)
            copy.keptAside.putAll(keptAside)
            copy.pending.putAll(pending)
            copy.resources.putAll(resources)
        }.also { it.compact() }

        /** Removed rows leave the maps, so a key written again goes to the end. */
        private fun compact() {
            effective.values.removeAll { it == null }
            keptAside.values.removeAll { it == null }
            pending.values.removeAll { it == null }
        }

        fun checkpoint(scope: SyncCheckpointScope): SyncCheckpoint {
            val copy = copyOf()
            return SyncCheckpoint(
                format = "embedpdf/sync-checkpoint",
                version = version.toUInt(),
                base = scope.base,
                userId = scope.userId,
                generation = generation,
                effective = copy.effective.values.map { row(it!!) },
                keptAside = copy.keptAside.values.map { row(it!!) },
                pending = copy.pending.values.map { StoredSyncSubmission(it!!.position.toULong(), it.submissionId, it.changeJson) },
                resources = copy.resources.map { (id, bytes) -> SyncResource(id, bytes) },
            )
        }

        companion object {
            private const val serialVersionUID = 1L
        }
    }

    private companion object {
        /** A stored row: only its JSON crosses back. */
        fun row(json: String): SyncRecord = SyncRecord(key = null, deleted = false, json = json)
    }
}
