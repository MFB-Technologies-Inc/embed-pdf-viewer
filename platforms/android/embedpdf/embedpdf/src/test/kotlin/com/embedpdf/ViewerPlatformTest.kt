package com.embedpdf

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.coroutines.cancellation.CancellationException

/** What the app does for the viewer outside it, over the real engine: open an address, save, pick, show a message. */
class ViewerPlatformTest {
    private companion object {
        const val TARGET = "https://example.invalid/target"
        val CONFIG = ViewerConfig(
            interaction = true, annotation = "", link = true, outline = true, commands = true,
            standardCommands = listOf(StandardCommandList.DOCUMENT),
            actions = ActionsConfig(openSequence = OpenSequence.OFF),
        )
        val USER = ActionContext(origin = ActionOrigin.USER, source = ActionSourceApi, event = ActionTriggerEventActivate)
    }

    private data class Opened(val viewer: PdfViewer, val document: DocumentInfo, val page: PageRef)

    /** `features.pdf`, whose first page has a link to a website at (100, 145). */
    private suspend fun opened(config: ViewerConfig = CONFIG): Opened {
        val viewer = started(config)
        val document = viewer.open(Fixture.bytes("features"))
        viewer.annotations(document).refresh()
        return Opened(viewer, document, viewer.pages(document)[0].page)
    }

    private class Saver(private val outcome: SaveOutcome = SaveOutcome.SAVED, private val answer: suspend (ViewerFile) -> Unit = {}) : ViewerFileSaver {
        val calls = CopyOnWriteArrayList<Pair<ViewerFile, SaveFileContext>>()

        override suspend fun saveFile(file: ViewerFile, context: SaveFileContext): SaveOutcome {
            calls += file to context
            answer(file)
            return outcome
        }
    }

    private class Opener(private val fails: Boolean = false) : ViewerUriOpener {
        val opened = Channel<Pair<String, String?>>(Channel.UNLIMITED)

        override suspend fun openUri(address: String, documentId: String?) {
            opened.send(address to documentId)
            if (fails) throw IllegalStateException("no browser")
        }
    }

    private class Clipboard(private val throws: Boolean = false) : StandardCommandsPlatform {
        val saved = CopyOnWriteArrayList<String>()

        override fun saveFile(bytes: ByteArray, fileName: String, contentType: String) {
            if (throws) throw IllegalStateException("disk full")
            saved += fileName
        }

        override fun copyText(text: String, completion: StandardCommandCompletion) = completion.finish()

        override fun copyImage(png: ByteArray, completion: StandardCommandCompletion) = completion.finish()
    }

    // ── saving ──

    @Test
    fun aStoredSaveIsSaved() = viewerTest {
        val (viewer, document) = opened()
        val saver = Saver()
        viewer.setPlatform(saver)
        assertEquals(SaveOutcome.SAVED, viewer.saveDocument(document))
        val (file, context) = saver.calls.single()
        assertEquals(SaveFileContext(document.id, SaveFileKindDocument), context)
        assertEquals("application/pdf", file.contentType)
        assertEquals("%PDF", String(file.bytes, 0, 4, Charsets.US_ASCII))
        // What the app was given is a whole PDF.
        assertEquals(document.pageCount, viewer.open(file.bytes).pageCount)
        viewer.destroy()
    }

    @Test
    fun aCancelledSaveIsCancelledAndTheNextOneRuns() = viewerTest {
        val (viewer, document) = opened()
        viewer.setPlatform(Saver(SaveOutcome.CANCELLED))
        assertEquals(SaveOutcome.CANCELLED, viewer.saveDocument(document))
        viewer.setPlatform(Saver())
        assertEquals(SaveOutcome.SAVED, viewer.saveDocument(document))
        viewer.destroy()
    }

