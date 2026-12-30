package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_link.LinkEventListener
import uniffi.epdf_plugin_link.LinkHandle

/**
 * Where a link points, in the file's own coordinates: one of the
 * `PdfLinkTarget*` variants below.
 *
 * It's the form the engine's file readers write. The link plugin carries
 * targets in page space instead, as [PageLinkTarget].
 */
public typealias PdfLinkTarget = uniffi.epdf_ffi.PdfLinkTarget
/** A place in this document: `destination`, a [PdfDestination]. */
public typealias PdfLinkTargetGoto = uniffi.epdf_ffi.PdfLinkTarget.Goto
/**
 * A web address or other URI, `uri`, as the file writes it. The viewer asks your [ViewerUriOpener] to
 * open it when the user follows it, and opens nothing itself.
 */
public typealias PdfLinkTargetUri = uniffi.epdf_ffi.PdfLinkTarget.Uri
/** A destination in another PDF file, named by its path, `file`, as the file writes it. */
public typealias PdfLinkTargetGotoRemote = uniffi.epdf_ffi.PdfLinkTarget.GotoRemote
/** A file or application to launch, by the `path` the file writes. The viewer never launches it. */
public typealias PdfLinkTargetLaunch = uniffi.epdf_ffi.PdfLinkTarget.Launch
/**
 * A JavaScript action, without its script. Following this target never runs it. A link that carries
 * the action (`hasAction` on its [LinkItem]) runs it through the actions plugin, when that's installed with
 * JavaScript on.
 */
public typealias PdfLinkTargetJavascript = uniffi.epdf_ffi.PdfLinkTarget.Javascript
/** A named action such as `NextPage` or `Print`, by the `name` the file writes. */
public typealias PdfLinkTargetNamed = uniffi.epdf_ffi.PdfLinkTarget.Named
/** An action kind the engine doesn't read. */
public typealias PdfLinkTargetUnsupported = uniffi.epdf_ffi.PdfLinkTarget.Unsupported
/**
 * An explicit destination in the file's own coordinates: a `page`, a
 * location with y going up from the bottom, and a fit mode, one of the
 * `PdfDestination*` variants below.
 *
 * [PageDestination] is the same destination in page space.
 */
public typealias PdfDestination = uniffi.epdf_ffi.PdfDestination
/**
 * Shows `page` with the point `left`, `top` (file coordinates, y up) at the
 * window's top-left corner, at magnification `zoom`. A `null` value, or a
 * `zoom` of 0, keeps the viewer's current one.
 */
public typealias PdfDestinationXyz = uniffi.epdf_ffi.PdfDestination.Xyz
/** Fits the whole `page` in the window. */
public typealias PdfDestinationFit = uniffi.epdf_ffi.PdfDestination.Fit
/**
 * Fits the page's width in the window, with `top` (file coordinates, y up) at
 * the window's top edge. `null` keeps the current position.
 */
public typealias PdfDestinationFitH = uniffi.epdf_ffi.PdfDestination.FitH
/**
 * Fits the page's height in the window, with `left` (file coordinates) at
 * the window's left edge. `null` keeps the current position.
 */
public typealias PdfDestinationFitV = uniffi.epdf_ffi.PdfDestination.FitV
/** Fits the box `left`, `bottom`, `right`, `top` (file coordinates, y up) in the window. */
public typealias PdfDestinationFitR = uniffi.epdf_ffi.PdfDestination.FitR
/** Fits the bounding box of the page's content in the window. */
public typealias PdfDestinationFitB = uniffi.epdf_ffi.PdfDestination.FitB
/**
 * Fits the width of the page's content bounding box, with `top` (file
 * coordinates) at the window's top edge. `null` keeps the current position.
 */
public typealias PdfDestinationFitBh = uniffi.epdf_ffi.PdfDestination.FitBh
/**
 * Fits the height of the page's content bounding box, with `left` (file
 * coordinates) at the window's left edge. `null` keeps the current position.
 */
public typealias PdfDestinationFitBv = uniffi.epdf_ffi.PdfDestination.FitBv
/**
 * Where a link or an outline item points, in page space: one of the
 * `PageLinkTarget*` variants below.
 *
 * A [LinkItem]'s `targetJson` is this record as JSON.
 */
