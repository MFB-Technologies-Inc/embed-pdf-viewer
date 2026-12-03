package com.embedpdf

import kotlinx.coroutines.flow.Flow
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.SerializationException
import kotlinx.serialization.SerializationStrategy
import kotlinx.serialization.json.Json
import kotlinx.serialization.serializer
import uniffi.epdf_plugin_shell.ShellEventListener
import uniffi.epdf_plugin_shell.ShellHandle

/**
 * A surface's state: its `id`, whether it's `open`, its `exclusive` tag, its
 * props as a JSON object (`propsJson`, `null` when it has none), and
 * `focusRequest`.
 *
 * `focusRequest` counts the opens that asked for focus since the surface
 * opened, and is 0 once it closes. When it rises, move focus into the
 * surface. Decode the props with [props].
 */
public typealias ShellSurface = uniffi.epdf_plugin_shell.ShellSurface
/**
 * How a surface opens: an `exclusive` tag, props as a JSON object
 * (`propsJson`), and whether to raise its `focusRequest` (`focus`).
 */
public typealias ShellOpenOptions = uniffi.epdf_plugin_shell.ShellOpenOptions
/**
 * Everything a document's shell holds, for persist and restore: every
 * surface it has seen (`surfaces`), closed ones included, and the open menus
 * in opening order (`openMenus`). It leaves out `focusRequest`.
 */
public typealias ShellSnapshot = uniffi.epdf_plugin_shell.ShellSnapshot
/**
 * One surface in a [ShellSnapshot]: its `id`, whether it's `open`, its
 * `exclusive` tag and its `propsJson`, without the `focusRequest` a
 * [ShellSurface] has.
 */
public typealias ShellSnapshotSurface = uniffi.epdf_plugin_shell.ShellSnapshotSurface
/** A surface opened: its `id` and the props it opened with (`propsJson`). Decode them with [props]. */
public typealias ShellSurfaceOpenedEvent = uniffi.epdf_plugin_shell.ShellSurfaceOpenedEvent
/**
 * A surface, `id`, closed: by [ShellCapability.close],
 * [ShellCapability.toggle], [ShellCapability.closeAll], an exclusive open of
 * another surface, or a snapshot.
 */
public typealias ShellSurfaceClosedEvent = uniffi.epdf_plugin_shell.ShellSurfaceClosedEvent
/** The menu, by `id`, that opened or closed. */
public typealias ShellMenuEvent = uniffi.epdf_plugin_shell.ShellMenuEvent
/**
 * What [ShellCapability.observeEvents] delivers: one of the `ShellEvent*`
 * variants below, each carrying its event record as `event`.
 */
public typealias ShellEvent = uniffi.epdf_plugin_shell.ShellEvent
/** A surface opened. Its `event` is a [ShellSurfaceOpenedEvent]. */
public typealias ShellEventSurfaceOpened = uniffi.epdf_plugin_shell.ShellEvent.SurfaceOpened
/** A surface closed. Its `event` is a [ShellSurfaceClosedEvent]. */
public typealias ShellEventSurfaceClosed = uniffi.epdf_plugin_shell.ShellEvent.SurfaceClosed
/** A menu opened. Its `event` is a [ShellMenuEvent]. */
public typealias ShellEventMenuOpened = uniffi.epdf_plugin_shell.ShellEvent.MenuOpened
/** A menu closed. Its `event` is a [ShellMenuEvent]. */
public typealias ShellEventMenuClosed = uniffi.epdf_plugin_shell.ShellEvent.MenuClosed

/**
 * Which named surfaces (panels, sheets, inspectors) and menus are open in one
 * document. Pure state: your views decide what a surface looks like and bind
 * to this. Get one with [PdfViewer.shell]; the viewer needs
 * `ViewerConfig(shell = true)`. A surface's props are a JSON object, given as
 * text or as any value whose serializer encodes it to an object. Operations that
 * need the document fail with `instance-closed` after it closes. [observeEvents] completes.
 */