    @Test
    fun aSaveThatThrowsFailsWithTheAppsErrorAndTheNextOneRuns() = viewerTest {
        val (viewer, document) = opened()
        val errors = ArrayDeque<Throwable>(
            listOf(
                PdfException(PdfException.Code.PERMISSION_DENIED, "the folder is read-only", "ReadOnlyError"),
                java.io.IOException("the disk is gone"),
                AssertionError("a bug"),
            ),
        )
        viewer.setPlatform(Saver { errors.removeFirstOrNull()?.let { throw it } })
        assertEquals("the folder is read-only", expectCode(PdfException.Code.PERMISSION_DENIED) { viewer.saveDocument(document) }.detail)
        assertEquals("the disk is gone", expectCode(PdfException.Code.OPERATION_FAILED) { viewer.saveDocument(document) }.detail)
        assertEquals("a bug", expectCode(PdfException.Code.OPERATION_FAILED) { viewer.saveDocument(document) }.detail)
        assertEquals(SaveOutcome.SAVED, viewer.saveDocument(document))
        viewer.destroy()
    }

    /** Only the returned answer is the user's cancel. A thrown one says that the app's own work was cancelled. */
    @Test
    fun aThrownCancelFailsTheSave() = viewerTest {
        val (viewer, document) = opened()
        val commands = viewer.commands()
        for ((thrown, says) in listOf(
            CancellationException("the upload's scope ended") to "the upload's scope ended",
            PdfException(PdfException.Code.OPERATION_CANCELLED, "the prompt was closed", "AbortError") to "the prompt was closed",
            // Rust reads an engine's own code for an abort as a cancel, and the name under a code it doesn't know.
            PdfException(PdfException.Code("Aborted"), "the engine stopped", "EngineError") to "the engine stopped",
            PdfException(PdfException.Code("quota-exceeded"), "no space", "AbortError") to "no space",
            PdfException(PdfException.Code("quota-exceeded"), "the account is full", "QuotaError") to "the account is full",
        )) {
            viewer.setPlatform(Saver { throw thrown })
            assertEquals(says, expectCode(PdfException.Code.OPERATION_FAILED) { viewer.saveDocument(document) }.detail)
            assertEquals(says, expectCode(PdfException.Code.OPERATION_FAILED) { commands.execute("document:download", document) }.detail)
        }
        viewer.setPlatform(Saver { withTimeout(1) { awaitCancellation() } })
        expectCode(PdfException.Code.OPERATION_FAILED) { viewer.saveDocument(document) }
        viewer.destroy()
    }

    /** [text] ends in half of a surrogate pair, which has no UTF-8 form. */
    private val halfAPair = "can't store \uD83D"

    /** An exception that can't even say what happened. */
    private class Unreadable : RuntimeException() {
        override val message: String get() = throw IllegalStateException("no message")
    }

    /** What an app throws may hold text the bindings can't encode. The save still ends, and the next one runs. */
    @Test
    fun aSaverErrorWithHalfASurrogatePairEndsItsSave() = viewerTest {
        val (viewer, document) = opened()
        val errors = ArrayDeque<Throwable>(
            listOf(
                java.io.IOException(halfAPair),
                PdfException(PdfException.Code.PERMISSION_DENIED, halfAPair, "Read\uDC00Only"),
                Unreadable(),
            ),
        )
        viewer.setPlatform(Saver { errors.removeFirstOrNull()?.let { throw it } })
        withTimeout(20_000) {
            assertEquals("can't store \uFFFD", expectCode(PdfException.Code.OPERATION_FAILED) { viewer.saveDocument(document) }.detail)
            val refused = expectCode(PdfException.Code.PERMISSION_DENIED) { viewer.saveDocument(document) }
            assertEquals("can't store \uFFFD", refused.detail)
            expectCode(PdfException.Code.OPERATION_FAILED) { viewer.saveDocument(document) }
            assertEquals(SaveOutcome.SAVED, viewer.saveDocument(document))
        }
        viewer.destroy()
    }