public typealias PageLinkTarget = uniffi.epdf_ffi.PageLinkTarget
/** A place in this document: `destination`, a [PageDestination]. */
public typealias PageLinkTargetGoto = uniffi.epdf_ffi.PageLinkTarget.Goto
/**
 * A web address or other URI, `uri`, as the file writes it. The viewer asks your [ViewerUriOpener] to
 * open it when the user follows it, and opens nothing itself.
 */
public typealias PageLinkTargetUri = uniffi.epdf_ffi.PageLinkTarget.Uri
/** A destination in another PDF file, named by its path, `file`, as the file writes it. */
public typealias PageLinkTargetGotoRemote = uniffi.epdf_ffi.PageLinkTarget.GotoRemote
/** A file or application to launch, by the `path` the file writes. The viewer never launches it. */
public typealias PageLinkTargetLaunch = uniffi.epdf_ffi.PageLinkTarget.Launch
/**
 * A JavaScript action, without its script. Following this target never runs it. A link that carries
 * the action (`hasAction` on its [LinkItem]) runs it through the actions plugin, when that's installed with
 * JavaScript on.
 */
public typealias PageLinkTargetJavascript = uniffi.epdf_ffi.PageLinkTarget.Javascript
/** A named action such as `NextPage` or `Print`, by the `name` the file writes. */
public typealias PageLinkTargetNamed = uniffi.epdf_ffi.PageLinkTarget.Named
/** An action kind the engine doesn't read. */
public typealias PageLinkTargetUnsupported = uniffi.epdf_ffi.PageLinkTarget.Unsupported
/**
 * A place in a document, in page space: the `page` it goes to and a fit
 * mode, one of the `PageDestination*` variants below.
 *
 * Coordinates are PDF points from the top-left of the visible box of the
 * page it goes to, y down, not of the page the link sits on. A `null` `x`,
 * `y` or `zoom` keeps the viewer's current value.
 */
public typealias PageDestination = uniffi.epdf_ffi.PageDestination
/**
 * Shows `page` with the point `x`, `y` at the window's top-left corner, at
 * magnification `zoom`. A `null` value, or a `zoom` of 0, keeps the viewer's
 * current one.
 */
public typealias PageDestinationXyz = uniffi.epdf_ffi.PageDestination.Xyz
/** Fits the whole `page` in the window. */
public typealias PageDestinationFit = uniffi.epdf_ffi.PageDestination.Fit
/**
 * Fits the page's width in the window, with `y` (points from the page's top)
 * at the window's top edge. `null` keeps the current position.
 */
public typealias PageDestinationFitH = uniffi.epdf_ffi.PageDestination.FitH
/**
 * Fits the page's height in the window, with `x` (points from the page's
 * left) at the window's left edge. `null` keeps the current position.
 */
public typealias PageDestinationFitV = uniffi.epdf_ffi.PageDestination.FitV
/** Fits the box at `x`, `y` with `width` and `height`, in page points, in the window. */
public typealias PageDestinationFitR = uniffi.epdf_ffi.PageDestination.FitR
/** Fits the bounding box of the page's content in the window. */
public typealias PageDestinationFitB = uniffi.epdf_ffi.PageDestination.FitB
/**
 * Fits the width of the page's content bounding box, with `y` (points from
 * the page's top) at the window's top edge. `null` keeps the current position.
 */
public typealias PageDestinationFitBh = uniffi.epdf_ffi.PageDestination.FitBh
/**
 * Fits the height of the page's content bounding box, with `x` (points from
 * the page's left) at the window's left edge. `null` keeps the current
 * position.
 */
public typealias PageDestinationFitBv = uniffi.epdf_ffi.PageDestination.FitBv
/**
 * An annotation's identity: its page and either its object number in the
 * file ([AnnotationRefObjectNumber]) or its index among the base PDF's
 * annotations on that page ([AnnotationRefIndex]).
 */
public typealias AnnotationRef = uniffi.epdf_ffi.AnnotationRef
/**
 * An annotation with its own object number in the file, `annotObjectNumber`,
 * on `page`. Every annotation the engine creates has one.
 */
