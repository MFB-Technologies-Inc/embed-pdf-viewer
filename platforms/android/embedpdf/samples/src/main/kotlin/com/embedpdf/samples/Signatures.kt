package com.embedpdf.samples

import com.embedpdf.AndroidKeyStoreSigner
import com.embedpdf.DocumentInfo
import com.embedpdf.FormConfig
import com.embedpdf.FormFieldRef
import com.embedpdf.HttpSignatureTransport
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.SaveMode
import com.embedpdf.SignatureClaimsProvider
import com.embedpdf.SignatureCompletion
import com.embedpdf.SignatureConfig
import com.embedpdf.SignatureDigest
import com.embedpdf.SignatureEventInvalidationPredicted
import com.embedpdf.SignatureEventValidated
import com.embedpdf.SignatureFieldLock
import com.embedpdf.SignatureFieldLockAction
import com.embedpdf.SignatureKeyAlgorithm
import com.embedpdf.SignatureKind
import com.embedpdf.SignatureMarkAsset
import com.embedpdf.SignatureMarkSource
import com.embedpdf.SignaturePlaceTargetField
import com.embedpdf.SignaturePrepareInput
import com.embedpdf.SignaturePrepared
import com.embedpdf.SignatureRevocationRoute
import com.embedpdf.SignatureSignCompletion
import com.embedpdf.SignatureSignInput
import com.embedpdf.SignatureSigner
import com.embedpdf.SignatureSignerInput
import com.embedpdf.SignatureSummary
import com.embedpdf.SignatureTimestampAuthority
import com.embedpdf.SignatureTransportHeader
import com.embedpdf.SignatureTrustAnchor
import com.embedpdf.SignatureTrustAnswer
import com.embedpdf.SignatureTrustGapReason
import com.embedpdf.SignatureTrustRequest
import com.embedpdf.SignatureTrustSourceApp
import com.embedpdf.SignatureTrustSourceGap
import com.embedpdf.SignatureTrustStatus
import com.embedpdf.SignatureTrustUse
import com.embedpdf.SignatureTrustedCertificate
import com.embedpdf.SignatureVerdict
import com.embedpdf.StampAddAssetInput
import com.embedpdf.StampAssetKind
import com.embedpdf.StampConfig
import com.embedpdf.StampCreateLibraryOptions
import com.embedpdf.StampMarkInk
import com.embedpdf.StampMarkText
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.claimedEmailAddress
import com.embedpdf.claimedEmailAddressOid
import com.embedpdf.combineTrust
import com.embedpdf.fail
import com.embedpdf.foreignTrust
import com.embedpdf.form
import com.embedpdf.setSignatureTransport
import com.embedpdf.setSigner
import com.embedpdf.setTrust
import com.embedpdf.signatures
import com.embedpdf.stamps
import com.embedpdf.text
import com.embedpdf.trustedCertificates
import java.io.IOException
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Signatures in depth: signing options, timestamps, validation data, two-step signing,
// and reading what a verdict says.

/** Signs a field with the signer's own words beside the certificate's name. */
suspend fun signWithDetails(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef, mark: ByteArray): ByteArray {
    // region sign-details
    val signatures = viewer.signatures(document)
    val done = signatures.sign(
        SignatureSignInput(
            field = field,
            mark = SignatureMarkSource(mark),
            signer = SignatureSignerInput(reason = "Approved", location = "Amsterdam"),
        ),
    )
    // The signature is sealed even when the validation data couldn't be added after it.
    done.validationInfoError?.let { println("signed, but without validation data: ${it.detail}") }
    return viewer.save(document, SaveMode.INCREMENTAL)
    // endregion
}

/** Signs the document as a whole, without a field. */
suspend fun signTheDocument(viewer: PdfViewer, document: DocumentInfo): SignatureCompletion {
    // region sign-without-field
    // No field and no mark: the signature shows on no page. Needs `doc.sign`.
    val done = viewer.signatures(document).sign(
        SignatureSignInput(signer = SignatureSignerInput(reason = "Archived")),
    )
    println("signed as ${done.signature.fieldName}") // the field made for it
    // endregion
    return done
}

