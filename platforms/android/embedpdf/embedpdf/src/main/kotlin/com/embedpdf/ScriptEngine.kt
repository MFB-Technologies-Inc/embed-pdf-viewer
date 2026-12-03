package com.embedpdf

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.epdf_plugin_actions.checkScriptEngine

/** One JavaScript realm. Called on the viewer's kernel thread, which waits for each answer. */
public typealias ScriptEngine = uniffi.epdf_plugin_actions.ScriptEngine

/**
 * Makes one realm per document (and per detached realm). The
 * `embedpdf-javascript` artifact's `JavaScriptSandboxEngineFactory` is one.
 */
public typealias ScriptEngineFactory = uniffi.epdf_plugin_actions.ScriptEngineFactory
/**
 * What one [ScriptEngine] evaluation came to.
 *
 * [ScriptEvaluationValue] carries the program's completion value, which was a string.
 * [ScriptEvaluationThrew] means the program threw, or completed with something that isn't a string.
 * [ScriptEvaluationTimedOut] means it ran past its time limit, and the engine is unusable
 * afterwards. The plugin disposes a realm whose run threw at the engine level or timed out, and
 * reports the script as failed.
 */
public typealias ScriptEvaluation = uniffi.epdf_plugin_actions.ScriptEvaluation
/**
 * A [ScriptEvaluation]: the program's completion value, a string, in `json`.
 */
public typealias ScriptEvaluationValue = uniffi.epdf_plugin_actions.ScriptEvaluation.Value
/**
 * A [ScriptEvaluation]: the program threw, or completed with something that isn't a string, with
 * the engine's words in `detail`.
 */
public typealias ScriptEvaluationThrew = uniffi.epdf_plugin_actions.ScriptEvaluation.Threw
/**
 * A [ScriptEvaluation]: the program ran past its time limit. The engine is unusable afterwards.
 */
public typealias ScriptEvaluationTimedOut = uniffi.epdf_plugin_actions.ScriptEvaluation.TimedOut
/**
 * What [ScriptEngineCheck.run] saw: the `app.alert` messages the script raised, in order, the error
 * it ended with (`null` when it ran clean), and `disposed`, whether the run poisoned the realm.
 */
public typealias ScriptCheck = uniffi.epdf_plugin_actions.ScriptCheck

/** A host's check that its script engine works. */
public object ScriptEngineCheck {
    /**
     * Runs [source] once in a fresh realm from [factory], outside any
     * document, with the default budget, on [Dispatchers.IO].
     */
    public suspend fun run(factory: ScriptEngineFactory, source: String): ScriptCheck = withContext(Dispatchers.IO) {
        try {
            checkScriptEngine(factory, source)
        } catch (e: Exception) {
            throw PdfException.from(e)
        }
    }
}

/**
 * Marks the hooks a script engine module uses to talk to [PdfViewer]. An app
 * never needs them; an engine module opts in with
 * `@OptIn(EmbedPdfEngineIntegration::class)`, and marks its own overrides of
 * them with this annotation, so they stay out of an app's reach too.
 */
@RequiresOptIn(
    message = "This hook is for script engine modules, not apps.",
    level = RequiresOptIn.Level.ERROR,
)
@Retention(AnnotationRetention.BINARY)
@Target(AnnotationTarget.CLASS, AnnotationTarget.FUNCTION, AnnotationTarget.PROPERTY)
public annotation class EmbedPdfEngineIntegration

/**
 * A [ScriptEngineFactory] that can say it doesn't work on this device, and
 * can report trouble found later.
 *
 * A viewer whose config enables JavaScript with a factory whose
 * [unavailableReason] isn't `null` runs with JavaScript disabled, and reports
 * the reason once through [PdfViewer.observeReportedErrors] (`unsupported`).
 */
@JvmDefaultWithoutCompatibility
public interface ScriptEngineAvailability {
    /** Why scripts can't run on this device, or `null` when they can. Read once, when a viewer is built. */
    public val unavailableReason: String?

    /**
     * Called when a viewer is built with this factory. [reporter] sends to that
     * viewer's [PdfViewer.observeReportedErrors]. The viewer holds [reporter]
     * strongly, so a factory that keeps it weakly lets the viewer go.
     */
    @EmbedPdfEngineIntegration
    public fun attach(reporter: ScriptEngineReporter) {}
}

/**
 * Reports to one viewer's [PdfViewer.observeReportedErrors]. A report sent
 * before the viewer's first document opens (or [PdfViewer.actions] is first
 * called) is held until then, so a collector subscribed before that receives
 * it. Callable from any thread.
 */
@EmbedPdfEngineIntegration
public fun interface ScriptEngineReporter {
    /**
     * Sends [error] to the viewer's [PdfViewer.observeReportedErrors], or holds it until the
     * viewer's first document opens or [PdfViewer.actions] is first called. Callable from any
     * thread.
     *
     * @param error what went wrong, with the code collectors match on, such as
     *   [PdfException.Code.UNSUPPORTED] for a sandbox that can't stop a runaway script.
     */
    public fun report(error: PdfException)
}

/** Holds reports until [release], then sends them and every later one to [hub]. */
@OptIn(EmbedPdfEngineIntegration::class)
internal class HeldReports(private val hub: BroadcastHub<PdfException>) : ScriptEngineReporter {
    private val lock = Any()
    private val held = mutableListOf<PdfException>()
    private var released = false

    override fun report(error: PdfException) {
        synchronized(lock) {
            if (!released) {
                held.add(error)
                return
            }
        }
        hub.send(error)
    }

    fun release() {
        val pending = synchronized(lock) {
            if (released) return
            released = true
            held.toList().also { held.clear() }
        }
        for (error in pending) hub.send(error)
    }
}