public typealias AnnotationRefObjectNumber = uniffi.epdf_ffi.AnnotationRef.ObjectNumber
/**
 * An annotation the file stores without an object number, by its `index`
 * among `page`'s annotations in the file as it was opened. The index stays
 * the annotation's for life, even after an edit gives it a number.
 */
public typealias AnnotationRefIndex = uniffi.epdf_ffi.AnnotationRef.Index
/**
 * One clickable link area on a page.
 *
 * `id` is stable per page. `bounds` is in page space: PDF points from the
 * page's top-left, y down. `targetJson` is the [PageLinkTarget] record as
 * JSON, and `annotationJson` the [AnnotationRef] record when the link is an
 * annotation. `hasAction` means the link carries an action tree, which runs
 * instead of the target when the actions plugin is installed. `attached`
 * marks a link grouped under another annotation, and `hover` says which
 * pointer enter and exit actions the file asks for, `null` for none.
 */
public typealias LinkItem = uniffi.epdf_plugin_link.LinkItem
/** Whether a link's annotation has actions for the pointer entering it (`enter`) and leaving it (`exit`). */
public typealias LinkHoverFlags = uniffi.epdf_plugin_link.LinkHoverFlags
/**
 * A bare target ([LinkInputTarget], as JSON) or a link named by its page and
 * id ([LinkInputLink]).
 */
public typealias LinkInput = uniffi.epdf_plugin_link.LinkInput
/** A target, `targetJson`, as [PageLinkTarget] JSON. */
public typealias LinkInputTarget = uniffi.epdf_plugin_link.LinkInput.Target
/**
 * A link on `page`, by its `id`. Activating it this way runs its action tree
 * too, when it has one.
 */
public typealias LinkInputLink = uniffi.epdf_plugin_link.LinkInput.Link
/**
 * What activating a target would do: one of the `LinkResolution*` variants
 * below.
 */
public typealias LinkResolution = uniffi.epdf_plugin_link.LinkResolution
/**
 * A page of this document, `destinationJson`, as [PageDestination] JSON.
 * Pass it to the stage to go there.
 */
public typealias LinkResolutionDestination = uniffi.epdf_plugin_link.LinkResolution.Destination
/** A web address, `uri`, as the file writes it, whoever would open it. */
public typealias LinkResolutionUri = uniffi.epdf_plugin_link.LinkResolution.Uri
/** A named action, `name`, such as `NextPage` or `Print`, for your app to carry out. */
public typealias LinkResolutionNamed = uniffi.epdf_plugin_link.LinkResolution.Named
/**
 * A target the plugin can't follow (another file, a launch, a script, or a
 * `goto` to a page the document doesn't have), `targetJson`, as
 * [PageLinkTarget] JSON.
 */
public typealias LinkResolutionReported = uniffi.epdf_plugin_link.LinkResolution.Reported
/**
 * What an activation did, or hands to you to do: one of the
 * `LinkActivation*` variants below.
 *
 * Open an address on [LinkActivationUri] only. On [LinkActivationOpenedUri] your [ViewerUriOpener]
 * has it already, and opening it again opens it twice.
 */
public typealias LinkActivation = uniffi.epdf_plugin_link.LinkActivation
/** The stage scrolled to the link's destination. */
public typealias LinkActivationRevealed = uniffi.epdf_plugin_link.LinkActivation.Revealed
/**
 * There was no stage to scroll, so the destination, `destinationJson`, as
 * [PageDestination] JSON, is yours to show.
 */
public typealias LinkActivationDestination = uniffi.epdf_plugin_link.LinkActivation.Destination
/** A web address, `uri`, for your app to open if it wants to: no [ViewerPlatform] opens addresses. */
public typealias LinkActivationUri = uniffi.epdf_plugin_link.LinkActivation.Uri
/**
 * A web address, `address`, that went to your [ViewerUriOpener]. Don't open it here. It's the text as
 * the file writes it, such as `www.example.com`, where the opener gets `https://www.example.com`. An
 * opener that fails says so on [PdfViewer.observeReportedErrors], not here.
 */
public typealias LinkActivationOpenedUri = uniffi.epdf_plugin_link.LinkActivation.OpenedUri
/** A named action, `name`, such as `NextPage` or `Print`, for your app to carry out. */
public typealias LinkActivationNamed = uniffi.epdf_plugin_link.LinkActivation.Named
/**
 * A target the plugin can't follow (another file, a launch, a script, or a
 * `goto` to a page the document doesn't have), `targetJson`, as
 * [PageLinkTarget] JSON.
 */
