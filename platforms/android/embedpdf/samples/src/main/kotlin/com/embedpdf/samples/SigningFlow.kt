package com.embedpdf.samples

import com.embedpdf.DocumentInfo
import com.embedpdf.FormConfig
import com.embedpdf.FormCreateFieldInput
import com.embedpdf.FormFieldAssignmentAnyone
import com.embedpdf.FormFieldFamily
import com.embedpdf.FormFieldPatch
import com.embedpdf.FormGroupInput
import com.embedpdf.PageRef
import com.embedpdf.PdfViewer
import com.embedpdf.Rect
import com.embedpdf.RenderConfig
import com.embedpdf.SaveMode
import com.embedpdf.SignatureConfig
import com.embedpdf.SignatureFinishResultSigned
import com.embedpdf.SignatureMarkSource
import com.embedpdf.SignatureMode
import com.embedpdf.SignaturePlaceTargetField
import com.embedpdf.SignatureSigner
import com.embedpdf.StageConfig
import com.embedpdf.StageRevealOptions
import com.embedpdf.SyncIdentity
import com.embedpdf.TrustAnchors
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.form
import com.embedpdf.setSigner
import com.embedpdf.setTrust
import com.embedpdf.signatures
import com.embedpdf.stage
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// A signing flow: the sender names the signers and places their fields, and each signer fills
// in and signs their own part.

/** Says who the document's groups are. */
suspend fun nameTheSigners(viewer: PdfViewer, document: DocumentInfo) {
    // region name-groups
    // The PDF holds only the ids. The names and colors are your app's, for this open document.
    viewer.form(document).setGroups(
        listOf(
            FormGroupInput(id = "buyer", label = "Dana Smith", color = "#1a73e8"),
            FormGroupInput(id = "seller", label = "Lanternfield Ltd", color = "#188038"),
        ),
    )
    // endregion
}

/** Places the buyer's fields, and one that either signer may fill in. */
suspend fun placeTheBuyersFields(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region place-fields
    val form = viewer.form(document)
    if (!form.canSetGroup("buyer")) return

    suspend fun place(family: FormFieldFamily, name: String, purpose: String, top: Double, height: Double) {
        val field = form.create(
            FormCreateFieldInput(
                family = family,
                name = name,
                page = page,
                bounds = Rect(x = 72.0, y = top, width = 200.0, height = height),
                purpose = purpose,
                groupId = "buyer",
            ),
        )
        // The day of signing is written by finish, so nobody types it.
        val isDate = purpose == "date-signed"
        form.update(field.fieldRef, FormFieldPatch(required = !isDate, readOnly = isDate))
    }
    place(FormFieldFamily.TEXT, "buyer.name", purpose = "name", top = 520.0, height = 24.0)
    place(FormFieldFamily.TEXT, "buyer.date", purpose = "date-signed", top = 556.0, height = 24.0)
    place(FormFieldFamily.SIGNATURE, "buyer.signature", purpose = "signature", top = 592.0, height = 48.0)

    // A field for anyone takes the right to put fields in every group.
    if (form.canAssign(FormFieldAssignmentAnyone)) {
        form.create(
            FormCreateFieldInput(
                family = FormFieldFamily.TEXT,
                name = "delivery.date",
                page = page,
                bounds = Rect(x = 320.0, y = 520.0, width = 200.0, height = 24.0),
                assignment = FormFieldAssignmentAnyone,
            ),
        )
    }
    // endregion
}

/** Gives fields that are already in the form to a signer, or takes them back. */
suspend fun giveFieldsToTheSeller(viewer: PdfViewer, document: DocumentInfo) {
    // region assign
    val form = viewer.form(document)
    form.refresh()
    val fields = form.fields().filter { it.name.startsWith("seller.") }.map { it.fieldRef }
    // One step to undo, whatever the number of fields. `null` instead of an id takes them out of any group.
    form.moveToGroup(fields, "seller")
    // endregion
}

/** The viewer for one signer: their own fields, and nothing else to change. */
fun signerConfig(signer: SyncIdentity, groupId: String): ViewerConfig {
    // region signer-config
    val config = ViewerConfigBuilder()
        .identity(signer) // SyncIdentity(userId = "u_381", displayName = "Dana Smith")
        .scope(
            listOf(
                "doc.open",
                "doc.render",
                "doc.annotate.read", // to show the notes and stamps the signature covers
                "doc.download", // to save the signed file
                "fields:fill:group=$groupId",
                "fields:sign:group=$groupId",
            ),
        )
        .render(RenderConfig())
        .stage(StageConfig())
        .interaction()
        .form(FormConfig())
        .signature(SignatureConfig(mode = SignatureMode.FINISH))
        .build()
    // endregion
    return config
}