/** Signs with the signer's email address in the signature. */
suspend fun signWithEmail(
    viewer: PdfViewer,
    document: DocumentInfo,
    field: FormFieldRef,
    mark: ByteArray,
    alias: String,
    email: String,
): SignatureCompletion {
    // region sign-with-email
    val done = viewer.signatures(document).sign(
        SignatureSignInput(field = field, mark = SignatureMarkSource(mark)),
        signer = AndroidKeyStoreSigner(alias),
        // Asked once as the signing starts, on the viewer's thread: return at once.
        claims = SignatureClaimsProvider { listOf(claimedEmailAddress(email)) },
    )
    // endregion
    return done
}

/** The line a panel shows for the email address a signature states, or `null` without one. */
fun statedEmail(verdict: SignatureVerdict): String? {
    // region stated-email
    val email = verdict.claimedAttributes.firstOrNull { it.oid == claimedEmailAddressOid() }?.text()
    // Anyone can state any address, so never show it as checked.
    val line = email?.let { "Email address stated by the signer, not verified: $it" }
    // endregion
    return line
}

/** A viewer that can sign with a Keystore key and check what others signed. */
suspend fun signingViewer(alias: String, companyRoot: ByteArray): PdfViewer {
    // region setup
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .interaction()
            .annotation() // for the stamp plugin
            .form(FormConfig())
            .stamp(StampConfig()) // keeps people's marks, and puts one anywhere on a page
            .signature(SignatureConfig()),
    )
    viewer.start()
    viewer.setSigner(AndroidKeyStoreSigner(alias))
    viewer.setTrust(trustedCertificates(listOf(SignatureTrustedCertificate(companyRoot))))
    // endregion
    return viewer
}

/** Certifies a document that nobody has signed, so only filling in and signing stay allowed. */
suspend fun certifyDocument(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef, mark: ByteArray) {
    // region certify
    // For a viewer built with .signature(SignatureConfig(allowCertify = true)).
    val signatures = viewer.signatures(document)
    signatures.refresh()
    // Only a document's first signature can certify it.
    if (signatures.canCertify() && signatures.signatures().isEmpty()) {
        val done = signatures.sign(SignatureSignInput(field = field, mark = SignatureMarkSource(mark), certify = 2u))
        println("still allowed: ${done.protection.enforced}") // FILL
    }
    // endregion
}

/** Signs and locks the price fields, whatever the form's groups say. */
suspend fun signAndLock(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef) {
    // region lock
    viewer.signatures(document).sign(
        SignatureSignInput(
            field = field,
            // `price` covers `price.net` and `price.total` too.
            lock = SignatureFieldLock(SignatureFieldLockAction.INCLUDE, fields = listOf("price", "currency")),
        ),
    )
    val locked = viewer.form(document).fields().filter { it.lockedBy != null }
    println("locked: ${locked.map { it.name }}")
    // endregion
}

/** A viewer whose signatures carry a timestamp and the data to check them years later. */
suspend fun viewerForLastingSignatures(token: String, companyRoot: ByteArray, authorityRoot: ByteArray): PdfViewer {
    // region timestamps
    val headers = listOf(SignatureTransportHeader("Authorization", "Bearer $token"))
    val viewer = PdfViewer(
        ViewerConfigBuilder()
            .interaction()
            .form(FormConfig())
            .signature(
                SignatureConfig(
                    // Every signature carries a timestamp from here on, or isn't made.
                    timestampAuthority = SignatureTimestampAuthority(
                        url = "https://api.example.com/timestamp",
                        headers = headers,
                        timeoutMs = 15_000u,
                        retries = 2u,
                    ),
                    // After each signing: ask whether its certificates were good, and store the answers.
                    revocation = SignatureRevocationRoute(url = "https://api.example.com/revocation", headers = headers),
                    // Then timestamp the document, answers included.
                    documentTimestamp = true,
                ),
            ),
    )
    viewer.start()
    viewer.setSignatureTransport(HttpSignatureTransport())
    viewer.setTrust(
        trustedCertificates(
            listOf(
                SignatureTrustedCertificate(
                    companyRoot,
                    uses = listOf(SignatureTrustUse.SIGNATURES, SignatureTrustUse.CERTIFICATION),
                ),
                SignatureTrustedCertificate(authorityRoot, uses = listOf(SignatureTrustUse.TIMESTAMPS)),
            ),
        ),
    )
    // endregion
    return viewer
}

