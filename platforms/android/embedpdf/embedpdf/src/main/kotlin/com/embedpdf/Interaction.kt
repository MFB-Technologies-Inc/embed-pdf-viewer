package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_interaction.InteractionEventListener
import uniffi.epdf_plugin_interaction.InteractionHandle

/**
 * The interaction plugin's live settings: `defaultTool`, the id of the tool
 * the hub falls back to and a newly opened document starts with.
 */
public typealias InteractionSettings = uniffi.epdf_plugin_interaction.InteractionSettings
/**
 * A partial [InteractionSettings] for [InteractionCapability.updateSettings].
 * A `null` field leaves that setting as it is.
 */
public typealias InteractionSettingsPatch = uniffi.epdf_plugin_interaction.InteractionSettingsPatch

/**
 * A tool in the hub: its `id`, its `cursor` over pages, its `gapCursor` over
 * the gaps between pages (`null` is the arrow), the behavior tags it
 * `enables` (such as `text-select`, `scroll`, `annotation-edit`,
 * `form-fill`, `link-nav`), and what one finger does on a touch screen
 * (`touch`, `null` reads as `TAP`).
 *
 * A tool is data: the handlers registered for its tags do the work.
 */
public typealias InteractionTool = uniffi.epdf_plugin_interaction.InteractionTool
/**
 * What one finger should do on a touch screen while a tool is active: `DRAW`
 * drives the tool, leaving two fingers to scroll and zoom, and `TAP` makes a
 * tap a click and a drag a scroll. The Android readers don't read it: they
 * send one finger to any active tool but the default one.
 */
public typealias InteractionToolTouch = uniffi.epdf_plugin_interaction.InteractionToolTouch
/**
 * What [InteractionCapability.observeEvents] delivers: one of the
 * `InteractionEvent*` variants below, each carrying its event record as
 * `event`.
 */
public typealias InteractionEvent = uniffi.epdf_plugin_interaction.InteractionEvent
/** A tool became active. Its `event` is an [InteractionToolChangedEvent]. */
public typealias InteractionEventToolChanged = uniffi.epdf_plugin_interaction.InteractionEvent.ToolChanged
/** A handler took a press. Its `event` is an [InteractionGestureEvent]. */
public typealias InteractionEventGestureStarted = uniffi.epdf_plugin_interaction.InteractionEvent.GestureStarted
/** A gesture a handler took ended with an up. Its `event` is an [InteractionGestureEvent]. */
public typealias InteractionEventGestureEnded = uniffi.epdf_plugin_interaction.InteractionEvent.GestureEnded
/** A gesture a handler took was cancelled. Its `event` is an [InteractionGestureEvent]. */
public typealias InteractionEventGestureCancelled = uniffi.epdf_plugin_interaction.InteractionEvent.GestureCancelled
/** The resolved cursor changed. Its `event` is an [InteractionCursorChangedEvent]. */
public typealias InteractionEventCursorChanged = uniffi.epdf_plugin_interaction.InteractionEvent.CursorChanged
/**
 * A tool became active, `toolId`, after `previousToolId`. It fires for
 * activating the active tool again too.
 */
public typealias InteractionToolChangedEvent = uniffi.epdf_plugin_interaction.InteractionToolChangedEvent
/**
 * A gesture a handler took started, ended or was cancelled: the tool active
 * when it began (`toolId`), the page it began on (`page`, `null` over a gap),
 * and the pointer kind (`pointerType`).
 */
public typealias InteractionGestureEvent = uniffi.epdf_plugin_interaction.InteractionGestureEvent
/** The resolved cursor changed, to `cursor`. */
public typealias InteractionCursorChangedEvent = uniffi.epdf_plugin_interaction.InteractionCursorChangedEvent

/**
 * A registered tool's `canUse`: whether the user may use it now. Asked on the
 * viewer's kernel thread whenever `canUseTool` is read, so answer from state
 * you already hold; waiting on a viewer call inside it deadlocks.
 */
public typealias ToolPermission = uniffi.epdf_plugin_interaction.ToolPermission
/**
 * One pointer event as a native source reports it to the hub.
 *
 * `viewport` is in viewport points (dp), measured from the source view's
 * top-left corner: the space [StageCapability.pageAt] takes.
 * `page` is the page under the pointer with its page-space point, `null`
 * over a gap. `clickCount` is 1, 2 or 3 for a down, `null` reads as 1.
 * `pointerType` `null` reads as `MOUSE`. `gesture` marks a
 * sample synthesized from a recognized gesture, such as a long press.
 * `source` names the lens (a stage id) the sample came from, and `null`
 * routes it to every handler.
 */
