package com.embedpdf.samples

import android.util.Log
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.embedpdf.AnnotationCommentPermissions
import com.embedpdf.AnnotationCommentThread
import com.embedpdf.AnnotationThreadStatus
import com.embedpdf.PdfException
import com.embedpdf.SaveMode
import com.embedpdf.ToolId
import com.embedpdf.annotations
import com.embedpdf.compose.PdfReader
import com.embedpdf.models.PdfReaderModel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

// Screens for comments: a panel beside the reader, and a review with a verdict.

// region comments-panel
/** The document's comments, reloaded whenever one changes. `null` until the first load. */
@Composable
fun rememberComments(session: PdfReaderModel.Session): State<List<AnnotationCommentThread>?> =
    produceState<List<AnnotationCommentThread>?>(null, session) {
        val oneAtATime = Mutex() // so an older list never replaces a newer one
        suspend fun reload() = oneAtATime.withLock { value = loadComments(session.viewer, session.document) }
        try {
            coroutineScope {
                followComments(session.viewer, session.document) { reload() }
                reload()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }

@Composable
fun CommentsPanel(session: PdfReaderModel.Session, threads: List<AnnotationCommentThread>, modifier: Modifier = Modifier) {
    LazyColumn(modifier) {
        items(threads, key = { it.root.annotationRef.toString() }) { thread -> ThreadRow(session, thread) }
    }
}

@Composable
private fun ThreadRow(session: PdfReaderModel.Session, thread: AnnotationCommentThread) {
    val scope = rememberCoroutineScope()
    var draft by rememberSaveable { mutableStateOf("") }
    val root = thread.root.annotationRef
    val allowed by produceState<AnnotationCommentPermissions?>(null, thread) {
        value = try {
            session.viewer.annotations(session.document).threads.permissions(root)
        } catch (e: PdfException) {
            null
        }
    }
    fun run(action: suspend () -> Unit) {
        scope.launch {
            try {
                action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    Column(Modifier.clickable { run { jumpToAComment(session.viewer, session.document, thread) } }.padding(12.dp)) {
        for (comment in listOf(thread.root) + thread.replies) {
            Text("${comment.author ?: "No name"}, ${comment.modifiedAt ?: "no date"}")
            Text(comment.contents.orEmpty())
        }
        val resolved = thread.status == "completed"
        if (allowed?.canSetStatus == true) {
            TextButton(onClick = {
                run {
                    val status = if (resolved) AnnotationThreadStatus.NONE else AnnotationThreadStatus.COMPLETED
                    session.viewer.annotations(session.document).threads.setStatus(status, root)
                }
            }) { Text(if (resolved) "Reopen" else "Resolve") }
        }
        if (allowed?.canReply == true) {
            TextField(draft, onValueChange = { draft = it }, placeholder = { Text("Reply") })
            TextButton(
                onClick = {
                    run {
                        session.viewer.annotations(session.document).threads.reply(root, draft)
                        draft = ""
                    }
                },
                enabled = draft.isNotBlank(),
            ) { Text("Send") }
        }
    }
}
// endregion

// region review-screen
/** Your app's own status for the document. A PDF has no field for it, so store it yourself. */
enum class Verdict { APPROVED, CHANGES_REQUESTED }

/** [onVerdict] gets the verdict and, with an approval, the reviewed PDF. */
@Composable
fun ReviewScreen(
    model: PdfReaderModel,
    checks: List<String>,
    onVerdict: (Verdict, ByteArray?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val phase by model.phase.collectAsState()
    val session = (phase as? PdfReaderModel.Phase.Ready)?.session
    Row(modifier) {
        PdfReader(model, Modifier.weight(1f))
        if (session != null) ReviewSide(session, checks, onVerdict, Modifier.width(320.dp).fillMaxHeight())
    }
}

@Composable
private fun ReviewSide(
    session: PdfReaderModel.Session,
    checks: List<String>,
    onVerdict: (Verdict, ByteArray?) -> Unit,
    modifier: Modifier,
) {
    val scope = rememberCoroutineScope()
    val threads by rememberComments(session)
    var ticked by remember(session) { mutableStateOf(emptySet<String>()) }
    val settled = setOf("accepted", "rejected", "cancelled", "completed")
    val open = threads?.count { it.status !in settled }
    fun run(action: suspend () -> Unit) {
        scope.launch {
            try {
                action()
            } catch (e: PdfException) {
                Log.w("Reader", e.detail)
            }
        }
    }

    Column(modifier) {
        for (check in checks) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(check in ticked, onCheckedChange = { ticked = if (it) ticked + check else ticked - check })
                Text(check)
            }
        }
        Text(if (open == null) "Loading…" else "$open open comments")
        Row {
            Button(
                onClick = { run { onVerdict(Verdict.APPROVED, session.viewer.save(session.document, SaveMode.INCREMENTAL)) } },
                enabled = ticked.size == checks.size && open == 0,
            ) { Text("Approve") }
            TextButton(onClick = {
                onVerdict(Verdict.CHANGES_REQUESTED, null)
                // The next tap on the page leaves a note that says what to change.
                run { session.tools?.activate(ToolId.NOTE) }
            }) { Text("Request changes") }
        }
        CommentsPanel(session, threads.orEmpty(), Modifier.weight(1f))
    }
}
// endregion