/** Adds the validation data a signature lacks, and reads how long it lasts. */
suspend fun addMissingValidationData(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    // region validation-info
    val signatures = viewer.signatures(document)
    signatures.refresh()
    val wantsTimestamp = signatures.settings().documentTimestamp
    var tried = false
    // Newest first: a later signature can vouch for an earlier one once its own data is stored.
    for (verdict in signatures.validate().sortedByDescending { it.signature.revisionIndex }) {
        if (verdict.signature.kind != SignatureKind.SIGNATURE) continue
        val longTerm = verdict.longTerm
        if (longTerm.enabled && (longTerm.documentTimestampedAt != null || !wantsTimestamp)) continue
        for (gap in longTerm.missing) println("${gap.certificate}: ${gap.reason}")
        if (!signatures.canAddValidationInfo()) continue
        tried = true
        try {
            signatures.addValidationInfo(verdict.signature.field)
        } catch (e: PdfException) {
            // An answer is missing and none was stored, or only the document timestamp failed.
            println("${verdict.signature.fieldName}: ${e.detail}")
        }
    }
    // Save after a failure too: the answers can be in the document without the timestamp.
    return if (tried) viewer.save(document, SaveMode.INCREMENTAL) else null
    // endregion
}

/** Signs with a service that returns a finished signature over the document's digest. */
suspend fun signWithService(
    viewer: PdfViewer,
    document: DocumentInfo,
    field: FormFieldRef,
    mark: ByteArray,
    requestSignature: suspend (SignaturePrepared) -> ByteArray,
): SignatureCompletion {
    // region two-step
    val signatures = viewer.signatures(document)
    // Cancelled here, the signing is given up. From here on it's yours to complete or cancel.
    val prepared = signatures.prepareSignature(
        SignaturePrepareInput(field = field, mark = SignatureMarkSource(mark), contentsSizeBytes = 32_768u),
    )
    try {
        // Send `digest`, `algorithm` and `subFilter`. The answer is a detached CMS signature (DER).
        val cms = requestSignature(prepared)
        return try {
            signatures.completeSignature(prepared.signingId, cms)
        } catch (e: PdfException) {
            if (e.code != PdfException.Code.OPERATION_FAILED) throw e
            // A timestamp authority that didn't answer. The same CMS can go in again.
            signatures.completeSignature(prepared.signingId, cms)
        }
    } catch (e: Exception) {
        // The document takes no change while a signing is pending, so give this one up.
        withContext(NonCancellable) {
            try {
                if (signatures.pending()?.signingId == prepared.signingId) signatures.cancelPending()
            } catch (failed: PdfException) {
                // For instance because the document was closed. `e` is still what went wrong.
                e.addSuppressed(failed)
            }
        }
        throw e
    }
    // endregion
}

/** The lines to show for one signature: how sure, who, and when. */
fun describeSignature(verdict: SignatureVerdict): List<String> {
    // region who-signed
    val status = when {
        verdict.invalidationPredicted -> "Will be invalid once saved"
        verdict.shownSummary == SignatureSummary.VALID -> "Valid"
        verdict.shownSummary == SignatureSummary.INVALID -> "Invalid"
        verdict.shownSummary == SignatureSummary.INDETERMINATE -> "Couldn't be checked"
        // VALID_UNTRUSTED: intact, and the signer isn't one you trust, or nobody could say.
        verdict.trust == SignatureTrustStatus.UNKNOWN -> "Signer not checked"
        else -> "Signer not trusted"
    }
    // The certificate's name says who signed only when the file as opened and as it is now both check out.
    val valid = verdict.summary == SignatureSummary.VALID && verdict.persistedSummary == SignatureSummary.VALID
    val who = "${if (valid) "Signed by" else "Certificate holder:"} ${verdict.signerName ?: "unknown"}"

    val stamp = verdict.timestamp?.takeIf { it.summary == SignatureSummary.VALID }
    val time = stamp?.let { "Existed by ${it.stampedAt}, confirmed by ${it.authorityName ?: "an unnamed authority"}" }

    // What only the file says, on lines of their own.
    val claims = verdict.signature.signer
    val statedName = claims.name?.takeIf { it != verdict.signerName }?.let { "Name stated in the PDF: $it" }
    val statedTime = "Time by the signer's clock: ${claims.signedAt ?: "none given"}"
    val lines = listOfNotNull(status, who, time, statedName, statedTime)
    // endregion
    return lines
}