public typealias PointerSample = uniffi.epdf_ffi.PointerSample
/**
 * Where a sample is in its gesture: `DOWN`, `MOVE`, `UP`, or `CANCEL` for a
 * gesture that was aborted rather than completed.
 */
public typealias PointerPhase = uniffi.epdf_ffi.PointerPhase
/** What made a sample: `MOUSE`, `PEN` or `TOUCH`. */
public typealias PointerKind = uniffi.epdf_ffi.PointerKind
/** A gesture a sample was synthesized from rather than a raw press: `LONG_PRESS`. */
public typealias PointerGesture = uniffi.epdf_ffi.PointerGesture
/**
 * The page under the pointer.
 *
 * `point` is in page space: PDF points from the page's top-left, y down.
 * `scale` is view units per page point, `rotation` the page's total display
 * rotation in degrees, and `zoom` the page's zoom relative to 100%.
 */
public typealias PointerPageHit = uniffi.epdf_ffi.PointerPageHit
/**
 * The modifier keys held during a sample: `shift`, `alt` (Option), `ctrl`
 * and `meta` (Command). `Modifiers()` has none.
 */
public typealias Modifiers = uniffi.epdf_ffi.Modifiers

/**
 * A pointer handler. The hub routes each gesture to the first eligible
 * handler, by priority, whose [onDown] returns `true`; move and up then go to
 * it until the up.
 *
 * Every member runs on the viewer's kernel thread, synchronously, inside
 * [InteractionCapability.dispatchPointer]. Return quickly and never block
 * waiting for the viewer: a call into the viewer from here queues behind this
 * dispatch. A handler that touches a `View` posts to the main thread itself.
 *
 * [enabledFor] and [onDown] are required; the rest do what the hub does when a
 * handler leaves them out.
 */
public interface InteractionHandler : uniffi.epdf_plugin_interaction.InteractionHandler {
    /** The pointer moved during the gesture this handler took. Does nothing unless overridden. */
    override fun onMove(sample: PointerSample) {}

    /** The pointer was released, ending the gesture this handler took. Does nothing unless overridden. */
    override fun onUp(sample: PointerSample) {}

    /** The gesture was aborted, not completed. Calls [onUp] unless overridden. */
    override fun onCancel(sample: PointerSample) {
        onUp(sample)
    }

    /** The pointer moved with no gesture active: cursor feedback only. */
    override fun onHover(sample: PointerSample) {}

    /** Touch consent: claim this contact as a tool gesture. A pure read. */
    override fun claimsTouch(sample: PointerSample): Boolean = false
}

/**
 * A document's pointer hub: the active tool, the cursor, and the handlers
 * gestures route to. Get one with [PdfViewer.interaction]; the viewer needs
 * `ViewerConfig(interaction = true)`. It keeps the viewer alive. Operations
 * that need the document fail with `instance-closed` after it closes. [observeEvents] completes.
 */