    /** A save that waits for its turn ends when its caller is cancelled, and the app never sees its file. */
    @Test
    fun aCallerCancelledBeforeTheAppHasTheFileEndsTheSave() = viewerTest {
        val (viewer, document) = opened()
        val has = CompletableDeferred<Unit>()
        val stored = CompletableDeferred<Unit>()
        val saver = Saver {
            has.complete(Unit)
            stored.await()
        }
        viewer.setPlatform(saver)
        val first = async { viewer.saveDocument(document) }
        withTimeout(10_000) { has.await() }
        val waiting = launch(start = CoroutineStart.UNDISPATCHED) { viewer.saveDocument(document) }
        delay(100)
        waiting.cancel()
        withTimeout(10_000) { waiting.join() }
        assertTrue(waiting.isCancelled)
        assertFalse(first.isCompleted)
        stored.complete(Unit)
        assertEquals(SaveOutcome.SAVED, withTimeout(10_000) { first.await() })
        assertEquals(1, saver.calls.size)
        assertEquals(SaveOutcome.SAVED, viewer.saveDocument(document))
        assertEquals(2, saver.calls.size)
        viewer.destroy()
    }

    @Test
    fun aSaverCanCallTheViewer() = viewerTest {
        val (viewer, document) = opened()
        var size = 0
        viewer.setPlatform(Saver { size = viewer.save(document).size })
        assertEquals(SaveOutcome.SAVED, withTimeout(10_000) { viewer.saveDocument(document) })
        assertTrue("$size", size > 0)
        viewer.destroy()
    }

    /** Once the app has the file, only the app ends the save, and the next one waits for it. */
    @Test
    fun aCallerCancelledWhileTheAppSavesLeavesTheSaveToTheApp() = viewerTest {
        val (viewer, document) = opened()
        val has = CompletableDeferred<Unit>()
        val stored = CompletableDeferred<Unit>()
        val saver = Saver {
            has.complete(Unit)
            stored.await()
        }
        viewer.setPlatform(saver)
        val saving = launch { viewer.saveDocument(document) }
        withTimeout(10_000) { has.await() }
        saving.cancel()
        val next = async(start = CoroutineStart.UNDISPATCHED) { viewer.saveDocument(document) }
        delay(100)
        assertFalse("the save ended before the app answered", saving.isCompleted)
        assertEquals(1, saver.calls.size)
        stored.complete(Unit)
        saving.join()
        assertTrue(saving.isCancelled)
        assertEquals(SaveOutcome.SAVED, withTimeout(10_000) { next.await() })
        viewer.destroy()
    }

    @Test
    fun aSaveNobodyDoesIsUnsupported() = viewerTest {
        val (viewer, document) = opened()
        expectCode(PdfException.Code.UNSUPPORTED) { viewer.saveDocument(document) }
        viewer.setPlatform(Opener())
        expectCode(PdfException.Code.UNSUPPORTED) { viewer.saveDocument(document) }
        viewer.setPlatform(Saver())
        assertEquals(SaveOutcome.SAVED, viewer.saveDocument(document))
        viewer.setPlatform(null)
        expectCode(PdfException.Code.UNSUPPORTED) { viewer.saveDocument(document) }
        viewer.destroy()
    }

    @Test
    fun theCommandsPlatformSavesFirstUnlessItSavesNoFiles() = viewerTest {
        val (viewer, document) = opened()
        val saver = Saver()
        val clipboard = Clipboard()
        viewer.setPlatform(saver)
        val commands = viewer.commands()
        viewer.setCommandsPlatform(clipboard)
        assertEquals(CommandExecuteResultExecuted, commands.execute("document:download", document))
        assertEquals(1 to 0, clipboard.saved.size to saver.calls.size)
        viewer.setCommandsPlatform(clipboard, savesFiles = false)
        assertEquals(CommandExecuteResultExecuted, commands.execute("document:download", document))
        assertEquals(1 to 1, clipboard.saved.size to saver.calls.size)
        assertEquals(SaveFileKindDocument, saver.calls.single().second.kind)
        viewer.destroy()
    }

    @Test
    fun aCommandsPlatformThatThrowsFailsItsCommandWithItsText() = viewerTest {
        val (viewer, document) = opened()
        viewer.setCommandsPlatform(Clipboard(throws = true))
        val commands = viewer.commands()
        val error = expectCode(PdfException.Code.OPERATION_FAILED) { commands.execute("document:download", document) }
        assertEquals("disk full", error.detail)
        // The viewer goes on.
        assertTrue(viewer.pages(document).isNotEmpty())
        viewer.destroy()
    }