// region hash-service
/** Signs with a service that holds the key and signs a hash. */
class HashServiceSigner(
    private val certificates: List<ByteArray>, // DER, the signer's own first, then its issuers
    private val scope: CoroutineScope,
    private val signHash: suspend (ByteArray) -> ByteArray,
) : SignatureSigner {
    override fun certificateChain(): List<ByteArray> = certificates
    override fun algorithm(): SignatureKeyAlgorithm = SignatureKeyAlgorithm.ECDSA
    override fun digest(): SignatureDigest = SignatureDigest.SHA256

    // Called on the viewer's thread, so return at once and answer later.
    override fun sign(message: ByteArray, completion: SignatureSignCompletion) {
        scope.launch {
            try {
                val hash = MessageDigest.getInstance("SHA-256").digest(message)
                completion.finish(joinEcdsa(signHash(hash), size = 32))
            } catch (e: Exception) {
                completion.fail(e)
            }
        }
    }
}

/** Turns an ECDSA signature from DER into `r || s`, each `size` bytes: 32 for P-256, 48 for P-384. */
fun joinEcdsa(der: ByteArray, size: Int): ByteArray {
    // 0x30 and a length, then for each number 0x02, a length and its bytes.
    val input = ByteBuffer.wrap(der)
    require(input.get().toInt() == 0x30 && input.get().toInt() == input.remaining()) { "not an ECDSA signature" }
    val joined = ByteArray(2 * size)
    for (end in listOf(size, 2 * size)) {
        require(input.get().toInt() == 0x02) { "not an ECDSA signature" }
        val number = ByteArray(input.get().toInt()).also { input.get(it) }
        // DER adds a zero in front of some numbers, and drops the zeros others need.
        val digits = number.dropWhile { it == 0.toByte() }.toByteArray()
        digits.copyInto(joined, end - digits.size)
    }
    return joined
}
// endregion

/** Lists the certificates from a trusted signer to the certificate you trust. */
fun describePath(verdict: SignatureVerdict): List<String> {
    // region path
    val factory = CertificateFactory.getInstance("X.509")
    val certificates = verdict.path.orEmpty()
        .map { factory.generateCertificate(it.inputStream()) as X509Certificate }
        .distinct() // a self-signed signer you trust is in it twice
    val lines = certificates.map { "${it.subjectX500Principal}, issued by ${it.issuerX500Principal}, until ${it.notAfter}" }
    // endregion
    return lines
}

/** Logs the trust sources that couldn't answer. */
fun logGaps(verdict: SignatureVerdict) {
    // region gaps
    for (gap in verdict.trustGaps) println("${gap.source}: ${gap.reason} ${gap.detail.orEmpty()}")
    // endregion
}

/** Follows what unsaved edits do to the signatures, for a banner over the document. */
suspend fun warnBeforeSaving(viewer: PdfViewer, document: DocumentInfo, showWarning: (String?) -> Unit) {
    // region before-save
    val signatures = viewer.signatures(document)
    signatures.observeEvents().collect { event ->
        when (event) {
            is SignatureEventInvalidationPredicted ->
                showWarning("Saving this change breaks a signature. ${event.detail.orEmpty()}")
            // Also after an undo, when the prediction no longer holds.
            is SignatureEventValidated ->
                if (event.verdicts.none { it.invalidationPredicted }) showWarning(null)
            else -> Unit
        }
    }
    // endregion
}