public class InteractionCapability internal constructor(
    private val handle: InteractionHandle,
    /**
     * The viewer this capability belongs to. A model that follows the
     * capability reads the viewer's state revisions through it.
     */
    public val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): InteractionSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: InteractionSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Whether a cursor claim holds the cursor: the pointer is over something
     * a click acts on instead of the tool.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun hasCursorClaim(): Boolean = viewer.call { handle.hasCursorClaim() }

    /**
     * The active tool. An active id that no tool has reads as a neutral tool
     * with no tags.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun activeTool(): InteractionTool = viewer.call { handle.activeTool() }

    /** The active tool's id. [activeTool] gives the whole tool. */
    public suspend fun activeToolId(): ToolId = ToolId(viewer.call { handle.activeToolId() })

    /** The tool the hub falls back to, `pointer` unless the settings name another. */
    public suspend fun defaultToolId(): ToolId = ToolId(viewer.call { handle.defaultToolId() })

    /**
     * Every registered tool.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun tools(): List<InteractionTool> = viewer.call { handle.tools() }

    /**
     * The registered tool with this id, or `null` when there's none.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun tool(id: ToolId): InteractionTool? = viewer.call { handle.tool(id.value) }

    /**
     * Whether a tool with this id is registered.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun hasTool(id: ToolId): Boolean = viewer.call { handle.hasTool(id.value) }

    /**
     * Whether the active tool enables a behavior tag.
     *
     * @param behavior A tag such as `"text-select"` or `"link-nav"`.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun activeToolEnables(behavior: String): Boolean = viewer.call { handle.activeToolEnables(behavior) }

    /** Throws `not-found` for an id nobody registered. */
    public suspend fun activateTool(id: ToolId) {
        viewer.call { handle.activateTool(id.value) }
    }

    /**
     * Makes the default tool active, and fires [InteractionEventToolChanged]
     * on [observeEvents].
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when no tool has
     *   the default id, or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun activateDefaultTool() {
        viewer.call { handle.activateDefaultTool() }
    }

    /** Arms a tool for now (hold to pan); [popTool] restores the last one. */
    public suspend fun pushTool(id: ToolId) {
        viewer.call { handle.pushTool(id.value) }
    }

    /**
     * Goes back to the tool that was active before the last [pushTool]. With
     * nothing pushed, it does nothing.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when that tool
     *   was removed since, or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun popTool() {
        viewer.call { handle.popTool() }
    }

    /** Replaces a tool's cursors by name; `null` brings the tool's own back. */
    public suspend fun setToolCursor(id: ToolId, cursors: Map<String, String>?) {
        viewer.call { handle.setToolCursor(id.value, cursors) }
    }

    /**
     * Throws `conflict` for an id already registered unless [replace].
     * [permission] is the tool's `canUse`; without one the tool may always be
     * used.
     */
    public suspend fun registerTool(
        tool: InteractionTool,
        replace: Boolean = false,
        permission: ToolPermission? = null,
    ): Registration = Registration(viewer.call { handle.registerTool(tool, replace, permission) })

    /**
     * Whether the user may use a tool: what its permission says, `true` for a
     * tool registered without one, `false` for an id nobody registered.
     */
    public suspend fun canUseTool(id: ToolId): Boolean = viewer.call { handle.canUseTool(id.value) }

    /**
     * Adds a pointer handler. [priority] is fixed here; higher wins a gesture.
     * [source] scopes it to one lens (a stage id). [handler] is called on the
     * viewer's kernel thread, synchronously, for every sample: return quickly,
     * and don't block waiting on the viewer from inside it.
     *
     * The viewer keeps [handler] until [Registration.unregister] runs or the
     * document closes. A handler that holds this capability or the
     * [PdfViewer] keeps the viewer alive until then.
     */
    public suspend fun registerHandler(
        handler: InteractionHandler,
        id: String,
        priority: Double,
        source: String? = null,
    ): Registration = Registration(viewer.call { handle.registerHandler(id, priority, source, handler) })

    /** `null` clears the claim. */
    public suspend fun claimCursor(token: String, cursor: String?, priority: Double = 0.0) {
        viewer.call { handle.claimCursor(token, cursor, priority) }
    }

    /**
     * The resolved cursor: the highest-priority cursor claim, else the active
     * tool's cursor over a page or its gap cursor over a gap. The
     * replacements from [setToolCursor] apply to a claim and to the cursor
     * over a page, not to the gap cursor.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun cursor(): String = viewer.call { handle.cursor() }

    /** Touch pre-flight: would any eligible handler claim this contact. */
    public suspend fun wouldClaimTouch(sample: PointerSample): Boolean = viewer.call { handle.wouldClaimTouch(sample) }

    /**
     * Returns at once, from any thread. Samples run in the order they were
     * sent. A sample sent after the viewer shut down is dropped.
     */
    public fun dispatchPointer(sample: PointerSample) {
        if (viewer.isReleased) return
        handle.dispatchPointer(sample)
    }

    /**
     * Tool, gesture and cursor events. Completes when the document closes (at
     * once if it already has) or the viewer is destroyed. Each collection is a
     * new subscription.
     */
    public fun observeEvents(): Flow<InteractionEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : InteractionEventListener {
                override fun onEvent(event: InteractionEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The interaction capability for [document]. Throws `unsupported` when the
 * viewer was built without the interaction plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.interaction(document: DocumentInfo): InteractionCapability =
    InteractionCapability(call { host.interaction(document.id) }, this)