public class ShellCapability internal constructor(
    private val handle: ShellHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Whether the surface is open. `false` for one never opened.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun isOpen(id: String): Boolean = viewer.call { handle.isOpen(id) }

    /**
     * `null` for a surface never opened. The TypeScript plugin keeps surfaces
     * in a plain object and reads `surfaces[id]`, so an id naming an
     * `Object.prototype` member (`"constructor"`, `"toString"`) is found
     * there; it is found here too, closed, with no tag or props.
     */
    public suspend fun surface(id: String): ShellSurface? = viewer.call { handle.surface(id) }

    /**
     * The open surfaces. Integer-like ids come first, then the rest in the
     * order they were first opened.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun openSurfaces(): List<ShellSurface> = viewer.call { handle.openSurfaces() }

    /** A tagged open closes every other open surface with the same tag. */
    public suspend fun open(id: String, exclusive: String? = null, propsJson: String? = null) {
        viewer.call { handle.openSurface(id, ShellOpenOptions(exclusive = exclusive, propsJson = propsJson)) }
    }

    /** [open] with props encoded by [serializer]. Props that don't encode to a JSON object throw `invalid-input`. */
    public suspend fun <P> open(id: String, exclusive: String? = null, props: P, serializer: SerializationStrategy<P>) {
        open(id, exclusive, encodeProps(serializer, props))
    }

    /**
     * Closes a surface. A surface that isn't open is ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun close(id: String) {
        viewer.call { handle.closeSurface(id) }
    }

    /**
     * Opens a closed surface, as [open] does, or closes an open one.
     *
     * @param exclusive A tag: opening closes every other open surface with
     *   the same tag.
     * @param propsJson The props as a JSON object, or `null` for none.
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when
     *   [propsJson] isn't a JSON object, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun toggle(id: String, exclusive: String? = null, propsJson: String? = null) {
        viewer.call { handle.toggleSurface(id, ShellOpenOptions(exclusive = exclusive, propsJson = propsJson)) }
    }

    /** [toggle] with props encoded by [serializer]. */
    public suspend fun <P> toggle(id: String, exclusive: String? = null, props: P, serializer: SerializationStrategy<P>) {
        toggle(id, exclusive, encodeProps(serializer, props))
    }

    /** Changes a surface's props without reopening it. */
    public suspend fun updateProps(surfaceId: String, propsJson: String) {
        viewer.call { handle.updateSurfaceProps(surfaceId, propsJson) }
    }

    /** [updateProps] with props encoded by [serializer]. */
    public suspend fun <P> updateProps(surfaceId: String, props: P, serializer: SerializationStrategy<P>) {
        updateProps(surfaceId, encodeProps(serializer, props))
    }

    /**
     * Closes every open surface. Menus stay open.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun closeAll() {
        viewer.call { handle.closeAllSurfaces() }
    }

    /**
     * Whether the menu is open.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun isMenuOpen(id: String): Boolean = viewer.call { handle.isMenuOpen(id) }

    /** In opening order; the last is topmost. */
    public suspend fun openMenus(): List<String> = viewer.call { handle.openMenus() }

    /**
     * Opens a menu on top of any that are open, which stay open. A menu
     * that's already open stays where it is.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun openMenu(id: String) {
        viewer.call { handle.openMenu(id) }
    }

    /**
     * Closes one menu, leaving the others open. A menu that isn't open is
     * ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun closeMenu(id: String) {
        viewer.call { handle.closeMenu(id) }
    }

    /**
     * Opens a closed menu, or closes an open one.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun toggleMenu(id: String) {
        viewer.call { handle.toggleMenu(id) }
    }

    /**
     * Closes every menu, as a click outside or Escape does.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun closeAllMenus() {
        viewer.call { handle.closeAllMenus() }
    }

    /** Everything this document's shell holds, for persist and restore. */
    public suspend fun snapshot(): ShellSnapshot = viewer.call { handle.snapshot() }

    /**
     * Puts back what [snapshot] returned, with every `focusRequest` at 0.
     *
     * [observeEvents] gets an event for each surface and menu that opens or
     * closes.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when a
     *   surface's props aren't a JSON object, which refuses the whole
     *   snapshot, or [PdfException.Code.INSTANCE_CLOSED] after the document
     *   closes or the viewer is destroyed.
     */
    public suspend fun applySnapshot(snapshot: ShellSnapshot) {
        viewer.call { handle.applySnapshot(snapshot) }
    }

    /**
     * Surface and menu events. Completes when the document closes (at once if
     * it already has) or the viewer is destroyed. Each collection is a new
     * subscription.
     */
    public fun observeEvents(): Flow<ShellEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : ShellEventListener {
                override fun onEvent(event: ShellEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/** [ShellCapability.open] with props encoded by their `@Serializable` serializer. */
public suspend inline fun <reified P> ShellCapability.open(id: String, exclusive: String? = null, props: P) {
    open(id, exclusive, props, serializer<P>())
}

/** [ShellCapability.toggle] with props encoded by their `@Serializable` serializer. */
public suspend inline fun <reified P> ShellCapability.toggle(id: String, exclusive: String? = null, props: P) {
    toggle(id, exclusive, props, serializer<P>())
}

/** [ShellCapability.updateProps] with props encoded by their `@Serializable` serializer. */
public suspend inline fun <reified P> ShellCapability.updateProps(surfaceId: String, props: P) {
    updateProps(surfaceId, props, serializer<P>())
}

/** The props decoded by [deserializer], or `null` when the surface has none. */
public fun <P> ShellSurface.props(deserializer: DeserializationStrategy<P>): P? = propsJson?.let { decodeProps(deserializer, it) }

/** The props decoded by their `@Serializable` serializer, or `null` when the surface has none. */
public inline fun <reified P> ShellSurface.props(): P? = props(serializer<P>())

/** The props decoded by [deserializer], or `null` when the surface opened without any. */
public fun <P> ShellSurfaceOpenedEvent.props(deserializer: DeserializationStrategy<P>): P? =
    propsJson?.let { decodeProps(deserializer, it) }

/** The props decoded by their `@Serializable` serializer, or `null` when the surface opened without any. */
public inline fun <reified P> ShellSurfaceOpenedEvent.props(): P? = props(serializer<P>())

/** Props that don't decode with [deserializer] throw `invalid-input`. */
private fun <P> decodeProps(deserializer: DeserializationStrategy<P>, json: String): P =
    try {
        Json.decodeFromString(deserializer, json)
    } catch (e: SerializationException) {
        throw PdfException(PdfException.Code.INVALID_INPUT, readable(e), name = "DecodingError", cause = e)
    }

private fun <P> encodeProps(serializer: SerializationStrategy<P>, props: P): String =
    try {
        Json.encodeToString(serializer, props)
    } catch (e: SerializationException) {
        throw PdfException(PdfException.Code.INVALID_INPUT, readable(e), name = "EncodingError", cause = e)
    }

/**
 * The shell capability for [document]. Throws `unsupported` when the viewer
 * was built without the shell plugin, whatever the document's state.
 */
public suspend fun PdfViewer.shell(document: DocumentInfo): ShellCapability =
    ShellCapability(call { host.shell(document.id) }, this)
