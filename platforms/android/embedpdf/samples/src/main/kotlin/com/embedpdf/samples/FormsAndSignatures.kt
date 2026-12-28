package com.embedpdf.samples

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import com.embedpdf.AndroidKeyStoreSigner
import com.embedpdf.DocumentInfo
import com.embedpdf.FormConfig
import com.embedpdf.FormCreateFieldInput
import com.embedpdf.FormField
import com.embedpdf.FormFieldDetailText
import com.embedpdf.FormFieldFamily
import com.embedpdf.FormFieldPatch
import com.embedpdf.FormFieldRef
import com.embedpdf.FormFieldRefFqn
import com.embedpdf.FormValueEntry
import com.embedpdf.FormValueInputChecked
import com.embedpdf.FormValueInputValue
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Rect
import com.embedpdf.SaveMode
import com.embedpdf.SignatureConfig
import com.embedpdf.SignatureEventTargetChanged
import com.embedpdf.SignatureFinishResultIncomplete
import com.embedpdf.SignatureFinishResultSigned
import com.embedpdf.SignatureMarkSource
import com.embedpdf.SignatureMode
import com.embedpdf.SignaturePlaceTargetField
import com.embedpdf.SignatureSignInput
import com.embedpdf.SignatureTrustUse
import com.embedpdf.SignatureTrustedCertificate
import com.embedpdf.TrustAnchors
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.form
import com.embedpdf.setSigner
import com.embedpdf.setTrust
import com.embedpdf.signatures
import com.embedpdf.trustedCertificates
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec
import javax.security.auth.x500.X500Principal

// Forms and signatures: filling fields, checking values, signing with a key
// in the Android Keystore and validating signatures.

/** A viewer config with forms and signatures. */
fun formsConfig(): ViewerConfig {
    // region config
    // Forms need the pointer hub; signatures need forms.
    val config = ViewerConfigBuilder()
        .interaction()
        .form(FormConfig())
        .signature(SignatureConfig())
        .build()
    // endregion
    return config
}

/** Lists a form's fields and fills two of them by name. */
suspend fun fillAForm(viewer: PdfViewer, document: DocumentInfo) {
    // region fill
    val form = viewer.form(document)
    // The fields are read after the document opens. refresh reads them again and waits.
    form.refresh()
    for (field in form.fields()) {
        val kind = if (field.detail is FormFieldDetailText) "text" else field.family.name.lowercase()
        println("${field.name} ($kind)${if (field.readOnly) ", read-only" else ""}")
    }

    // A field's full name, as `fields()` lists it, addresses it.
    val result = form.setValues(
        listOf(
            FormValueEntry(FormFieldRefFqn("applicant.name"), FormValueInputValue("Example applicant")),
            FormValueEntry(FormFieldRefFqn("applicant.subscribe"), FormValueInputChecked(true)),
        ),
    )
    // An entry the form can't take is in `failed`. The others are written together, as one change.
    for (failure in result.failed) println("${failure.fieldRef}: ${failure.error.message}")
    // endregion
}

/** Checks the values against the form's own rules, then exports them. */
suspend fun checkAndExportValues(viewer: PdfViewer, document: DocumentInfo): String? {
    // region values
    val form = viewer.form(document)
    form.refresh()
    // Required fields, dates and times, and the form's own scripts when PDF JavaScript is on.
    val check = form.validateValues()
    // A required field can be read-only, such as a total: nobody can fill that one in.
    val missing = check.missing.filter { !it.readOnly }
    if (missing.isNotEmpty() || check.invalid.isNotEmpty()) {
        for (field in missing) println("${field.name} is required")
        for (invalid in check.invalid) println("${invalid.field.name}: ${invalid.message.orEmpty()}")
        return null
    }
    // Plain values by full name, as JSON; importValues takes the same.
    return form.exportValues()
    // endregion
}

/** The platform signer: a private key that never leaves the Android Keystore. */
fun useTheKeystore(viewer: PdfViewer, alias: String) {
    // region keystore-signer
    // The alias names a key the app generated or imported into the Keystore, with its certificate chain.
    // It throws `not-found` when the alias holds no private key.
    viewer.setSigner(AndroidKeyStoreSigner(alias))
    // endregion
}

/** A signing key of one person's own, made on this device the first time. Returns its certificate. */
suspend fun usePersonalKey(viewer: PdfViewer, alias: String, name: String): ByteArray {
    // region personal-key
    // Making a key can take a while, so it runs off the main thread.
    val certificate = withContext(Dispatchers.IO) {
        val store = AndroidKeyStoreSigner.androidKeyStore()
        if (!store.containsAlias(alias)) {
            // The quotes let the name hold a comma.
            val subject = X500Principal("CN=\"${name.filter { it != '"' && it != '\\' }}\"")
            val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN or KeyProperties.PURPOSE_VERIFY)
                .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256)
                .setCertificateSubject(subject)
                .build()
            KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore").run {
                initialize(spec)
                generateKeyPair()
            }
        }
        store.getCertificate(alias).encoded
    }
    viewer.setSigner(AndroidKeyStoreSigner(alias))
    // DER, for whoever should trust this person's signatures.
    return certificate
    // endregion
}

