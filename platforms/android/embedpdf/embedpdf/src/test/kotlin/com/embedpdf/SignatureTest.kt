package com.embedpdf

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.util.concurrent.FutureTask
import kotlin.concurrent.thread

class SignatureTest {
    data class Opened(val viewer: PdfViewer, val document: DocumentInfo, val signatures: SignatureCapability)

    private suspend fun opened(fixture: String, signer: Boolean = true, mode: SignatureMode? = null): Opened {
        val viewer = started(
            ViewerConfig(interaction = true, annotation = "", form = FormConfig(), signature = SignatureConfig(mode = mode)),
        )
        if (signer) viewer.setSigner(TestSigner())
        val document = viewer.open(Fixture.bytes(fixture))
        val signatures = viewer.signatures(document)
        signatures.refresh()
        return Opened(viewer, document, signatures)
    }

    private suspend fun unsignedField(signatures: SignatureCapability): FormFieldRef = signatures.unsignedFields().first().field

    /**
     * `sign`'s input with the artwork as its mark: the appearance the engine
     * draws into the widget. A signing without one is refused by the engine.
     */
    private fun signInput(field: FormFieldRef): SignatureSignInput =
        SignatureSignInput(field = field, mark = SignatureMarkSource(Fixture.bytes("signature_artwork")))

    /**
     * `finish` (D-2): with no mark drawn the field is missing and nothing is
     * signed; with a mark drawn the same call seals it, and `canFinish` goes
     * from true to false.
     */
    @Test
    fun finishListsAMarklessFieldThenSealsIt() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        assertTrue(signatures.canFinish())
        val field = unsignedField(signatures)
        val incomplete = signatures.finish() as SignatureFinishResultIncomplete
        assertEquals(listOf(field), incomplete.missing.map { it.fieldRef })
        assertTrue(incomplete.invalid.isEmpty())
        assertNull(signatures.pending())
        assertTrue(signatures.signatures().none { it.signed })
        signatures.fill(field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
        val signed = signatures.finish() as SignatureFinishResultSigned
        assertEquals(field, signed.field)
        assertTrue(signed.result.signature.signed)
        assertFalse(signatures.canFinish())
        viewer.destroy()
    }

    /** Without a key, `finish` throws before it writes anything. */
    @Test
    fun finishWithoutAKeyThrowsInvalidInput() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        val field = unsignedField(signatures)
        signatures.fill(field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
        expectCode(PdfException.Code.INVALID_INPUT) { signatures.finish() }
        assertTrue(signatures.signatures().none { it.signed })
        viewer.destroy()
    }

    private data class HeldFinish(
        val viewer: PdfViewer,
        val signatures: SignatureCapability,
        val signer: TestSigner,
        val finishing: Deferred<SignatureFinishResult>,
        val answer: Pair<ByteArray, SignatureSignCompletion>,
    )

    private suspend fun CoroutineScope.heldFinish(): HeldFinish {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        val signer = TestSigner()
        val held = HeldSigner(signer)
        viewer.setSigner(held)
        val field = unsignedField(signatures)
        signatures.fill(field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
        val finishing = async { signatures.finish() }
        val answer = withTimeout(10_000) { held.held.receive() }
        return HeldFinish(viewer, signatures, signer, finishing, answer)
    }

    private suspend fun assertFinishSealsNothing(held: HeldFinish) {
        val (_, signatures, _, finishing) = held
        try {
            finishing.await()
            fail("expected the finish to be cancelled")
        } catch (e: CancellationException) {
            assertTrue(finishing.isCancelled)
        }
        signatures.refresh()
        assertTrue(signatures.signatures().none { it.signed })
        assertNull(signatures.pending())
        assertTrue(signatures.canFinish())
    }

    /**
     * A `finish` cancelled while the signer is held, as a PIN prompt holds
     * it, throws the caller's `CancellationException` and seals nothing,
     * even when the signer answers before the caller runs again.
     */
    @Test
    fun aFinishCancelledWhileTheSignerIsHeldSealsNothing() = viewerTest {
        val held = heldFinish()
        try {
            val (message, completion) = held.answer
            held.finishing.cancel()
            completion.finish(held.signer.sign(message))
            assertFinishSealsNothing(held)
        } finally {
            held.viewer.destroy()
        }
    }

    /**
     * A `finish` cancelled from another thread while the signer is held seals
     * nothing, even when that thread answers the signer before the caller's
     * coroutine runs again.
     */
    @Test
    fun aFinishCancelledFromAnotherThreadSealsNothing() = viewerTest {
        val held = heldFinish()
        try {
            val (message, completion) = held.answer
            val answer = FutureTask<Unit> {
                held.finishing.cancel()
                completion.finish(held.signer.sign(message))
            }
            thread { answer.run() }
            answer.get()
            assertFinishSealsNothing(held)
        } finally {
            held.viewer.destroy()
        }
    }

    /**
     * A `sign` cancelled while the signer is held seals nothing, even when
     * the signer answers before the caller runs again, and leaves nothing
     * pending: the field can be signed afterwards.
     */
    @Test
    fun aSigningCancelledWhileTheSignerIsHeldSealsNothing() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        try {
            val signer = TestSigner()
            val held = HeldSigner(signer)
            viewer.setSigner(held)
            val field = unsignedField(signatures)
            val signing = async { signatures.sign(signInput(field)) }
            val (message, completion) = withTimeout(10_000) { held.held.receive() }
            signing.cancel()
            completion.finish(signer.sign(message))
            signing.join()
            assertTrue(signing.isCancelled)
            signatures.refresh()
            assertTrue(signatures.signatures().none { it.signed })
            assertNull(signatures.pending())
            viewer.setSigner(signer)
            assertTrue(signatures.sign(signInput(field)).signature.signed)
        } finally {
            viewer.destroy()
        }
    }