/** Trusts what your own directory answers, one certificate at a time. */
suspend fun trustYourDirectory(viewer: PdfViewer, findIssuers: suspend (ByteArray) -> List<ByteArray>) {
    // region trust-provider
    val source = SignatureTrustSourceApp("Company directory")
    val directory = foreignTrust { request ->
        try {
            SignatureTrustAnswer(
                anchors = findIssuers(request.certificate).map { der ->
                    SignatureTrustAnchor(der, uses = listOf(SignatureTrustUse.SIGNATURES), source = source)
                },
            )
        } catch (e: IOException) {
            // "Couldn't look" and not "found nothing": the signer reads UNKNOWN instead of UNTRUSTED.
            SignatureTrustAnswer(
                anchors = emptyList(),
                missing = listOf(SignatureTrustSourceGap(source, SignatureTrustGapReason.NOT_LOADED, e.message)),
            )
        }
    }
    viewer.setTrust(directory)
    // endregion
}

/** Trusts one company seal, and none of its issuer's other customers. */
suspend fun trustOneSeal(viewer: PdfViewer, issuer: ByteArray, seal: ByteArray) {
    // region one-seal
    viewer.setTrust(
        trustedCertificates(
            listOf(
                SignatureTrustedCertificate(
                    certificate = issuer, // the public authority that issued the seal
                    signers = listOf(seal), // the old and the new one while a renewal is under way
                    uses = listOf(SignatureTrustUse.SIGNATURES),
                    name = "Acme company seal",
                ),
            ),
        ),
    )
    // endregion
}

/** Asks your own certificates first, then the partners' directory. */
suspend fun trustSeveralSources(
    viewer: PdfViewer,
    ownRoot: ByteArray,
    askPartners: suspend (SignatureTrustRequest) -> SignatureTrustAnswer,
) {
    // region combine
    val own = trustedCertificates(listOf(SignatureTrustedCertificate(ownRoot, name = "Acme")))
    val partners = foreignTrust { request -> askPartners(request) }
    viewer.setTrust(combineTrust(listOf(own, partners)))
    // endregion
}

/** Reads what changed after the first signature, and the file as it was signed. */
suspend fun inspectChanges(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    // region changes
    val signatures = viewer.signatures(document)
    signatures.refresh()
    val first = signatures.signatures().firstOrNull() ?: return null
    val analysis = signatures.analyzeChanges(since = first.index.toInt())
    println("${analysis.verdict} after ${first.fieldName}")
    // The change that decided it.
    analysis.primary?.let { println("${it.rule}: ${it.detail.orEmpty()}") }

    // The file exactly as the signature sealed it: open it, or keep it as evidence.
    return if (signatures.canReadRevision()) signatures.readRevision(first.field) else null
    // endregion
}

/** Keeps a person's drawn signature and typed initials for the next time. */
suspend fun keepPersonalMarks(viewer: PdfViewer, name: String, initials: String, strokes: List<List<Point>>): String {
    // region personal-marks
    val stamps = viewer.stamps()
    val library = stamps.createLibrary(name, StampCreateLibraryOptions(kind = "signatures"))
    val signature = stamps.createAsset(
        StampAddAssetInput(
            libraryId = library,
            label = "Signature",
            kind = StampAssetKind.SIGNATURE,
            mark = StampMarkInk(strokes = strokes, color = "#1a237e", strokeWidth = 2.0),
        ),
    )
    stamps.createAsset(
        StampAddAssetInput(
            libraryId = library,
            label = "Initials",
            kind = StampAssetKind.INITIALS,
            mark = StampMarkText(text = initials, fontFamily = "times-italic", color = "#1a237e", fontSize = 24.0),
        ),
    )
    // endregion
    return signature
}

/** Puts a kept signature in a field, or lets the user tap where it goes. */
suspend fun usePersonalMark(viewer: PdfViewer, document: DocumentInfo, assetId: String, field: FormFieldRef?) {
    // region use-mark
    if (field != null) {
        // Signs, draws or asks, by the signature mode.
        viewer.signatures(document).place(SignatureMarkAsset(assetId), SignaturePlaceTargetField(field))
    } else {
        // A tap decides: into the signature or image field under it, or else a stamp on the page. It stays
        // armed until a field takes it, and a signing that fails after a tap reports nothing.
        viewer.stamps().arm(assetId, document)
    }
    // endregion
}