/** Signs the first unsigned signature field with artwork drawn in it, and saves. */
suspend fun signAField(viewer: PdfViewer, document: DocumentInfo, artwork: ByteArray): ByteArray? {
    // region sign
    val signatures = viewer.signatures(document)
    // Reads the signature fields and waits.
    signatures.refresh()
    val field = signatures.unsignedFields().firstOrNull()?.field ?: return null
    // The mark is the field's appearance: PDF, PNG or JPEG bytes. The signer is the viewer's, from setSigner.
    val done = signatures.sign(SignatureSignInput(field = field, mark = SignatureMarkSource(artwork)))
    println("signed ${done.signature.fieldName}")
    // Save incrementally: a rewrite would break the signature, and a signed document refuses one.
    return viewer.save(document, SaveMode.INCREMENTAL)
    // endregion
}

/** Validates every signature against the app's own trust anchors. */
suspend fun validateSignatures(context: Context, viewer: PdfViewer, document: DocumentInfo) {
    // region validate
    // Without anchors a good signature reads VALID_UNTRUSTED; the system's roots aren't consulted.
    val anchors = withContext(Dispatchers.IO) { TrustAnchors.fromAssets(context.assets, listOf("trust/root-ca.pem")) }
    viewer.setTrust(anchors)
    val signatures = viewer.signatures(document)
    signatures.refresh()
    for (verdict in signatures.validate()) {
        println("${verdict.signature.fieldName}: ${verdict.summary}")
    }
    // endregion
}

/**
 * Validates every signature against anchors the app's server sends as DER certificates, read
 * there from the EU trusted lists.
 */
suspend fun trustFromYourServer(viewer: PdfViewer, document: DocumentInfo, fetchAnchors: suspend () -> List<ByteArray>) {
    // region trust-from-server
    // Your server reads the lists and answers with the DER certificates to trust.
    val certificates = withContext(Dispatchers.IO) { fetchAnchors() }
    viewer.setTrust(
        trustedCertificates(
            certificates.map { der ->
                SignatureTrustedCertificate(der, uses = listOf(SignatureTrustUse.SIGNATURES), name = "EU trusted lists")
            },
        ),
    )
    val signatures = viewer.signatures(document)
    signatures.refresh()
    signatures.validate()
    val verdict = signatures.documentVerdict()
    println("${verdict?.shownSummary}, trusted through ${verdict?.decidedBy?.trustedThrough}")
    // endregion
}

/** Adds a required text field to a page. */
suspend fun designAField(viewer: PdfViewer, document: DocumentInfo, page: PageRef): FormField? {
    // region design
    val form = viewer.form(document)
    if (!form.canDesign()) return null
    val field = form.create(
        FormCreateFieldInput(
            family = FormFieldFamily.TEXT,
            name = "applicant.email",
            page = page,
            bounds = Rect(x = 72.0, y = 200.0, width = 240.0, height = 24.0),
            placeholder = "name@example.com",
        ),
    )
    // A patch changes the members it sets and keeps the rest.
    return form.update(field.fieldRef, FormFieldPatch(required = true, maxLength = 120u))
    // endregion
}

/** Follows the signature box the user taps, and draws a mark in it without sealing anything. */
suspend fun drawVisualSignatures(
    viewer: PdfViewer,
    document: DocumentInfo,
    askForMark: suspend (FormFieldRef) -> ByteArray?,
) {
    // region visual-signature
    // For a viewer built with .signature(SignatureConfig(mode = SignatureMode.VISUAL)).
    val signatures = viewer.signatures(document)
    check(signatures.mode() == SignatureMode.VISUAL)
    signatures.observeEvents().collect { event ->
        // Placing a mark clears the target, which arrives as a null field.
        val field = (event as? SignatureEventTargetChanged)?.field ?: return@collect
        if (signatures.signature(field)?.signed == true) {
            // A tap targets a signed field too. Show its details here if you like.
            signatures.setTarget(null)
            return@collect
        }
        val mark = askForMark(field)
        if (mark == null) {
            // Without this, a second tap on the same box reports nothing.
            signatures.setTarget(null)
        } else {
            try {
                signatures.place(SignatureMarkSource(mark), SignaturePlaceTargetField(field))
            } catch (e: PdfException) {
                println("the mark wasn't placed: ${e.detail}")
                signatures.setTarget(null)
            }
        }
    }
    // endregion
}

/** Seals the signer's part once every field and mark is in. */
suspend fun finishTheSignersPart(viewer: PdfViewer, document: DocumentInfo): ByteArray? {
    // region finish
    val signatures = viewer.signatures(document)
    signatures.refresh()
    if (!signatures.canFinish()) return null
    when (val result = signatures.finish()) {
        is SignatureFinishResultSigned -> return viewer.save(document, SaveMode.INCREMENTAL)
        is SignatureFinishResultIncomplete -> {
            // Nothing was signed.
            for (field in result.missing) println("${field.name} is empty")
            for (invalid in result.invalid) println("${invalid.field.name}: ${invalid.message.orEmpty()}")
            return null
        }
    }
    // endregion
}
