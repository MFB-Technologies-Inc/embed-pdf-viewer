package com.embedpdf

import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What a signer states about themselves in a signature, and a signing with no field, over the real engine. */
class SignatureClaimsTest {
    private suspend fun opened(fixture: String = "unsigned_sigfield"): Pair<PdfViewer, SignatureCapability> {
        val viewer = started(ViewerConfig(interaction = true, annotation = "", form = FormConfig(), signature = SignatureConfig()))
        val signatures = viewer.signatures(viewer.open(Fixture.bytes(fixture)))
        signatures.refresh()
        return viewer to signatures
    }

    private suspend fun input(signatures: SignatureCapability) = SignatureSignInput(
        field = signatures.unsignedFields().first().field,
        mark = SignatureMarkSource(Fixture.bytes("signature_artwork")),
    )

    private suspend fun emails(signatures: SignatureCapability): List<String?> =
        signatures.validate().single().claimedAttributes.filter { it.oid == claimedEmailAddressOid() }.map { it.text() }

    @Test
    fun anEmailClaimIsReadBack() = viewerTest {
        val (viewer, signatures) = opened()
        signatures.sign(input(signatures), TestSigner(), SignatureClaimsProvider { listOf(claimedEmailAddress("ada@example.com")) })
        assertEquals(listOf("ada@example.com"), emails(signatures))
        assertNull(signatures.validate().single().claimedAttributesProblem)
        viewer.destroy()
    }

    @Test
    fun theViewersSignerStatesItsOwnClaimsUntilAnotherIsSet() = viewerTest {
        val claims = SignatureClaimsProvider { listOf(claimedEmailAddress("ada@example.com")) }
        val (viewer, signatures) = opened()
        viewer.setSigner(TestSigner(), claims)
        signatures.sign(input(signatures))
        assertEquals(listOf("ada@example.com"), emails(signatures))
        viewer.setSigner(TestSigner())
        val second = viewer.signatures(viewer.open(Fixture.bytes("unsigned_sigfield")))
        second.refresh()
        second.sign(input(second))
        assertEquals(emptyList<String>(), emails(second))
        viewer.destroy()
    }

    @Test
    fun finishStatesClaimsToo() = viewerTest {
        val (viewer, signatures) = opened()
        signatures.fill(signatures.unsignedFields().first().field, SignatureMarkSource(Fixture.bytes("signature_artwork")))
        signatures.finish(signer = TestSigner(), claims = SignatureClaimsProvider { listOf(claimedEmailAddress("ada@example.com")) })
        assertEquals(listOf("ada@example.com"), emails(signatures))
        viewer.destroy()
    }

    /** Claims that can't be had end the signing before the key is asked, under their own code. */
    @Test
    fun claimsThatThrowEndTheSigningWithTheirCode() = viewerTest {
        val (viewer, signatures) = opened()
        val signer = HeldSigner(TestSigner())
        val cases = listOf(
            PdfException(PdfException.Code.PERMISSION_DENIED, "not signed in") to PdfException.Code.PERMISSION_DENIED,
            IllegalStateException("not signed in") to PdfException.Code.OPERATION_FAILED,
        )
        for ((thrown, code) in cases) {
            val error = expectCode(code) { signatures.sign(input(signatures), signer, SignatureClaimsProvider { throw thrown }) }
            assertEquals("not signed in", error.detail)
            assertNull(signatures.pending())
        }
        assertTrue("the key was asked", signer.held.tryReceive().isFailure)
        // Claims are about the signer beside them.
        viewer.setSigner(signer)
        expectCode(PdfException.Code.INVALID_INPUT) { signatures.sign(input(signatures), claims = SignatureClaimsProvider { emptyList() }) }
        viewer.destroy()
    }

    @Test
    fun textAndBytesReadBackAsWhatTheyAre() {
        val text = claimedText("1.2.840.113549.1.9.8", "Ada 😀")
        assertEquals("Ada 😀", text.text())
        assertNull(text.bytes())
        val bytes = claimedBytes("1.2.3.4", byteArrayOf(1, 2, 3))
        assertArrayEquals(byteArrayOf(1, 2, 3), bytes.bytes())
        assertNull(bytes.text())
    }

    /** Half of a surrogate pair has no UTF-8 form: signing something in its place would sign what nobody wrote. */
    @Test
    fun halfOfASurrogatePairIsRefused() = viewerTest {
        val half = "Ada \uD83D"
        expectCode(PdfException.Code.INVALID_INPUT) { claimedText("1.2.840.113549.1.9.8", half) }
        expectCode(PdfException.Code.INVALID_INPUT) { claimedText(half, "Ada") }
        expectCode(PdfException.Code.INVALID_INPUT) { claimedEmailAddress("\uDE00@example.com") }
        expectCode(PdfException.Code.INVALID_INPUT) { claimedBytes(half, byteArrayOf()) }
        val (viewer, signatures) = opened()
        val made = SignatureClaimsProvider { listOf(SignatureClaimedAttribute(half, emptyList())) }
        expectCode(PdfException.Code.INVALID_INPUT) { signatures.sign(input(signatures), TestSigner(), made) }
        viewer.destroy()
    }

    // ── no field ──

    @Test
    fun aDocumentIsSignedWithNoFieldOfItsOwn() = viewerTest {
        val (viewer, signatures) = opened("hello_world")
        assertEquals(emptyList<SignatureInfo>(), signatures.unsignedFields())
        val done = signatures.sign(SignatureSignInput(), TestSigner())
        assertTrue(done.signature.signed)
        val verdict = signatures.validate().single()
        assertEquals(done.signature.field, verdict.signature.field)
        assertEquals(SignatureSummary.VALID_UNTRUSTED, verdict.summary)
        viewer.destroy()
    }

    @Test
    fun aPreparedSigningWithNoFieldNamesTheOneMade() = viewerTest {
        val (viewer, signatures) = opened("hello_world")
        val prepared = signatures.prepareSignature(SignaturePrepareInput())
        assertNotNull(prepared.field)
        assertEquals(prepared.field, signatures.pending()?.field)
        signatures.cancelPending()
        assertEquals(emptyList<SignatureInfo>(), signatures.unsignedFields())
        viewer.destroy()
    }

    // ── reveal ──

    /** The stage goes to the field's page. A field the document doesn't have moves nothing. */
    @Test
    fun revealTakesTheStageToTheField() = viewerTest {
        val viewer = started(
            ViewerConfig(interaction = true, annotation = "", form = FormConfig(), signature = SignatureConfig(), stage = StageConfig()),
        )
        val document = viewer.open(Fixture.bytes("two_page_sigfield"))
        val signatures = viewer.signatures(document)
        signatures.refresh()
        val stage = viewer.stage(document)
        stage.setViewportSize(Size(400.0, 300.0))
        stage.fitWidth()
        // The field is on the first page.
        val field = signatures.unsignedFields().single().field
        stage.goToPageIndex(1)
        withTimeout(5_000) { while (stage.currentPageIndex() != 1) delay(20) }
        signatures.reveal(FormFieldRefObjectNumber(99_999u))
        assertEquals(1, stage.currentPageIndex())
        signatures.reveal(field)
        withTimeout(5_000) { while (stage.currentPageIndex() != 0) delay(20) }
        viewer.destroy()
    }
}