    // ── picking ──

    private suspend fun stamps(viewer: PdfViewer, document: DocumentInfo): Int =
        viewer.annotations(document).list().count { it.subtype == AnnotationSubtype.STAMP }

    @Test
    fun aPickedFileIsPlacedWhereTheUserTapped() = viewerTest {
        val (viewer, document, page) = opened()
        val asked = CompletableDeferred<PickFileRequest>()
        viewer.setPlatform(
            object : ViewerFilePicker {
                override suspend fun pickFile(request: PickFileRequest): ViewerFile {
                    asked.complete(request)
                    return ViewerFile("tiny.png", "image/png", Fixture.bytes("tiny", "png"))
                }
            },
        )
        viewer.interaction(document).activateTool(ToolId.STAMP)
        assertTrue(viewer.annotations(document).drafts.requestStamp(Point(40.0, 60.0), page))
        val request = withTimeout(5_000) { asked.await() }
        assertEquals(PickFileKindStamp, request.kind)
        assertEquals(document.id, request.documentId)
        assertEquals(PickFileTool("stamp", page, Point(40.0, 60.0)), request.tool)
        withTimeout(5_000) { while (stamps(viewer, document) == 0) delay(20) }
        assertEquals(1, stamps(viewer, document))
        viewer.destroy()
    }

    /** No file, a cancel and an error place nothing, and the next pick still works. */
    @Test
    fun aPickWithoutAFilePlacesNothing() = viewerTest {
        val (viewer, document, page) = opened()
        val answers = ArrayDeque<() -> ViewerFile?>(
            listOf(
                { null },
                { throw CancellationException("closed") },
                { throw IllegalStateException("no picker") },
                { ViewerFile("tiny.png", "image/png", Fixture.bytes("tiny", "png")) },
            ),
        )
        val asked = Channel<Unit>(Channel.UNLIMITED)
        viewer.setPlatform(
            object : ViewerFilePicker {
                override suspend fun pickFile(request: PickFileRequest): ViewerFile? {
                    asked.send(Unit)
                    return answers.removeFirst()()
                }
            },
        )
        viewer.interaction(document).activateTool(ToolId.STAMP)
        repeat(4) {
            assertEquals(0, stamps(viewer, document))
            assertTrue(viewer.annotations(document).drafts.requestStamp(Point(40.0, 60.0), page))
            withTimeout(5_000) { asked.receive() }
        }
        withTimeout(5_000) { while (stamps(viewer, document) == 0) delay(20) }
        assertEquals(1, stamps(viewer, document))
        viewer.destroy()
    }

    /** Neither an error's text nor a file's name can end the app, and the pick after it works. */
    @Test
    fun aPickWithHalfASurrogatePairEndsAndTheNextOneRuns() = viewerTest {
        val (viewer, document, page) = opened()
        val image = Fixture.bytes("tiny", "png")
        val answers = ArrayDeque<() -> ViewerFile?>(
            listOf(
                { throw java.io.IOException(halfAPair) },
                { ViewerFile("tiny\uD83D.png", "\uDC00", image) },
                { ViewerFile("tiny.png", "image/png", image) },
            ),
        )
        val answered = Channel<Unit>(Channel.UNLIMITED)
        viewer.setPlatform(
            object : ViewerFilePicker {
                override suspend fun pickFile(request: PickFileRequest): ViewerFile? {
                    answered.send(Unit)
                    return answers.removeFirst()()
                }
            },
        )
        val drafts = viewer.annotations(document).drafts
        viewer.interaction(document).activateTool(ToolId.STAMP)
        assertTrue(drafts.requestStamp(Point(40.0, 60.0), page))
        withTimeout(5_000) { answered.receive() }
        for (placed in 1..2) {
            assertTrue(drafts.requestStamp(Point(40.0, 60.0 + placed), page))
            withTimeout(5_000) { while (stamps(viewer, document) < placed) delay(20) }
        }
        viewer.destroy()
    }