/** Fills in what the app knows about the signer, once, when they start. */
suspend fun startSigning(viewer: PdfViewer, document: DocumentInfo) {
    // region prefill
    val form = viewer.form(document)
    form.refresh()
    val result = form.prefill()
    for (field in result.failed) println("${field.name}: ${field.error.message}")
    // endregion
}

/** Keeps a "2 of 5" counter current while the signer works. */
suspend fun followProgress(viewer: PdfViewer, document: DocumentInfo, show: (done: Int, total: Int) -> Unit) {
    // region progress
    val form = viewer.form(document)
    val signatures = viewer.signatures(document)
    suspend fun count() {
        val check = form.validate()
        show(check.required.size - check.missing.size, check.required.size)
    }
    coroutineScope {
        val changed = Channel<Unit>(Channel.CONFLATED)
        // UNDISPATCHED subscribes before the first count, so a change made during it still arrives.
        launch(start = CoroutineStart.UNDISPATCHED) {
            form.observeEvents().collect { changed.trySend(Unit) }
            changed.close() // the document closed
        }
        // Marks arrive as signature events, everything else as form events.
        launch(start = CoroutineStart.UNDISPATCHED) {
            signatures.observeEvents().collect { changed.trySend(Unit) }
        }
        form.refresh()
        count()
        for (change in changed) count()
    }
    // endregion
}

/** Takes the signer to the first required field that is still empty. */
suspend fun goToWhatIsLeft(viewer: PdfViewer, document: DocumentInfo): Boolean {
    // region next
    val form = viewer.form(document)
    val next = form.validate().missing.firstOrNull() ?: return false
    val box = next.widgets.firstOrNull()?.annotationRef?.let { form.widgetAnchor(it) }
    if (box != null) viewer.stage(document).reveal(box.page, StageRevealOptions(rect = box.bounds))
    // Opens a text field's editor. A checkbox, a list or a signature field takes no cursor.
    form.focus(next.fieldRef)
    // endregion
    return true
}

/** The sender's scope: place fields for both parties, and change nothing they fill in. */
fun senderScope(): List<String> {
    // region sender-scope
    val scope = listOf(
        "doc.open",
        "doc.render",
        "doc.annotate.read",
        "doc.annotate.modify", // to move, resize and restyle the boxes
        "doc.forms.modify",
        "doc.download",
        "fields:set-group:group=buyer",
        "fields:set-group:group=seller",
        "fields:set-group:all", // only when some fields are for anyone
    )
    // endregion
    return scope
}

/** The seller signs the file the buyer's viewer saved, and a viewer of your own checks the result. */
suspend fun signAsTheSeller(
    signedByBuyer: ByteArray,
    seller: SyncIdentity,
    sellersKey: SignatureSigner,
    mark: ByteArray,
    groups: List<FormGroupInput>,
    companyRoot: ByteArray,
): ByteArray? {
    // region second-signer
    val viewer = PdfViewer(signerConfig(seller, "seller"))
    val finished = try {
        viewer.start()
        viewer.setSigner(sellersKey)
        val document = viewer.open(signedByBuyer, name = "contract.pdf")
        viewer.form(document).setGroups(groups)
        viewer.form(document).prefill()
        val signatures = viewer.signatures(document)
        signatures.refresh()
        val field = signatures.unsignedFields().firstOrNull { signatures.canSign(it.field) }?.field ?: return null
        signatures.place(SignatureMarkSource(mark), SignaturePlaceTargetField(field))
        // Incomplete means the seller has something left to fill in. Nothing is signed then.
        if (signatures.finish() !is SignatureFinishResultSigned) return null
        viewer.save(document, SaveMode.INCREMENTAL)
    } finally {
        viewer.close()
    }

    val checker = PdfViewer(ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
    try {
        checker.start()
        checker.setTrust(TrustAnchors.fromBytes(companyRoot))
        val document = checker.open(finished, name = "contract.pdf")
        for (verdict in checker.signatures(document).validate()) {
            println("${verdict.signature.fieldName}: ${verdict.shownSummary}, ${verdict.signerName}")
        }
    } finally {
        checker.close()
    }
    return finished
    // endregion
}