public typealias LinkActivationReported = uniffi.epdf_plugin_link.LinkActivation.Reported
/** The link's action tree went to the actions plugin, which runs it. */
public typealias LinkActivationDispatched = uniffi.epdf_plugin_link.LinkActivation.Dispatched
/** Nothing happened. The engine never produces it today. */
public typealias LinkActivationNone = uniffi.epdf_plugin_link.LinkActivation.None
/**
 * What [LinkCapability.observeEvents] delivers: [LinkEventActivated] after
 * any activation, and [LinkEventLoaded] when a page's links were read.
 */
public typealias LinkEvent = uniffi.epdf_plugin_link.LinkEvent
/** A link or target was activated. Its `event` is a [LinkActivatedEvent]. */
public typealias LinkEventActivated = uniffi.epdf_plugin_link.LinkEvent.Activated
/**
 * A page's links were read. Its `event` is a [LinkLoadedEvent]. Never sent with the annotation plugin
 * installed, which holds the links then.
 */
public typealias LinkEventLoaded = uniffi.epdf_plugin_link.LinkEvent.Loaded
/**
 * A link or target was activated: the target, `targetJson`, as
 * [PageLinkTarget] JSON, and what the activation did, `activation`.
 */
public typealias LinkActivatedEvent = uniffi.epdf_plugin_link.LinkActivatedEvent
/**
 * A page's links were read, `page`, the first time or again after an
 * annotation on the page changed. A failed read sends none, and neither does any
 * read with the annotation plugin installed.
 */
public typealias LinkLoadedEvent = uniffi.epdf_plugin_link.LinkLoadedEvent

/**
 * A document's links: where they are, what they target, and activating them.
 * Get one with [PdfViewer.link]; the viewer needs
 * `ViewerConfig(interaction = true, link = true)`. Taps reach links once
 * [registerTapHandler] has run. It keeps the viewer alive. Operations that need the
 * document fail with `instance-closed` after it closes. [observeEvents] completes.
 *
 * Web addresses go to your [ViewerUriOpener] ([PdfViewer.setPlatform]). Without
 * one, a [LinkActivationUri], returned or on [observeEvents], is the app's to
 * open.
 *
 * Targets cross as the engine's JSON: [uniffi.epdf_plugin_link.LinkItem.targetJson] is the
 * page-space [PageLinkTarget] record (`{"kind": "uri", "uri": …}`), and a
 * destination resolution or activation carries the [PageDestination] record.
 */
