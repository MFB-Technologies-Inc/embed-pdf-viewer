package com.embedpdf.samples

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.embedpdf.ActionAlertOptions
import com.embedpdf.ActionContext
import com.embedpdf.ActionExecutor
import com.embedpdf.ActionExecutorCompletion
import com.embedpdf.ActionOrigin
import com.embedpdf.ActionPolicyDecision
import com.embedpdf.ActionPolicyPatch
import com.embedpdf.ActionSourceApi
import com.embedpdf.ActionSourceDocument
import com.embedpdf.ActionSubmitHandler
import com.embedpdf.ActionSubmitRequest
import com.embedpdf.ActionTreeSourceDocument
import com.embedpdf.ActionTriggerEventActivate
import com.embedpdf.ActionTriggerEventDocument
import com.embedpdf.ActionTriggerPage
import com.embedpdf.ActionUiContext
import com.embedpdf.ActionUiHandler
import com.embedpdf.ActionUiSupport
import com.embedpdf.ActionUriOptions
import com.embedpdf.ActionsCapability
import com.embedpdf.ActionsConfig
import com.embedpdf.ActionsEventDiagnosticReported
import com.embedpdf.ActionsEventExecuted
import com.embedpdf.ActionsEventScriptFailed
import com.embedpdf.ActionsJavaScriptSettingsPatch
import com.embedpdf.ActionsScriptIdentity
import com.embedpdf.ActionsSettingsPatch
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentTriggerEvent
import com.embedpdf.FormSubmissionEntry
import com.embedpdf.HostFailure
import com.embedpdf.LinkActivationDestination
import com.embedpdf.LinkActivationDispatched
import com.embedpdf.LinkActivationNamed
import com.embedpdf.LinkActivationNone
import com.embedpdf.LinkActivationOpenedUri
import com.embedpdf.LinkActivationReported
import com.embedpdf.LinkActivationRevealed
import com.embedpdf.LinkActivationUri
import com.embedpdf.LinkEventActivated
import com.embedpdf.LinkItem
import com.embedpdf.OpenSequence
import com.embedpdf.PageEventKind
import com.embedpdf.PageRef
import com.embedpdf.PartialActionPolicyRow
import com.embedpdf.PdfActionNode
import com.embedpdf.PdfActionTree
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Registration
import com.embedpdf.ResourceStatus
import com.embedpdf.ScriptPhase
import com.embedpdf.StageConfig
import com.embedpdf.StageVisiblePage
import com.embedpdf.TriggerGates
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.actions
import com.embedpdf.annotations
import com.embedpdf.decode
import com.embedpdf.link
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.models.localRect
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

// Links, the actions a PDF carries, and what the app does with each.

/** Lists a page's links with a label a person can read. */
suspend fun readLinks(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region read-links
    val links = viewer.link(document)
    links.ensureLoaded(page) // links() is empty until the page's links have loaded
    for (link in links.links(page)) {
        println("${links.label(link)} at ${link.bounds}")
    }
    // endregion
}

/** Follows a link and does the part that is the app's. */
suspend fun followLink(context: Context, viewer: PdfViewer, document: DocumentInfo, link: LinkItem) {
    // region follow-link
    when (val outcome = viewer.link(document).activate(link)) {
        is LinkActivationRevealed -> {} // the stage has already scrolled there
        is LinkActivationUri -> openLink(context, outcome.uri)
        is LinkActivationOpenedUri -> {} // your ViewerUriOpener has it: don't open it again
        is LinkActivationNamed -> println("the link asks for ${outcome.name}")
        is LinkActivationDestination -> println("show ${outcome.destinationJson} yourself")
        is LinkActivationReported -> println("not followed: ${outcome.targetJson}")
        is LinkActivationDispatched -> {} // the actions plugin has it
        is LinkActivationNone -> {}
    }
    // endregion
}