    /** The annotation tools' own picker crosses the same way. */
    @Test
    fun anAnnotationPickersNameWithHalfASurrogatePairIsPlaced() = viewerTest {
        val (viewer, document, page) = opened()
        val drafts = viewer.annotations(document).drafts
        val failures = ArrayDeque<Exception>(listOf(java.io.IOException(halfAPair), Unreadable()))
        val failed = Channel<Unit>(Channel.UNLIMITED)
        viewer.annotations(document).setFilePicker(
            object : AnnotationFilePicker {
                override suspend fun pick(request: AnnotationFilePromptRequest): AnnotationPickedFile {
                    failures.removeFirstOrNull()?.let {
                        failed.send(Unit)
                        throw it
                    }
                    return AnnotationPickedFile(Fixture.bytes("tiny", "png"), "tiny\uD83D.png", "image/png")
                }
            },
        )
        viewer.interaction(document).activateTool(ToolId.STAMP)
        repeat(2) {
            assertTrue(drafts.requestStamp(Point(40.0, 60.0), page))
            withTimeout(5_000) { failed.receive() }
        }
        assertTrue(drafts.requestStamp(Point(40.0, 60.0), page))
        withTimeout(5_000) { while (stamps(viewer, document) == 0) delay(20) }
        viewer.destroy()
    }

    // ── addresses ──

    /** Without the actions plugin the link plugin follows every link itself. With it, a link's action runs instead. */
    private val withoutActions = CONFIG.copy(actions = null)

    /** A link and a bookmark: the platform gets each once, and neither the answer nor the event asks the app to open it. */
    @Test
    fun eachAddressIsOpenedOnce() = viewerTest {
        val (viewer, document, page) = opened(withoutActions)
        val opener = Opener()
        viewer.setPlatform(opener)
        val link = viewer.link(document)
        val events = subscribed(link.observeEvents())
        assertEquals(LinkActivationOpenedUri(TARGET), link.activate(Point(100.0, 145.0), page))
        assertEquals(LinkActivationOpenedUri(TARGET), events.nextMapped { it as? LinkEventActivated }.event.activation)
        val outline = viewer.outline(document)
        outline.ensureLoaded()
        val entry = outline.create(OutlineItemInput(title = "Site", target = PageLinkTargetUri("www.a.test")))
        assertEquals(LinkActivationOpenedUri("www.a.test"), outline.activate(entry.itemRef))
        val got = withTimeout(5_000) { List(2) { opener.opened.receive() } }
        assertEquals(listOf(TARGET, "https://www.a.test").map { it to document.id }, got)
        delay(100)
        assertTrue("an address came twice", opener.opened.tryReceive().isFailure)
        viewer.destroy()
    }

    /** With the actions plugin, a link's action opens the address, once too. */
    @Test
    fun aLinksActionAndAnAppsActionAreOpenedOnce() = viewerTest {
        val (viewer, document, page) = opened()
        val opener = Opener()
        viewer.setPlatform(opener)
        assertEquals(LinkActivationDispatched, viewer.link(document).activate(Point(100.0, 145.0), page))
        assertEquals(TARGET to document.id, withTimeout(5_000) { opener.opened.receive() })
        val run = viewer.actions(document).execute(ActionsTest.uriTree("https://b.test/"), USER)
        assertEquals(listOf(ActionNodeStatus.EXECUTED), run.nodes.map { it.status })
        assertEquals("https://b.test/" to document.id, withTimeout(5_000) { opener.opened.receive() })
        delay(100)
        assertTrue("an address came twice", opener.opened.tryReceive().isFailure)
        viewer.destroy()
    }

    @Test
    fun anOpenerThatThrowsIsReportedAndTheNextAddressComes() = viewerTest {
        val (viewer, document, page) = opened(withoutActions)
        val opener = Opener(fails = true)
        viewer.setPlatform(opener)
        val errors = subscribed(viewer.observeReportedErrors())
        val link = viewer.link(document)
        repeat(2) {
            assertEquals(LinkActivationOpenedUri(TARGET), link.activate(Point(100.0, 145.0), page))
            withTimeout(5_000) { opener.opened.receive() }
            val reported = withTimeout(5_000) { errors.receive() }
            assertEquals(PdfException.Code.OPERATION_FAILED, reported.code)
            assertEquals("openUri failed", reported.detail)
        }
        viewer.destroy()
    }