    /**
     * A `fill` that has started and is cancelled before it writes draws
     * nothing, and the field can be filled afterwards. A signing queued
     * behind the fill holds the kernel thread while the fill is cancelled.
     */
    @Test
    fun aFillCancelledWhileTheKernelIsHeldDrawsNothing() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val first = KernelHoldingSigner()
        val second = KernelHoldingSigner()
        try {
            val field = unsignedField(signatures)
            val mark = SignatureMarkSource(Fixture.bytes("signature_artwork"))
            // No field has this name, so neither signing writes anything.
            val nowhere = SignatureSignInput(field = FormFieldRefFqn("no such field"))
            val ahead = async { runCatching { signatures.sign(nowhere, first) } }
            withTimeout(10_000) { first.holding.await() }
            // The calls reach the kernel's queue from other threads: the
            // waits keep them in this order.
            val filling = async { signatures.fill(field, mark) }
            delay(200)
            val behind = async { runCatching { signatures.sign(nowhere, second) } }
            delay(200)
            first.release()
            withTimeout(10_000) { second.holding.await() }
            filling.cancel()
            second.release()
            filling.join()
            assertTrue(filling.isCancelled)
            assertTrue(ahead.await().isFailure)
            assertTrue(behind.await().isFailure)
            // `finish` lists a field with no mark as missing.
            val incomplete = signatures.finish() as SignatureFinishResultIncomplete
            assertEquals(listOf(field), incomplete.missing.map { it.fieldRef })
            signatures.fill(field, mark)
            assertTrue(signatures.finish() is SignatureFinishResultSigned)
        } finally {
            first.release()
            second.release()
            viewer.destroy()
        }
    }

    @Test
    fun twoApprovalsAreListed() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        assertEquals(2, signatures.signatures().size)
        assertEquals(SignatureModificationLevel.ANNOTATE, signatures.protection()?.judged)
        assertEquals(3, signatures.snapshot()?.revisions?.size)
        viewer.destroy()
    }

    @Test
    fun aCertificationIsNamed() = viewerTest {
        val (viewer, _, signatures) = opened("signed_certified")
        assertEquals(2.toUByte(), signatures.protection()?.certification?.permission?.toUByte())
        viewer.destroy()
    }

    @Test
    fun aFieldSignsAndValidatesUntrusted() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        val done = signatures.sign(signInput(field))
        assertTrue(done.signature.signed)
        assertEquals(SignatureCompletionStatus.COMPLETED, done.status)
        val verdict = signatures.validate(field)
        assertEquals(SignatureIntegrity.VALID, verdict.integrity)
        assertEquals(SignatureSummary.VALID_UNTRUSTED, verdict.summary)
        viewer.destroy()
    }

    @Test
    fun withoutAnchorsASignatureIsValidUntrusted() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        val verdicts = signatures.validate()
        assertFalse(verdicts.isEmpty())
        assertTrue(verdicts.all { it.summary != SignatureSummary.VALID })
        viewer.destroy()
    }

    @Test
    fun theTestCertificateAsAnAnchorIsTrusted() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val certificate = java.security.cert.CertificateFactory.getInstance("X.509")
            .generateCertificate(TestKeys.certificate.inputStream()) as java.security.cert.X509Certificate
        viewer.setTrust(TrustAnchors(listOf(certificate)))
        val field = unsignedField(signatures)
        signatures.sign(signInput(field))
        val verdict = signatures.validate(field)
        assertEquals(SignatureTrustStatus.TRUSTED, verdict.trust)
        assertEquals(SignatureSummary.VALID, verdict.summary)
        viewer.destroy()
    }

    @Test
    fun aCancelledSignerLeavesNothingPending() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        viewer.setSigner(CancellingSigner())
        val field = unsignedField(signatures)
        expectCode(PdfException.Code.OPERATION_CANCELLED) { signatures.sign(signInput(field)) }
        assertNull(signatures.pending())
        assertFalse(signatures.isBusy())
        viewer.destroy()
    }

    @Test
    fun aVisualFillNeedsNoSigner() = viewerTest {
        // The host's key is a function over the viewer's signer, so the mode
        // is `SIGN` unless the config asks for `VISUAL`.
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false, mode = SignatureMode.VISUAL)
        assertEquals(SignatureMode.VISUAL, signatures.mode())
        // Without a signer the field still may be filled with a mark.
        val field = unsignedField(signatures)
        assertTrue(signatures.canFill(field))
        signatures.fill(field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
        signatures.clearField(field)
        viewer.destroy()
    }

    @Test
    fun settingASignerTurnsSigningOn() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        // `canSign(field)` is the session's permission (`doc.sign`); the
        // signer decides the mode. Without one a signing is refused
        // `invalid-input`, with one it seals.
        val field = unsignedField(signatures)
        assertEquals(SignatureMode.SIGN, signatures.mode())
        expectCode(PdfException.Code.INVALID_INPUT) { signatures.sign(signInput(field)) }
        viewer.setSigner(TestSigner())
        assertTrue(signatures.canSign(field))
        assertEquals(SignatureCompletionStatus.COMPLETED, signatures.sign(signInput(field)).status)
        viewer.destroy()
    }

    @Test
    fun aStampMarkFillsAField() = viewerTest {
        val viewer = started(
            ViewerConfig(interaction = true, annotation = "", form = FormConfig(), stamp = StampConfig(), signature = SignatureConfig()),
        )
        val stamps = viewer.stamps()
        val library = stamps.importLibrary(
            Fixture.bytes("signature_artwork"),
            StampImportOptions(kind = StampAssetKind.SIGNATURE, libraryKind = "signatures"),
        )
        val asset = stamps.assets(StampAssetFilter(libraryId = library)).first()
        val document = viewer.open(Fixture.bytes("unsigned_sigfield"))
        val signatures = viewer.signatures(document)
        signatures.refresh()
        signatures.fill(unsignedField(signatures), SignatureMarkAsset(asset.id))
        viewer.destroy()
    }

    @Test
    fun aFreeMarkIsAStamp() = viewerTest {
        val (viewer, document, signatures) = opened("unsigned_sigfield", signer = false)
        val page = viewer.pages(document)[0].page
        val result = signatures.place(
            SignatureMarkSource(Fixture.bytes("signature_artwork")),
            SignaturePlaceTargetFree(page = page, at = Point(x = 50.0, y = 50.0), targetWidth = null, rotation = null),
        )
        assertTrue("expected a placed annotation, got $result", result is SignaturePlaceResultPlaced)
        viewer.destroy()
    }

    /** The companion refusals: a free asset mark needs stamp, a free source mark needs annotation. */
    @Test
    fun aFreeMarkNeedsItsCompanionPlugin() = viewerTest {
        val viewer = started(ViewerConfig(interaction = true, form = FormConfig(), signature = SignatureConfig()))
        val document = viewer.open(Fixture.bytes("unsigned_sigfield"))
        val signatures = viewer.signatures(document)
        val page = viewer.pages(document)[0].page
        val free = SignaturePlaceTargetFree(page = page, at = Point(x = 50.0, y = 50.0), targetWidth = null, rotation = null)
        expectCode(PdfException.Code.UNSUPPORTED) { signatures.place(SignatureMarkAsset("any"), free) }
        expectCode(PdfException.Code.UNSUPPORTED) { signatures.place(SignatureMarkSource(Fixture.bytes("signature_artwork")), free) }
        viewer.destroy()
    }

    @Test
    fun aTwoPhaseSigningParksThenAborts() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        val field = unsignedField(signatures)
        val prepared = signatures.prepareSignature(SignaturePrepareInput(field = field))
        assertEquals(32, prepared.digest.size)
        assertEquals(prepared.signingId, signatures.pending()?.signingId)
        signatures.cancelPending()
        assertNull(signatures.pending())
        viewer.destroy()
    }

    @Test
    fun aChangeAfterTheSignatureIsAnalyzed() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        val analysis = signatures.analyzeChanges(since = 0, until = SignatureModificationsBasis.PERSISTED)
        assertEquals(1, analysis.laterRevisions.toInt())
        assertEquals(SignatureModificationsVerdict.PERMITTED, analysis.verdict)
        val revision = signatures.readRevision(signatures.signatures().first().field)
        assertEquals("%PDF-", String(revision.copyOfRange(0, 5), Charsets.US_ASCII))
        expectCode(PdfException.Code.INVALID_INPUT) { signatures.analyzeChanges(since = -1) }
        viewer.destroy()
    }

    @Test
    fun settingTheTargetIsObserved() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        val events = subscribed(signatures.observeEvents())
        signatures.setTarget(field)
        assertEquals(field, signatures.target())
        assertEquals(field, events.nextMapped { it as? SignatureEventTargetChanged }.field)
        viewer.destroy()
    }

    @Test
    fun aClosedDocumentsCapabilityThrows() = viewerTest {
        val (viewer, document, signatures) = opened("signed_two_approvals")
        viewer.close(document)
        val error = expectCode(PdfException.Code.INSTANCE_CLOSED) { signatures.snapshot() }
        assertEquals("PluginError", error.name)
        viewer.destroy()
    }

    @Test
    fun aPendingSignatureDoesNotBlockTheViewer() = viewerTest {
        val (viewer, document, signatures) = opened("unsigned_sigfield", signer = false)
        val signer = TestSigner()
        val held = HeldSigner(signer)
        viewer.setSigner(held)
        val field = unsignedField(signatures)
        val signing = async { signatures.sign(signInput(field)) }
        val (message, completion) = withTimeout(10_000) { held.held.receive() }
        // The signer has not answered, and the viewer still serves calls.
        assertEquals(1, viewer.pages(document).size)
        assertEquals(ResourceStatus.READY, signatures.status())
        completion.finish(signer.sign(message))
        assertTrue(signing.await().signature.signed)
        viewer.destroy()
    }

    @Test
    fun aSignerNamedByTheCallSigns() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        val done = signatures.sign(signInput(unsignedField(signatures)), TestSigner())
        assertEquals(SignatureCompletionStatus.COMPLETED, done.status)
        viewer.destroy()
    }

    @Test
    fun droppingTheStreamUnsubscribes() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        val job = launch(start = CoroutineStart.UNDISPATCHED) { signatures.observeEvents().collect {} }
        delay(20)
        job.cancel()
        job.join()
        signatures.refresh()
        viewer.destroy()
    }

    // One per member that takes a `CancelToken`, each called in an
    // already-cancelled coroutine; the capability stays usable.

    private suspend fun cancels(signatures: SignatureCapability, body: suspend () -> Any?) {
        expectCancelledBeforeItStarts(body)
        signatures.status()
    }

    @Test
    fun refreshCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        cancels(signatures) { signatures.refresh() }
        viewer.destroy()
    }

    @Test
    fun validateCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        cancels(signatures) { signatures.validate() }
        viewer.destroy()
    }

    @Test
    fun validateFieldCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        val field = signatures.signatures().first().field
        cancels(signatures) { signatures.validate(field) }
        viewer.destroy()
    }

    @Test
    fun analyzeChangesCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        cancels(signatures) { signatures.analyzeChanges(since = 0) }
        viewer.destroy()
    }

    @Test
    fun readRevisionCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        val field = signatures.signatures().first().field
        cancels(signatures) { signatures.readRevision(field) }
        viewer.destroy()
    }

    @Test
    fun signCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        cancels(signatures) { signatures.sign(signInput(field)) }
        viewer.destroy()
    }

    @Test
    fun finishCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        cancels(signatures) { signatures.finish() }
        viewer.destroy()
    }

    @Test
    fun prepareSignatureCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        cancels(signatures) { signatures.prepareSignature(SignaturePrepareInput(field = field)) }
        viewer.destroy()
    }

    /**
     * The signing is parked before its caller hears of it, and the caller is cancelled then. The
     * caller sees its cancellation, never the signing's id, so nothing may stay parked: the
     * document would be read-only for a signing that nobody can complete.
     */
    @Test
    fun aSigningPreparedForACancelledCallerIsGivenUp() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        val preparing = async(start = CoroutineStart.UNDISPATCHED) {
            signatures.prepareSignature(SignaturePrepareInput(field = field))
        }
        // This thread is the caller's only one, so it can't take the answer meanwhile.
        thread {
            runBlocking {
                withTimeout(10_000) { while (signatures.pending() == null || signatures.isBusy()) delay(10) }
            }
        }.join()
        preparing.cancel()
        preparing.join()
        assertTrue(preparing.isCancelled)
        assertNull(signatures.pending())
        viewer.destroy()
    }

    @Test
    fun completeSignatureCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        cancels(signatures) { signatures.completeSignature("none", byteArrayOf(0x30, 0)) }
        viewer.destroy()
    }

    @Test
    fun cancelPendingCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        cancels(signatures) { signatures.cancelPending() }
        viewer.destroy()
    }

    @Test
    fun fillCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        val field = unsignedField(signatures)
        val artwork = Fixture.bytes("signature_artwork")
        cancels(signatures) { signatures.fill(field, SignatureMarkSource(artwork)) }
        viewer.destroy()
    }

    @Test
    fun clearFieldCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield", signer = false)
        val field = unsignedField(signatures)
        cancels(signatures) { signatures.clearField(field) }
        viewer.destroy()
    }

    @Test
    fun placeCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, document, signatures) = opened("unsigned_sigfield", signer = false)
        val page = viewer.pages(document)[0].page
        val artwork = Fixture.bytes("signature_artwork")
        cancels(signatures) {
            signatures.place(
                SignatureMarkSource(artwork),
                SignaturePlaceTargetFree(page = page, at = Point(x = 50.0, y = 50.0), targetWidth = null, rotation = null),
            )
        }
        viewer.destroy()
    }

    @Test
    fun addValidationInfoCancelsWhenTheCallerIsCancelled() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals")
        cancels(signatures) { signatures.addValidationInfo() }
        viewer.destroy()
    }

    /** `SecurityTests.aNarrowScopeCannotSign`. */
    @Test
    fun aNarrowScopeCannotSign() = viewerTest {
        // The field's ref, read where the session may read the form: refs
        // are object numbers, the same in every viewer of the file.
        val (full, _, readable) = opened("unsigned_sigfield")
        val field = unsignedField(readable)
        assertTrue(readable.canSign(field))
        full.destroy()
        val viewer = started(
            ViewerConfig(scope = listOf("doc.open", "doc.render"), interaction = true, form = FormConfig(), signature = SignatureConfig()),
        )
        viewer.setSigner(TestSigner())
        val signatures = viewer.signatures(viewer.open(Fixture.bytes("unsigned_sigfield")))
        assertFalse(signatures.canSign(field))
        assertFalse(signatures.canFill(field))
        viewer.destroy()
    }

    /** `SignatureTransportTests.theSignatureSettingsCarryTheNewFields`. */
    @Test
    fun theSignatureSettingsCarryTheNewFields() = viewerTest {
        val viewer = started(
            ViewerConfig(
                interaction = true, annotation = "", form = FormConfig(),
                signature = SignatureConfig(timestampAuthority = SignatureTimestampAuthority(url = "https://tsa.example/"), documentTimestamp = true),
            ),
        )
        val signatures = viewer.signatures(viewer.open(Fixture.bytes("unsigned_sigfield")))
        var settings = signatures.settings()
        assertTrue("$settings", settings.hasTimestampAuthority && !settings.hasRevocation && settings.documentTimestamp)
        signatures.updateSettings(SignatureSettingsPatch(clearTimestampAuthority = true, documentTimestamp = false))
        settings = signatures.settings()
        assertTrue("$settings", !settings.hasTimestampAuthority && !settings.documentTimestamp)
        // No route and no anchors: nothing to fill with.
        assertFalse(signatures.canAddValidationInfo())
        viewer.destroy()
    }

    // D-1 (2026-12-07): the signature's room.

    /** [TestSigner], counting the times it is asked to sign. */
    private class CountingSigner : SignatureSigner {
        private val inner = TestSigner()
        val calls = java.util.concurrent.atomic.AtomicInteger()

        override fun certificateChain(): List<ByteArray> = inner.certificateChain()

        override fun algorithm(): SignatureKeyAlgorithm = inner.algorithm()

        override fun digest(): SignatureDigest = inner.digest()

        override fun sign(message: ByteArray, completion: SignatureSignCompletion) {
            calls.incrementAndGet()
            inner.sign(message, completion)
        }
    }

    /**
     * [opened], with the viewer destroyed when [body] returns or throws, so an
     * assertion that fails mid-test leaks no viewer into the next.
     */
    private suspend fun <T> withOpened(fixture: String, signer: Boolean = true, body: suspend (Opened) -> T): T {
        val opened = opened(fixture, signer)
        try {
            return body(opened)
        } finally {
            opened.viewer.destroy()
        }
    }

    /** A transport that records each request and answers it with a failure. */
    private class RecordingTransport : SignatureTransport {
        /** How many requests were posted. */
        val sent = java.util.concurrent.atomic.AtomicInteger()

        /** Counts the request and answers it with a failure. */
        override fun post(request: SignatureTransportRequest, completion: SignatureTransportCompletion) {
            sent.incrementAndGet()
            completion.failed("no reply is recorded")
            completion.destroy()
        }
    }

    /**
     * A room of 32768 asked of `sign`, `prepareSignature` and `finish` is the
     * room the file holds (#1207): the gap the signed signature's byte range
     * leaves, and the prepared signing's `contentsSizeBytes`.
     */
    @Test
    fun aRoomAskedForReachesTheFile() = viewerTest {
        withOpened("unsigned_sigfield") { (_, _, signatures) ->
            val signed = signatures.sign(signInput(unsignedField(signatures)).copy(contentsSizeBytes = 32768u))
            assertTrue(signed.signature.signed)
            assertEquals(32768uL, roomOf(signed.signature))
        }
        withOpened("unsigned_sigfield", signer = false) { (_, _, signatures) ->
            val prepared = signatures.prepareSignature(SignaturePrepareInput(field = unsignedField(signatures), contentsSizeBytes = 32768u))
            assertEquals(32768uL, prepared.contentsSizeBytes)
            signatures.cancelPending()
        }
        withOpened("unsigned_sigfield") { (_, _, signatures) ->
            signatures.fill(unsignedField(signatures), SignatureMarkSource(Fixture.bytes("signature_artwork")))
            val finished = signatures.finish(SignatureFinishOptions(contentsSizeBytes = 32768u)) as SignatureFinishResultSigned
            assertEquals(32768uL, roomOf(finished.result.signature))
        }
    }

    /**
     * A room the key's signature can't fit (128), or one past 4 MiB, is
     * refused before the key is asked to sign, with upstream's text, by
     * `sign`, `prepareSignature` and `finish` alike; nothing is sealed or
     * left pending. A prepare measures no key, so its 128 is the engine's
     * range refusal.
     */
    @Test
    fun aRoomOutOfRangeIsRefusedBeforeTheKeySigns() = viewerTest {
        val range = "contentsSize must be an integer in [256, 4194304]"
        withOpened("unsigned_sigfield", signer = false) { (viewer, _, signatures) ->
            val signer = CountingSigner()
            viewer.setSigner(signer)
            val field = unsignedField(signatures)
            for ((room, text) in listOf(
                128u to "and 128 were asked for: pass `contentsSizeBytes: 4096`",
                (5u * 1024u * 1024u) to range,
            )) {
                val calls = listOf<Pair<String, suspend () -> Unit>>(
                    "sign" to { signatures.sign(signInput(field).copy(contentsSizeBytes = room)) },
                    "prepare" to { signatures.prepareSignature(SignaturePrepareInput(field = field, contentsSizeBytes = room)) },
                    "finish" to {
                        signatures.fill(field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
                        signatures.finish(SignatureFinishOptions(contentsSizeBytes = room))
                    },
                )
                for ((call, run) in calls) {
                    val refused = runCatching { run() }.exceptionOrNull()
                    val expected = if (call == "prepare") range else text
                    assertTrue("$call $room: $refused", refused is PdfException && refused.detail.contains(expected))
                    assertEquals("$call $room", PdfException.Code.OPERATION_FAILED, (refused as PdfException).code)
                    assertNull("$call $room", signatures.pending())
                    assertTrue("$call $room", signatures.signatures().none { it.signed })
                }
            }
            assertEquals(0, signer.calls.get())
        }
    }

    /**
     * An authority's `maxCmsBytes` reaches the room's reckoning: one past 4
     * MiB is refused as upstream refuses it, before the key signs and before
     * the transport sends anything.
     */
    @Test
    fun anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns() = viewerTest {
        withOpened("unsigned_sigfield", signer = false) { (viewer, _, signatures) ->
            val signer = CountingSigner()
            viewer.setSigner(signer)
            val transport = RecordingTransport()
            viewer.setSignatureTransport(transport)
            val authority = SignatureTimestampAuthority(url = "https://tsa.example/stamp", retries = 0u, maxCmsBytes = 5u * 1024u * 1024u)
            val input = signInput(unsignedField(signatures)).copy(timestampAuthority = SignatureCallAuthorityHttp(authority))
            val refused = expectCode(PdfException.Code.INVALID_INPUT) { signatures.sign(input) }
            assertTrue(refused.detail, refused.detail.contains("maxCmsBytes must be a whole number of bytes from 1 to 4194304"))
            assertEquals(0, signer.calls.get())
            assertEquals(0, transport.sent.get())
        }
    }

    // ── the document verdict, pending checks and trust sources ──

    /** The test-only signer's certificate. */
    private val signerCertificate: java.security.cert.X509Certificate
        get() = java.security.cert.CertificateFactory.getInstance("X.509")
            .generateCertificate(TestKeys.certificate.inputStream()) as java.security.cert.X509Certificate

    /** Waits, up to ten seconds, until [signatures] holds verdicts for the current document and trust. */
    private suspend fun settled(signatures: SignatureCapability) {
        withTimeout(10_000) {
            while (signatures.hasPendingVerdicts()) delay(10)
        }
    }

    /**
     * A field signed with the test-only key, judged once without trust and settled, with its
     * events collected from then on.
     */
    private suspend fun CoroutineScope.judgedWithoutTrust(): Pair<Opened, ReceiveChannel<SignatureEvent>> {
        val opened = opened("unsigned_sigfield")
        val signatures = opened.signatures
        signatures.sign(signInput(unsignedField(signatures)))
        val verdicts = signatures.validate()
        assertTrue(verdicts.all { it.trust != SignatureTrustStatus.TRUSTED })
        settled(signatures)
        val events = subscribed(signatures.observeEvents())
        // Any reply after the subscription means it is in place.
        signatures.pending()
        return opened to events
    }

    @Test
    fun documentVerdictReadsTheWholeDocument() = viewerTest {
        val (viewer, _, signatures) = opened("signed_two_approvals", signer = false)
        val events = subscribed(signatures.observeEvents())
        val verdicts = signatures.validate()
        settled(signatures)
        assertFalse(signatures.hasValidationFailed())
        val document = signatures.documentVerdict()
        assertNotNull(document)
        document!!
        // Verdicts hold byte arrays, so they compare by their field.
        val fields = verdicts.map { it.signature.field }
        assertTrue("${document.decidedBy.signature}", document.decidedBy.signature.field in fields)
        assertEquals(verdicts.maxBy { it.signature.index }.signature.field, document.coverage.last.signature.field)
        assertEquals(document.decidedBy.shownSummary, document.shownSummary)
        assertTrue(verdicts.none { it.shownSummary == SignatureSummary.VALID })
        assertNull("two approvals, no certification", document.certification)
        val validated = events.nextMapped { it as? SignatureEventValidated }
        assertEquals(document.shownSummary, validated.documentVerdict?.shownSummary)
        assertEquals(document.decidedBy.signature.field, validated.documentVerdict?.decidedBy?.signature?.field)

        // Nothing signed: no document verdict.
        val unsigned = viewer.signatures(viewer.open(Fixture.bytes("unsigned_sigfield")))
        unsigned.refresh()
        unsigned.validate()
        settled(unsigned)
        assertNull(unsigned.documentVerdict())
        viewer.destroy()
    }

    /**
     * Upstream's recheck on a trust change, through [PdfViewer.setTrust]: the held verdicts go
     * pending at once, and the check that follows trusts the signer through the anchors set.
     */
    @Test
    fun aTrustChangeMarksVerdictsPendingAndChecksAgain() = viewerTest {
        val (opened, events) = judgedWithoutTrust()
        val (viewer, _, signatures) = opened
        viewer.setTrust(TrustAnchors(listOf(signerCertificate)))
        assertTrue("the held verdicts are out of date", signatures.hasPendingVerdicts())
        val verdict = events.nextMapped { it as? SignatureEventValidated }.verdicts.single()
        assertEquals(SignatureTrustStatus.TRUSTED, verdict.trust)
        assertEquals(SignatureSummary.VALID, verdict.summary)
        val source = verdict.trustedThrough as SignatureTrustSourceApp
        assertTrue(source.name, source.name.isNotEmpty())
        settled(signatures)
        assertEquals(SignatureSummary.VALID, signatures.documentVerdict()?.shownSummary)
        viewer.destroy()
    }

    /**
     * [trustedCertificates] and [combineTrust]: each entry vouches only for its uses, and the
     * verdict names the entry that vouched for the signer. A certificate that can't be read
     * fails with upstream's words.
     */
    @Test
    fun trustedCertificatesNamesTheSourceThatVouches() = viewerTest {
        val (opened, events) = judgedWithoutTrust()
        val (viewer, _, signatures) = opened
        val timestamps = TrustAnchors(listOf(signerCertificate), uses = listOf(SignatureTrustUse.TIMESTAMPS), name = "Our timestamps")
        val signers = trustedCertificates(
            listOf(SignatureTrustedCertificate(TestKeys.certificate, uses = listOf(SignatureTrustUse.SIGNATURES), name = "Our signers")),
        )
        viewer.setTrust(combineTrust(listOf(timestamps.port(), signers)))
        assertTrue(signatures.hasPendingVerdicts())
        val verdict = events.nextMapped { it as? SignatureEventValidated }.verdicts.single()
        assertEquals(SignatureTrustStatus.TRUSTED, verdict.trust)
        assertEquals(SignatureTrustSourceApp("Our signers"), verdict.trustedThrough)

        // The timestamp entry alone vouches for no signer.
        viewer.setTrust(timestamps.port())
        val untrusted = events.nextMapped { it as? SignatureEventValidated }.verdicts.single()
        assertFalse(untrusted.trust == SignatureTrustStatus.TRUSTED)

        val refused = expectCode(PdfException.Code.INVALID_INPUT) {
            trustedCertificates(listOf(SignatureTrustedCertificate(TestKeys.certificate), SignatureTrustedCertificate(byteArrayOf(1, 2, 3))))
        }
        assertTrue(refused.detail, refused.detail.startsWith("trustedCertificates(): entry 1 holds no certificate that can be read: "))
        viewer.destroy()
    }

    /**
     * The timestamp trust decides only which authorities may timestamp what the viewer seals,
     * so setting it checks nothing again. Clearing it hands the authorities back to the trust.
     */
    @Test
    fun timestampTrustIsSetApartFromTrust() = viewerTest {
        val (opened, events) = judgedWithoutTrust()
        val (viewer, _, signatures) = opened
        assertFalse(signatures.settings().hasTimestampTrust)
        viewer.setTimestampTrust(TrustAnchors(listOf(signerCertificate), uses = listOf(SignatureTrustUse.TIMESTAMPS)).port())
        assertTrue(signatures.settings().hasTimestampTrust)
        assertFalse("the verdicts stay current", signatures.hasPendingVerdicts())
        viewer.setTimestampTrust(null)
        assertFalse(signatures.settings().hasTimestampTrust)
        // A round trip after both changes: nothing was checked meanwhile.
        signatures.pending()
        assertNull("no check followed", events.tryReceive().getOrNull()?.let { it as? SignatureEventValidated })
        viewer.destroy()
    }

    @Test
    fun validationRevocationRoundTripsThroughTheConfig() = viewerTest {
        val route = SignatureRevocationRoute(url = "https://revocation.example/check")
        val viewer = started(
            ViewerConfig(interaction = true, annotation = "", form = FormConfig(), signature = SignatureConfig(validationRevocation = route)),
        )
        val signatures = viewer.signatures(viewer.open(Fixture.bytes("signed_two_approvals")))
        assertTrue(signatures.settings().hasValidationRevocation)
        assertFalse("the seal route is apart", signatures.settings().hasRevocation)
        signatures.updateSettings(SignatureSettingsPatch(clearValidationRevocation = true))
        assertFalse(signatures.settings().hasValidationRevocation)
        signatures.updateSettings(SignatureSettingsPatch(validationRevocation = route))
        assertTrue(signatures.settings().hasValidationRevocation)
        signatures.resetSettings()
        assertTrue("back to the config", signatures.settings().hasValidationRevocation)
        viewer.destroy()
    }

    /** Without trust a verdict is `UNKNOWN` because nothing is configured, not untrusted. */
    @Test
    fun anUnconfiguredTrustReadsNoneConfigured() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        signatures.sign(signInput(field))
        val verdict = signatures.validate(field)
        assertEquals(SignatureTrustStatus.UNKNOWN, verdict.trust)
        assertEquals(SignatureTrustProblem.NONE_CONFIGURED, verdict.trustProblem)
        viewer.destroy()
    }

    /** Anchors with no certificate are no trust at all, through the plain path. */
    @Test
    fun anEmptyAnchorListReadsNoneConfigured() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        viewer.setTrust(TrustAnchors(emptyList()))
        val field = unsignedField(signatures)
        signatures.sign(signInput(field))
        val verdict = signatures.validate(field)
        assertEquals(SignatureTrustStatus.UNKNOWN, verdict.trust)
        assertEquals(SignatureTrustProblem.NONE_CONFIGURED, verdict.trustProblem)
        viewer.destroy()
    }

    /** T-1: native verdicts carry no qualified status, even for a trusted signer. */
    @Test
    fun nativeVerdictsHaveNoQualification() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        viewer.setTrust(TrustAnchors(listOf(signerCertificate)))
        val field = unsignedField(signatures)
        signatures.sign(signInput(field))
        val verdict = signatures.validate(field)
        assertEquals(SignatureTrustStatus.TRUSTED, verdict.trust)
        assertNull(verdict.qualification)
        assertNull(verdict.timestamp?.qualification)
        settled(signatures)
        assertTrue(signatures.verdicts().orEmpty().all { it.qualification == null })
        viewer.destroy()
    }

    /**
     * [TrustAnchors] with `uses` or `name` keep them through [PdfViewer.setTrust], as on the other
     * wrappers: anchors for timestamps alone vouch for no signer, and a name reaches the verdict.
     * With no certificate a named list is still no trust.
     */
    @Test
    fun trustAnchorsKeepTheirUsesAndNameThroughSetTrust() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        signatures.sign(signInput(field))
        viewer.setTrust(TrustAnchors(listOf(signerCertificate), uses = listOf(SignatureTrustUse.TIMESTAMPS)))
        val limited = signatures.validate(field)
        assertFalse(limited.trust == SignatureTrustStatus.TRUSTED)
        assertNotNull(limited.trustProblem)
        viewer.setTrust(TrustAnchors(listOf(signerCertificate), name = "Our signers"))
        val named = signatures.validate(field)
        assertEquals(SignatureTrustStatus.TRUSTED, named.trust)
        assertEquals(SignatureTrustSourceApp("Our signers"), named.trustedThrough)
        viewer.setTrust(TrustAnchors(emptyList(), name = "Nobody"))
        val none = signatures.validate(field)
        assertEquals(SignatureTrustStatus.UNKNOWN, none.trust)
        assertEquals(SignatureTrustProblem.NONE_CONFIGURED, none.trustProblem)
        assertNull(none.trustedThrough)
        viewer.destroy()
    }

    /**
     * A [SignatureTrustProvider] that throws, throws an [Error] or is cancelled is a source that
     * couldn't answer: a gap in the verdict, never a crash of the viewer's thread. The viewer
     * keeps working, and a provider that answers vouches after it.
     */
    @Test
    fun aTrustProviderThatThrowsIsAGapAndTheViewerKeepsWorking() = viewerTest {
        val (viewer, _, signatures) = opened("unsigned_sigfield")
        val field = unsignedField(signatures)
        signatures.sign(signInput(field))
        viewer.setTrust(foreignTrust { throw IllegalStateException("the list server is down") })
        val unavailable = signatures.validate(field)
        assertEquals(SignatureTrustStatus.UNKNOWN, unavailable.trust)
        assertTrue(
            unavailable.trustGaps.toString(),
            unavailable.trustGaps.any { it.reason == SignatureTrustGapReason.NOT_LOADED && it.detail.orEmpty().contains("the list server is down") },
        )
        for (provider in listOf(
            SignatureTrustProvider { throw AssertionError("no answer") },
            SignatureTrustProvider { throw CancellationException("gave up") },
        )) {
            viewer.setTrust(foreignTrust(provider))
            val gap = signatures.validate(field)
            assertEquals(SignatureTrustStatus.UNKNOWN, gap.trust)
            assertTrue(gap.trustGaps.toString(), gap.trustGaps.any { it.reason == SignatureTrustGapReason.NOT_LOADED })
        }
        val source = SignatureTrustSourceTrustList("Server list", "https://lists.example/")
        viewer.setTrust(
            foreignTrust { SignatureTrustAnswer(listOf(SignatureTrustAnchor(TestKeys.certificate, listOf(SignatureTrustUse.SIGNATURES), source))) },
        )
        val trusted = signatures.validate(field)
        assertEquals(SignatureTrustStatus.TRUSTED, trusted.trust)
        assertEquals(source, trusted.trustedThrough)
        viewer.destroy()
    }
}