// region link-buttons
/** A button TalkBack can reach for each link on a page. Use it in a page overlay. */
@Composable
fun LinkButtons(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    val info = session.pageInfo(visiblePage) ?: return
    val scope = rememberCoroutineScope()
    val links by produceState(emptyList<Pair<LinkItem, String>>(), session, visiblePage.page) {
        value = try {
            // With the reader's TOOLS on, the annotations hold the links, and ensureLoaded doesn't wait for them.
            if (session.overlay != null) {
                val annotations = session.viewer.annotations(session.document)
                if (annotations.status() != ResourceStatus.READY) annotations.refresh()
            }
            val links = session.viewer.link(session.document)
            links.ensureLoaded(visiblePage.page)
            links.links(visiblePage.page).map { it to links.label(it) }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
            emptyList()
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for ((link, label) in links) {
            val rect = visiblePage.localRect(link.bounds, info)
            // Semantics only: a touch still goes to the reader under it.
            Box(
                Modifier
                    .absoluteOffset(rect.left.dp, rect.top.dp)
                    .size(rect.width().dp, rect.height().dp)
                    .semantics {
                        role = Role.Button
                        contentDescription = label
                        onClick {
                            scope.launch {
                                try {
                                    // The reader's onLinkActivation gets the outcome, as it does for a tap.
                                    session.viewer.link(session.document).activate(link)
                                } catch (e: PdfException) {
                                    Log.w("Reader", e.detail)
                                }
                            }
                            true
                        }
                    },
            )
        }
    }
}
// endregion

/** A viewer whose documents can't send forms, and whose open actions never run. */
fun cautiousActions(): ViewerConfig {
    // region action-policy
    val config = ViewerConfigBuilder()
        .stage(StageConfig())
        .actions(
            ActionsConfig(
                // Rows and columns you leave out keep their defaults.
                policy = ActionPolicyPatch(submitForm = PartialActionPolicyRow(user = ActionPolicyDecision.BLOCK)),
                openSequence = OpenSequence.OFF,
                triggers = TriggerGates(document = true, page = false, annotation = true),
            ),
        )
        .build()
    // endregion
    return config
}

/** Stops web links from now on, in every open document. */
suspend fun blockWebLinks(viewer: PdfViewer, document: DocumentInfo) {
    // region update-policy
    viewer.actions(document).updatePolicy(
        ActionPolicyPatch(uri = PartialActionPolicyRow(user = ActionPolicyDecision.BLOCK)),
    )
    // endregion
}

// region ui-handler
class AppActionHandler(
    private val context: Context,
    private val showMessage: (String) -> Unit,
    private val printDocument: () -> Unit,
    private val showPage: (Int) -> Unit,
) : ActionUiHandler {
    // The viewer calls these on its own thread: hand the work to the main one and return.
    private val main = Handler(Looper.getMainLooper())

    override fun openUri(uri: String, options: ActionUriOptions) {
        main.post { openLink(context, uri) }
    }

    override fun alert(message: String, options: ActionAlertOptions) {
        // A script can also call this as the document opens, or as a pointer passes over a field.
        // The document's own scripts can run at a click, and then only the phase tells.
        if (options.origin == ActionOrigin.USER && options.phase == ScriptPhase.USER) main.post { showMessage(message) }
    }

    override fun print(context: ActionUiContext?) {
        // No context: a Print action that the `print` row let through. Otherwise a script asks, whatever the row says.
        val byUser = context == null || (context.origin == ActionOrigin.USER && context.phase == ScriptPhase.USER)
        if (byUser) main.post { printDocument() }
    }

    // Zero-based, and whatever number the script gave: check it against the page count.
    override fun gotoPage(page: Double, context: ActionUiContext) {
        main.post { showPage(page.toInt()) }
    }
}
// endregion

/** Installs the handler for one document. */
suspend fun handleActions(viewer: PdfViewer, document: DocumentInfo, handler: AppActionHandler): Registration {
    // region install-ui-handler
    // One document's handler. Do this after each open; unregister() takes it out again.
    val registration = viewer.actions(document).setUiHandler(handler)
    // endregion
    return registration
}

// region submit-handler
class AppSubmitHandler(
    private val allowedHost: String,
    private val send: (Uri, List<FormSubmissionEntry>) -> Unit,
) : ActionSubmitHandler {
    override fun submit(request: ActionSubmitRequest) {
        // The PDF chose this address too, and no scheme check has run on it.
        val address = Uri.parse(request.url.orEmpty())
        require(address.scheme == "https" && address.host == allowedHost) { "won't send a form to $address" }
        // Returning accepts the submission. Queue the request: this is the viewer's thread.
        send(address, request.entries)
    }
}
// endregion

/** Installs the submit handler for one document. */
suspend fun handleSubmissions(viewer: PdfViewer, document: DocumentInfo, handler: AppSubmitHandler) {
    // region install-submit-handler
    viewer.actions(document).setSubmitHandler(handler)
    // endregion
}

/** Looks at what a document runs when it opens, and runs it only when it's complete. */
suspend fun runOpenAction(viewer: PdfViewer, document: DocumentInfo) {
    // region run-action
    val actions = viewer.actions(document)
    val event = DocumentTriggerEvent.OPEN
    val tree = actions.actionTree(ActionTreeSourceDocument(event)) ?: return // it has none
    println("starts with ${tree.rootType()}: ${tree.json()}")

    val context = ActionContext(ActionOrigin.LIFECYCLE, ActionSourceDocument, ActionTriggerEventDocument(event))
    if (actions.canExecute(tree, context)) {
        val result = actions.execute(tree, context)
        println("${result.status}: ${result.nodes.map { it.nodeType to it.status }}")
    }
    // endregion
}

/** Runs the go-to actions of a document shown without the stage plugin. */
suspend fun showGotoTargets(viewer: PdfViewer, document: DocumentInfo, show: (String) -> Unit): Registration {
    // region executor
    val registration = viewer.actions(document).registerExecutor(
        "goto",
        object : ActionExecutor {
            override fun execute(node: PdfActionNode, context: ActionContext, completion: ActionExecutorCompletion) {
                // The viewer's thread again. Answer through `completion`, now or later.
                try {
                    show(node.json())
                    completion.executed()
                } catch (e: Exception) {
                    completion.failed(HostFailure(e).detail) // an exception that gets out stops the viewer
                }
            }
        },
    )
    // endregion
    return registration
}

/** Tells scripts who the user is, in place of the document's own user. */
suspend fun setScriptUser(viewer: PdfViewer, document: DocumentInfo) {
    // region script-identity
    viewer.actions(document).updateSettings(
        ActionsSettingsPatch(
            javascript = ActionsJavaScriptSettingsPatch(
                // Empty text gives a script nothing. A field left out keeps what you set before,
                // or else what the document's user says.
                identity = ActionsScriptIdentity(name = "Reader", loginName = "", corporation = "", email = ""),
            ),
        ),
    )
    // endregion
}

/** Reports a page turn, for an app that shows one page at a time and draws it itself. */
suspend fun reportPageTurn(viewer: PdfViewer, document: DocumentInfo, previous: PageRef?, current: PageRef) {
    // region page-events
    val actions = viewer.actions(document)
    if (previous != null) { // null for the first page shown
        actions.dispatch(ActionTriggerPage(PageEventKind.CLOSE, previous))
        actions.dispatch(ActionTriggerPage(PageEventKind.INVISIBLE, previous))
    }
    actions.dispatch(ActionTriggerPage(PageEventKind.VISIBLE, current))
    val opened = actions.dispatch(ActionTriggerPage(PageEventKind.OPEN, current))
    println("page actions: ${opened.status}") // problems come back here and as events, not thrown
    // endregion
}

/** Closes a document after the actions it has for closing. */
suspend fun closeWithActions(viewer: PdfViewer, document: DocumentInfo) {
    // region prepare-close
    viewer.actions(document).prepareClose()
    viewer.close(document)
    // endregion
}

/** Logs what a document's actions did. */
suspend fun CoroutineScope.logActions(viewer: PdfViewer, document: DocumentInfo) {
    // region action-events
    val actions = viewer.actions(document)
    launch {
        actions.observeEvents().collect { event ->
            when (event) {
                is ActionsEventExecuted -> println("ran: ${event.event.result.status}")
                is ActionsEventDiagnosticReported -> println("${event.event.code}: ${event.event.action}")
                is ActionsEventScriptFailed -> println("script failed: ${event.event.error}")
                else -> {}
            }
        }
    }
    // endregion
}

/** Runs scripts for clicks and field values, but not the ones a document runs on its own. */
suspend fun blockOpeningScripts(viewer: PdfViewer, document: DocumentInfo) {
    // region block-opening-scripts
    viewer.actions(document).updatePolicy(
        ActionPolicyPatch(javascript = PartialActionPolicyRow(lifecycle = ActionPolicyDecision.BLOCK)),
    )
    // endregion
}

// region link-list
@Composable
fun LinkList(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val rows by produceState(emptyList<Pair<LinkItem, String>>(), session) {
        value = emptyList() // another document's links don't go away by themselves
        try {
            val links = session.viewer.link(session.document)
            // With the reader's TOOLS on, the annotations hold the links.
            if (session.overlay != null) session.viewer.annotations(session.document).refresh()
            for (page in session.pages) {
                links.ensureLoaded(page.page)
                value += links.links(page.page).map { it to links.label(it) }
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    LazyColumn(modifier) {
        items(rows) { (link, label) ->
            TextButton(onClick = {
                scope.launch {
                    try {
                        // The reader's onLinkActivation gets the outcome, as it does for a tap.
                        session.viewer.link(session.document).activate(link)
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail)
                    }
                }
            }) { Text(label) }
        }
    }
}
// endregion

/** Runs until the document closes. Start it right after the open. */
suspend fun countFollowedLinks(viewer: PdfViewer, document: DocumentInfo, record: (String) -> Unit) {
    // region followed-links
    viewer.link(document).observeEvents().collect { event ->
        if (event is LinkEventActivated) record(event.event.targetJson)
    }
    // endregion
}

/** One action, run as a click and as the document's own. */
suspend fun tryARule(viewer: PdfViewer, document: DocumentInfo) {
    // region try-a-rule
    val actions = viewer.actions(document)
    actions.updatePolicy(ActionPolicyPatch(uri = PartialActionPolicyRow(user = ActionPolicyDecision.BLOCK)))
    val link = PdfActionTree.decode(
        """{"root":{"type":"uri","subtype":"URI","uri":"https://example.com","isMap":false,"next":[]},"incomplete":false,"warnings":[]}""",
    )
    for (origin in listOf(ActionOrigin.USER, ActionOrigin.LIFECYCLE)) {
        val result = actions.execute(link, ActionContext(origin, ActionSourceApi, ActionTriggerEventActivate))
        println("$origin: ${result.status}, ${result.diagnostics.map { it.message }}")
    }
    // endregion
}

// region named-button
/** Get [actions] once, with `viewer.actions(document)`, and keep it. */
@Composable
fun NamedActionButton(viewer: PdfViewer, actions: ActionsCapability, name: String, label: String) {
    val scope = rememberCoroutineScope()
    val canRun by remember(actions, name) {
        viewer.follow { actions.canExecuteNamed(name) }
    }.collectAsState(false)
    TextButton(
        enabled = canRun,
        onClick = {
            scope.launch {
                try {
                    actions.executeNamed(name)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail) // the document closed, say
                }
            }
        },
    ) { Text(label) }
}
// endregion

/** For documents of your own that print as they open. */
fun selfPrintingActions(): ActionsConfig {
    // region self-print
    val config = ActionsConfig(
        policy = ActionPolicyPatch(print = PartialActionPolicyRow(lifecycle = ActionPolicyDecision.ADAPTER)),
    )
    // endregion
    return config
}

// region self-print-handler
/** Prints what the document asks for, also as it opens. Only for files of your own. */
class SelfPrintHandler(private val printDocument: () -> Unit) : ActionUiHandler {
    private val main = Handler(Looper.getMainLooper())

    override fun print(context: ActionUiContext?) {
        val byUser = context == null || (context.origin == ActionOrigin.USER && context.phase == ScriptPhase.USER)
        val byDocument = context?.origin == ActionOrigin.LIFECYCLE // a script that runs as it opens, say
        if (byUser || byDocument) main.post { printDocument() }
    }

    override fun openUri(uri: String, options: ActionUriOptions) {}
    override fun alert(message: String, options: ActionAlertOptions) {}
    override fun gotoPage(page: Double, context: ActionUiContext) {}
}
// endregion

/** Installs a handler that only prints. */
suspend fun installSelfPrint(viewer: PdfViewer, document: DocumentInfo, handler: SelfPrintHandler) {
    // region install-self-print
    // Before anything shows the document: the opening runs once, as soon as its first page is on screen.
    viewer.actions(document).setUiHandler(
        handler,
        ActionUiSupport(openUri = false, alert = false, gotoPage = false),
    )
    // endregion
}