    /** An app from before [ViewerPlatform]: its handler gets the addresses of actions, a link's included, and its link events the rest. */
    @Test
    fun anAppWithOnlyAnActionHandlerWorksAsBefore() = viewerTest {
        val (viewer, document, page) = opened()
        val actions = viewer.actions(document)
        val ui = RecordingUi()
        actions.setUiHandler(ui)
        actions.execute(ActionsTest.uriTree("https://a.test/"), USER)
        val link = viewer.link(document)
        assertEquals(LinkActivationDispatched, link.activate(Point(100.0, 145.0), page))
        withTimeout(5_000) { while (ui.opened.size < 2) delay(10) }
        assertEquals(listOf("https://a.test/", TARGET), ui.opened)
        assertEquals(LinkActivationUri(TARGET), link.activate("""{"kind":"uri","uri":"$TARGET"}"""))
        assertEquals(2, ui.opened.size)
        viewer.destroy()
    }

    /** With both, an action's address goes to the handler, or to the platform when the handler opens none. Never to both. */
    @Test
    fun aHandlerThatOpensNoAddressesLeavesThemToThePlatform() = viewerTest {
        val (viewer, document) = opened()
        val opener = Opener()
        viewer.setPlatform(opener)
        val actions = viewer.actions(document)
        val ui = RecordingUi()
        val registration = actions.setUiHandler(ui)
        actions.execute(ActionsTest.uriTree("https://a.test/"), USER)
        registration.unregister()
        actions.setUiHandler(ui, ActionUiSupport(openUri = false))
        actions.execute(ActionsTest.uriTree("https://b.test/"), USER)
        assertEquals("https://b.test/" to document.id, withTimeout(5_000) { opener.opened.receive() })
        assertEquals(listOf("https://a.test/"), ui.opened)
        assertTrue(opener.opened.tryReceive().isFailure)
        viewer.destroy()
    }

    /**
     * The document's own Print action comes without a context, once the policy let it through, so a
     * handler that asks who started it finds nobody. It must print.
     */
    @Test
    fun aPrintActionAsksWithoutAContext() = viewerTest {
        val (viewer, document) = opened()
        val printed = CopyOnWriteArrayList<ActionUiContext?>()
        val actions = viewer.actions(document)
        actions.setUiHandler(
            object : ActionUiHandler {
                override fun openUri(uri: String, options: ActionUriOptions) {}

                override fun print(context: ActionUiContext?) {
                    printed += context
                }

                override fun alert(message: String, options: ActionAlertOptions) {}

                override fun gotoPage(page: Double, context: ActionUiContext) {}
            },
        )
        val tree = PdfActionTree.decode(
            """{"root":{"type":"named","subtype":"Named","name":"Print","next":[]},"incomplete":false,"warningFlags":0,"warnings":[]}""",
        )
        actions.execute(tree, USER)
        assertEquals(1, printed.size)
        assertNull(printed.single())
        viewer.destroy()
    }

    // ── messages ──

    /**
     * An engine whose every script says `app.alert('Hello')`. It stands in for the sandbox, which the
     * JVM doesn't have: what is tested is the way of the message to the app. `DeviceSandboxTest` runs
     * a real script.
     */
    private object Alerts : ScriptEngineFactory, ScriptEngine {
        override fun create(): ScriptEngine = this

        override fun evaluate(program: String, maxExecutionMs: UInt): ScriptEvaluation {
            if ("typeof globalThis.__acrojsRun" in program) return ScriptEvaluationValue("\"function\"")
            val said = if ("say hello" in program) """{"type":"alert","message":"Hello","icon":0,"title":"Form"}""" else ""
            return ScriptEvaluationValue(
                """{"event":{"rc":true,"value":null,"change":"","selStart":0,"selEnd":0},""" +
                    """"formEffects":[],"annotEffects":[],"uiEffects":[$said],"diagnostics":[]}""",
            )
        }

