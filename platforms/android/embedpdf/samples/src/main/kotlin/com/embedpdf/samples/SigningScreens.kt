package com.embedpdf.samples

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.embedpdf.FormField
import com.embedpdf.FormFieldFamily
import com.embedpdf.FormGroup
import com.embedpdf.FormGroupInput
import com.embedpdf.FormValidationResult
import com.embedpdf.FormWidgetAnchor
import com.embedpdf.SignatureConfig
import com.embedpdf.SignatureFinishResultIncomplete
import com.embedpdf.SignatureFinishResultSigned
import com.embedpdf.SignatureMode
import com.embedpdf.SignatureSigner
import com.embedpdf.StageRevealOptions
import com.embedpdf.SyncIdentity
import com.embedpdf.ToolId
import com.embedpdf.compose.PdfReader
import com.embedpdf.compose.ToolPicker
import com.embedpdf.form
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.localRect
import com.embedpdf.setSigner
import com.embedpdf.signatures
import com.embedpdf.stage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch

// The screens of a signing flow: the sender's toolbar, and the signer's reader, tag and bar.

// region sender-toolbar
/** A button for each signer, then one for each kind of field. A tap on the page places that field. */
@Composable
fun SenderToolbar(session: PdfReaderModel.Session, signers: List<FormGroupInput>) {
    val scope = rememberCoroutineScope()
    var groups by remember(session) { mutableStateOf(emptyList<FormGroup>()) }
    // The signers this sender may place fields for.
    var allowed by remember(session) { mutableStateOf(emptySet<String>()) }
    var current by remember(session) { mutableStateOf<String?>(null) }
    LaunchedEffect(session, signers) {
        attempt {
            val form = session.viewer.form(session.document)
            form.setGroups(signers)
            form.observeEvents().map { }.onStart { emit(Unit) }.collect {
                groups = form.groups()
                allowed = groups.map { it.id }.filter { form.canSetGroup(it) }.toSet()
                current = form.designGroup()
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        for (group in groups.filter { it.id in allowed }) {
            val mark = if (group.id == current) "✓ " else ""
            BasicText(
                mark + (group.label ?: group.id),
                Modifier.clickable {
                    scope.launch { attempt { session.viewer.form(session.document).setDesignGroup(group.id) } }
                },
            )
        }
    }
    val tools = session.tools
    if (tools != null && current != null) ToolPicker(tools, FIELD_TOOLS.keys.toList(), label = { FIELD_TOOLS.getValue(it) })
}

val FIELD_TOOLS = mapOf(
    ToolId("signer-signature") to "Signature",
    ToolId("signer-initials") to "Initials",
    ToolId("signer-name") to "Name",
    ToolId("signer-date-signed") to "Date",
)
// endregion

// region signer-model
/** The reader one signer gets: their own fields, and nothing else to change. */
fun signerModel(signer: SyncIdentity, groupId: String, actionScope: CoroutineScope) = PdfReaderModel(
    features = setOf(PdfReaderModel.Feature.SEARCH, PdfReaderModel.Feature.FORMS),
    configure = { builder ->
        builder
            .identity(signer)
            .scope(
                listOf(
                    "doc.open",
                    "doc.render",
                    "doc.annotate.read",
                    "doc.download",
                    "fields:fill:group=$groupId",
                    "fields:sign:group=$groupId",
                ),
            )
            .signature(SignatureConfig(mode = SignatureMode.FINISH))
    },
    actionScope = actionScope,
)

/** Opens the contract. Show `PdfReader(model)` once this returns true, so nobody sees the colors change. */
suspend fun openForSigner(
    model: PdfReaderModel,
    contract: ByteArray,
    groups: List<FormGroupInput>,
    key: SignatureSigner,
): Boolean {
    model.open(contract, name = "contract.pdf")
    val session = (model.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return false
    session.viewer.setSigner(key)
    session.viewer.form(session.document).setGroups(groups)
    return true
}
// endregion

// region tag
/** Pins a tag beside the first required field that is still empty. It moves with scroll and zoom. */
@Composable
fun TaggedReader(model: PdfReaderModel, session: PdfReaderModel.Session) {
    val next by produceState<Pair<FormFieldFamily, FormWidgetAnchor>?>(null, session) {
        attempt {
            val form = session.viewer.form(session.document)
            form.refresh()
            // Marks and values both change what's missing, so read again whenever the viewer changes.
            session.viewer.observeStateRevisions().onStart { emit(0) }.conflate().collect {
                val field = form.validate().missing.firstOrNull()
                val box = field?.widgets?.firstOrNull()?.annotationRef?.let { form.widgetAnchor(it) }
                value = if (field != null && box != null) field.family to box else null
            }
        }
    }
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        pageOverlay = { visiblePage, shown ->
            val info = shown.pageInfo(visiblePage)
            val (family, box) = next ?: return@PdfReader
            if (info != null && box.page == visiblePage.page) {
                val rect = visiblePage.localRect(box.bounds, info)
                Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                    BasicText(
                        if (family == FormFieldFamily.SIGNATURE) "Sign" else "Fill in",
                        Modifier
                            .absoluteOffset(rect.right.dp + 4.dp, rect.top.dp)
                            .background(Color.Yellow)
                            .padding(4.dp),
                    )
                }
            }
        },
    )
}
// endregion

// region finish-bar
/** Counts what's left, goes to the next field, and finishes once the person agrees. */
@Composable
fun SigningBar(session: PdfReaderModel.Session, askForConsent: suspend () -> Boolean, onSigned: suspend () -> Unit) {
    val scope = rememberCoroutineScope()
    var check by remember(session) { mutableStateOf<FormValidationResult?>(null) }
    var canFinish by remember(session) { mutableStateOf(false) }
    LaunchedEffect(session) {
        attempt {
            val form = session.viewer.form(session.document)
            val signatures = session.viewer.signatures(session.document)
            form.refresh()
            // isBusy() has no event, so read everything again whenever the viewer changes.
            session.viewer.observeStateRevisions().onStart { emit(0) }.conflate().collect {
                check = form.validate()
                canFinish = signatures.canFinish() && !signatures.isBusy()
            }
        }
    }
    val current = check ?: return
    val next = current.missing.firstOrNull()
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        BasicText("${current.required.size - current.missing.size} of ${current.required.size}")
        BasicText(
            "Next",
            Modifier.clickable(enabled = next != null) { scope.launch { attempt { next?.let { goTo(session, it) } } } },
        )
        BasicText(
            "Finish",
            Modifier.clickable(enabled = canFinish && next == null) {
                scope.launch {
                    attempt {
                        // The words the person agrees to are yours.
                        if (!askForConsent()) return@attempt
                        // The form layer's finish writes text that is still in an open editor first.
                        when (val result = session.form?.finish()) {
                            is SignatureFinishResultSigned -> onSigned()
                            is SignatureFinishResultIncomplete ->
                                (result.missing.firstOrNull() ?: result.invalid.firstOrNull()?.field)?.let { goTo(session, it) }
                            null -> Unit
                        }
                    }
                }
            },
        )
    }
}

/** Scrolls to a field, and opens its editor if it's a text field. */
private suspend fun goTo(session: PdfReaderModel.Session, field: FormField) {
    val form = session.viewer.form(session.document)
    val box = field.widgets.firstOrNull()?.annotationRef?.let { form.widgetAnchor(it) }
    if (box != null) session.viewer.stage(session.document).reveal(box.page, StageRevealOptions(rect = box.bounds))
    form.focus(field.fieldRef)
}
// endregion
