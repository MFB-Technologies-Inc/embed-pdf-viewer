package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import com.embedpdf.DocumentInfo
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.SignatureDocumentVerdict
import com.embedpdf.SignatureInfo
import com.embedpdf.SignatureKind
import com.embedpdf.SignatureSummary
import com.embedpdf.SignatureTrustStatus
import com.embedpdf.SignatureVerdict
import com.embedpdf.StageRevealOptions
import com.embedpdf.form
import com.embedpdf.signatures
import com.embedpdf.stage
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch

// region panel
/** What the panel shows, read in one go. */
class SignatureRows(
    val signatures: List<SignatureInfo> = emptyList(),
    val verdicts: List<SignatureVerdict> = emptyList(),
    val whole: SignatureDocumentVerdict? = null,
    val checking: Boolean = false,
    val failed: Boolean = false,
)

/** One line for the whole file, then a row for each signature that leads to its box. */
@Composable
fun SignaturesPanel(viewer: PdfViewer, document: DocumentInfo) {
    val scope = rememberCoroutineScope()
    val rows by produceState(SignatureRows(), viewer, document.id) {
        attempt {
            val signatures = viewer.signatures(document)
            signatures.refresh()
            // Pending checks send no event, so read again whenever the viewer changes.
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                value = SignatureRows(
                    signatures.signatures(),
                    signatures.verdicts().orEmpty(),
                    signatures.documentVerdict(),
                    signatures.hasPendingVerdicts(),
                    signatures.hasValidationFailed(),
                )
            }
        }
    }
    if (rows.signatures.isEmpty()) return // nothing is signed: no line at all
    Column {
        BasicText(statusLine(rows))
        if (rows.failed) {
            BasicText(
                "Check again",
                Modifier.clickable { scope.launch { attempt { viewer.signatures(document).validate() } } },
            )
        }
        for (info in rows.signatures) {
            val verdict = rows.verdicts.firstOrNull { it.signature.field == info.field }
            val state = when {
                rows.checking || (verdict == null && !rows.failed) -> "Checking…"
                verdict == null -> "Couldn't be checked"
                else -> label(verdict)
            }
            val name = if (info.kind == SignatureKind.TIMESTAMP) "Document timestamp" else info.fieldName
            BasicText(
                "$name: $state",
                Modifier.clickable { scope.launch { attempt { revealSignature(viewer, document, info) } } },
            )
        }
    }
}

/** The line for the whole file. */
fun statusLine(rows: SignatureRows): String {
    val whole = rows.whole
    return when {
        rows.checking -> "Checking the signatures…"
        rows.failed -> "The check failed"
        whole == null -> "Not checked yet"
        whole.shownSummary == SignatureSummary.VALID && !whole.invalidationPredicted -> "All signatures are valid"
        else -> "${label(whole.decidedBy)}: ${whole.decidedBy.signature.fieldName}"
    }
}

/** A few words for one verdict. */
fun label(verdict: SignatureVerdict): String = when {
    verdict.invalidationPredicted -> "Invalid once saved"
    verdict.shownSummary == SignatureSummary.VALID -> "Valid"
    verdict.shownSummary == SignatureSummary.INVALID -> "Invalid"
    verdict.shownSummary == SignatureSummary.INDETERMINATE -> "Couldn't be checked"
    verdict.trust == SignatureTrustStatus.UNKNOWN -> "Nobody could say who signed"
    else -> "Signer not trusted"
}
// endregion

// region reveal
/** Scrolls to a signature's box. False when it has none, as a document timestamp. */
suspend fun revealSignature(viewer: PdfViewer, document: DocumentInfo, signature: SignatureInfo): Boolean {
    val widget = signature.widget?.annotation ?: return false
    val box = viewer.form(document).widgetAnchor(widget) ?: return false
    if (box.bounds.width <= 0.0 || box.bounds.height <= 0.0) return false
    viewer.stage(document).reveal(box.page, StageRevealOptions(rect = box.bounds))
    return true
}
// endregion

/** Logs what the viewer refuses, for instance because the document was closed. */
internal suspend fun attempt(block: suspend () -> Unit) {
    try {
        block()
    } catch (e: PdfException) {
        Log.w("Signatures", e.detail)
    }
}