        override fun dispose() {}
    }

    @Test
    fun alertsReachTheAppOneAtATime() = viewerTest {
        val (viewer, document) = opened(
            CONFIG.copy(
                actions = ActionsConfig(
                    openSequence = OpenSequence.OFF,
                    javascript = ActionsJavaScriptConfig(enabled = true, engine = Alerts),
                ),
            ),
        )
        val shown = Channel<Triple<String, String?, String?>>(Channel.UNLIMITED)
        val closed = Channel<Unit>(Channel.UNLIMITED)
        viewer.setPlatform(
            object : ViewerAlertPresenter {
                override suspend fun alert(message: String, title: String?, documentId: String?) {
                    shown.send(Triple(message, title, documentId))
                    closed.receive()
                }
            },
        )
        val hello = PdfActionTree.decode(
            """{"root":{"type":"javascript","subtype":"JavaScript","script":"say hello","next":[]},"incomplete":false,"warningFlags":0,"warnings":[]}""",
        )
        val actions = viewer.actions(document)
        // The document doesn't wait for the message to be closed.
        withTimeout(5_000) { repeat(2) { actions.execute(hello, USER) } }
        assertEquals(Triple("Hello", "Form", document.id), withTimeout(5_000) { shown.receive() })
        delay(100)
        assertTrue("the second message came before the first was closed", shown.tryReceive().isFailure)
        closed.send(Unit)
        assertEquals(Triple("Hello", "Form", document.id), withTimeout(5_000) { shown.receive() })
        closed.send(Unit)
        viewer.destroy()
    }

    // ── the platform itself ──

    /** A file being stored when the viewer goes away is stored to its end. */
    @Test
    fun aSaveTheAppHasGoesOnWhenTheViewerIsDestroyed() = viewerTest {
        val (viewer, document) = opened()
        val has = CompletableDeferred<Unit>()
        val go = CompletableDeferred<Unit>()
        val stored = CompletableDeferred<Unit>()
        viewer.setPlatform(
            Saver {
                has.complete(Unit)
                go.await()
                stored.complete(Unit)
            },
        )
        val saving = async { runCatching { viewer.saveDocument(document) } }
        withTimeout(10_000) { has.await() }
        viewer.destroy()
        assertEquals(PdfException.Code.INSTANCE_CLOSED, (withTimeout(10_000) { saving.await() }.exceptionOrNull() as? PdfException)?.code)
        go.complete(Unit)
        withTimeout(5_000) { stored.await() }
    }

    @Test
    fun aPlatformIsIgnoredAfterClose() = viewerTest {
        val viewer = started()
        viewer.setPlatform(Saver())
        viewer.close()
        viewer.setPlatform(Saver())
        viewer.setPlatform(null)
    }

    // ── ids ──

    /** Opening bytes names the document's own id before it says the document opened. */
    @Test
    fun aDocumentThatGetsItsOwnIdSaysSoBeforeItOpens() = viewerTest {
        val viewer = started()
        val events = subscribed(viewer.observeDocumentEvents())
        val document = viewer.open(Fixture.bytes("report"))
        val seen = mutableListOf<DocumentEvent>()
        withTimeout(5_000) { while (seen.lastOrNull() !is DocumentEventOpened) seen += events.receive() }
        val changed = seen.filterIsInstance<DocumentEventIdChanged>().single()
        assertEquals(document.id, changed.documentId)
        assertTrue(changed.previousDocumentId != document.id)
        viewer.destroy()
    }

    /** A scope that names `self` needs somebody to be it. */
    @Test
    fun aSelfScopeWithoutAnIdentityRefusesTheOpen() = viewerTest {
        val viewer = started(ViewerConfig(annotation = "", interaction = true, scope = listOf("doc.open", "annotations:*:self")))
        expectCode(PdfException.Code.INVALID_INPUT) { viewer.open(Fixture.bytes("report")) }
        viewer.destroy()
    }
}