public class LinkCapability internal constructor(
    private val handle: LinkHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Where loading the page's links stands. `"ready"` with the annotation
     * plugin installed, for a page the document has.
     *
     * @return `"idle"`, `"loading"`, `"ready"`, `"error"` or `"forbidden"`.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun status(page: PageRef): String = viewer.call { handle.status(page) }

    /** Empty until the page loads ([ensureLoaded]). */
    public suspend fun links(page: PageRef): List<LinkItem> = viewer.call { handle.links(page) }

    /**
     * The link with this id on the page, or `null` when the page has none
     * with it or its links aren't loaded yet.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun link(id: String, page: PageRef): LinkItem? = viewer.call { handle.link(page, id) }

    /** The smallest link under a page point. */
    public suspend fun link(point: Point, page: PageRef): LinkItem? = viewer.call { handle.linkAt(page, point) }

    /**
     * Every link in the document, loading pages as needed.
     *
     * With the annotation plugin installed this loads nothing and returns the
     * links read so far, so call [AnnotationCapability.refresh] first.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] for a link
     *   whose annotation names no page, rather than dropping it, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun allLinks(): List<LinkItem> = viewer.call { handle.allLinks() }

    /**
     * Reads the page's links, if they aren't read yet, and returns when
     * they're ready.
     *
     * With the annotation plugin installed it returns at once: that plugin
     * owns the links.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] for a page the
     *   document doesn't have, the read's own error when it fails ([status]
     *   then says `"error"`), or [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     */
    public suspend fun ensureLoaded(page: PageRef) {
        viewer.call { handle.ensureLoaded(page) }
    }

    /**
     * Whether the page's links have been read and are current. `true` with
     * the annotation plugin installed, for a page the document has.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun isLoaded(page: PageRef): Boolean = viewer.call { handle.isLoaded(page) }

    /** What activating a target would do, with no side effect. */
    public suspend fun resolve(targetJson: String): LinkResolution = viewer.call { handle.resolve(targetJson) }

    /** What activating a typed target would do, with no side effect. */
    public suspend fun resolve(target: AnnotationLinkTarget): LinkResolution = resolve(target.json())

    /**
     * Follows a link as a tap does, and fires [LinkEventActivated] on
     * [observeEvents].
     *
     * A `goto` scrolls the stage when the viewer has one, and a link with an
     * action tree runs it through the actions plugin when that's installed.
     * The link runs against its own page.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when the page
     *   has no link with that id, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun activate(link: LinkItem): LinkActivation =
        viewer.call { handle.activate(LinkInputLink(page = link.page, id = link.id)) }

    /**
     * Follows a bare target and fires [LinkEventActivated] on
     * [observeEvents].
     *
     * @param targetJson A [PageLinkTarget] record as JSON.
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when
     *   [targetJson] isn't JSON, or [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     */
    public suspend fun activate(targetJson: String): LinkActivation =
        viewer.call { handle.activate(LinkInputTarget(targetJson)) }

    /**
     * Follows a typed target and fires [LinkEventActivated] on
     * [observeEvents].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun activate(target: AnnotationLinkTarget): LinkActivation = activate(target.json())

    /** `null` when no link is under the point. */
    public suspend fun activate(point: Point, page: PageRef): LinkActivation? = viewer.call { handle.activateAt(page, point) }

    /**
     * A label for the link's target, for a tooltip: the URL, the action's
     * name, `Go to destination`, or `Link`.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when the page
     *   has no link with that id, or [PdfException.Code.INSTANCE_CLOSED]
     *   after the document closes or the viewer is destroyed.
     */
    public suspend fun label(link: LinkItem): String =
        viewer.call { handle.label(LinkInputLink(page = link.page, id = link.id)) }

    /**
     * A label for a target that isn't a link on a page (an annotation's link,
     * an outline entry): the URL, `Go to destination`, ...
     */
    public suspend fun label(targetJson: String): String = viewer.call { handle.label(LinkInputTarget(targetJson)) }

    /**
     * A label for a typed target, for a tooltip: the URL, the action's name
     * or `Go to destination`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun label(target: AnnotationLinkTarget): String = label(target.json())

    /**
     * Whether the active tool lets taps follow links: it enables `link-nav`,
     * as [ToolId.POINTER], [ToolId.PAN] and [ToolId.FORM_FILL] do. A link attached to another
     * annotation is not followed while the tool also enables `annotation-edit`, as the first two do.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun isNavigationEngaged(): Boolean = viewer.call { handle.isNavigationEngaged() }

    /**
     * Lets taps on the interaction hub follow links: under a `link-nav` tool,
     * a tap that goes down and up on one link activates it, and the outcome
     * arrives on [observeEvents] (a [LinkActivationUri] is the app's to open, a
     * [LinkActivationOpenedUri] is with its [ViewerUriOpener]).
     * A link attached to another annotation is passed over while the tool also
     * enables `annotation-edit`.
     * A reader that forwards its pointer samples with
     * [InteractionCapability.dispatchPointer] calls this once per document. A
     * drag that starts on a link still scrolls.
     */
    public suspend fun registerTapHandler(): Registration = Registration(viewer.call { handle.registerTapHandler() })

    /**
     * Activations and page loads. Completes when the document closes (at once
     * if it already has) or the viewer is destroyed. Each collection is a new
     * subscription.
     */
    public fun observeEvents(): Flow<LinkEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : LinkEventListener {
                override fun onEvent(event: LinkEvent) {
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
 * The link capability for [document]. Throws `unsupported` when the viewer was
 * built without the link plugin, whatever the document's state.
 */
public suspend fun PdfViewer.link(document: DocumentInfo): LinkCapability =
    LinkCapability(call { host.link(document.id) }, this)
