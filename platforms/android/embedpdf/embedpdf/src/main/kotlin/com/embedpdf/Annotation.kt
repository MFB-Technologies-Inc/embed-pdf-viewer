package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_annotation.AnnotationDraftsHandle
import uniffi.epdf_plugin_annotation.AnnotationEventListener
import uniffi.epdf_plugin_annotation.AnnotationHandle
import uniffi.epdf_plugin_annotation.AnnotationOverlayListener
import uniffi.epdf_plugin_annotation.AnnotationSelectionHandle
import uniffi.epdf_plugin_annotation.AnnotationThreadsHandle
import uniffi.epdf_plugin_annotation.AnnotationToolsHandle

// `AnnotationRef`, `PdfLinkTarget` and `PageDestination` are declared in
// Link.kt.
//
// The plugin speaks the engine's records: a record carries its ref, page,
// subtype, rect, text members and authority typed, and the rest as JSON
// (`AnnotationRecord.fieldsJson`). Reads hand it out as `AnnotationInfo`,
// which types the timestamps, the subtype, the blend mode and each kind's
// members. Create fields, patches, tool defaults and selection values are the
// engine's field bags: typed as `AnnotationDraft` and `AnnotationPatch`
// (`AnnotationDraft.kt`), or passed as JSON objects for what the typed forms
// don't cover.
/**
 * Where a polygon or polyline being drawn sits, for a Finish button: its `page`, the `bounds` of
 * its points in page space (points from the top-left, y down), how many points it has
 * (`pointCount`) and needs (`minPoints`: 3 for a polygon, 2 for a polyline), and `canFinish`.
 * `closed` is `true` for a polygon.
 */
public typealias CreationDraftAnchor = uniffi.epdf_ffi.CreationDraftAnchor
/**
 * An annotation as the engine reads it, untyped: its `annotationRef`, `page`, `subtype`, `rect`
 * (page space), text members, `canUpdate` and `canDelete`, and the whole record as `fieldsJson`.
 * [AnnotationInfo] wraps one with typed members; its [AnnotationInfo.record] gives this back.
 */
public typealias AnnotationRecord = uniffi.epdf_plugin_annotation.AnnotationRecord
/** The polygon or polyline being drawn: its `page`, and the draft as the plugin holds it in `draftJson`. */
public typealias AnnotationCreationDraft = uniffi.epdf_plugin_annotation.AnnotationCreationDraft
/**
 * One control in a style panel, for a tool or the selection: the field `key` it edits, the kind of
 * `control` (`color`, `number`, `choice`, `flag`, `text`, `textFormat` or `link`), its English `label` and the
 * `labelKey` to translate it with. The range or options it offers are in `propertyJson`.
 */
public typealias AnnotationProperty = uniffi.epdf_plugin_annotation.AnnotationProperty
/**
 * Which annotations [AnnotationCapability.list] returns: those on `pages`, of `subtype` (the wire
 * string, such as `"ink"`), or both. A `null` member doesn't filter.
 */
public typealias AnnotationFilter = uniffi.epdf_plugin_annotation.AnnotationFilter
/**
 * What a change to several annotations did, one by one: the refs it `applied` and the ones that
 * `failed`, each with its error. A failure of one doesn't stop the others. `applied` also lists a ref
 * that was left as it is, or changed only in part, because it is locked or the session may not change
 * it. A lock doesn't keep the flags and the text from changing.
 */
public typealias AnnotationBatchResult = uniffi.epdf_plugin_annotation.AnnotationBatchResult
/** One annotation a batch couldn't change (`annotationRef`), and the `error` the engine gave for it. */
public typealias AnnotationBatchFailure = uniffi.epdf_plugin_annotation.AnnotationBatchFailure
/**
 * What [AnnotationCapability.import] made: the copied `annotations`, a `refMap` from each bundle
 * ref to its copy's ref, and what the engine left out, and why, as JSON in `droppedJson`.
 */
public typealias AnnotationImportResult = uniffi.epdf_plugin_annotation.AnnotationImportResult
/** One entry of an import's ref map: the annotation in the bundle (`from`) and the copy it became (`to`). */
public typealias AnnotationRefMapping = uniffi.epdf_plugin_annotation.AnnotationRefMapping
/**
 * How [AnnotationCapability.duplicate] copies: the `page` the copies go on (`null` keeps each on
 * its original's page), an `offset` in page points (`x` right, `y` down), and whether to `select`
 * them.
 */
public typealias AnnotationDuplicateOptions = uniffi.epdf_plugin_annotation.AnnotationDuplicateOptions
/**
 * What a duplicate made: the copied `annotations`, in the order their originals were named, and
 * what it left out, and why, as JSON in `droppedJson`.
 */
public typealias AnnotationDuplicateResult = uniffi.epdf_plugin_annotation.AnnotationDuplicateResult
/**
 * What [AnnotationCapability.stageRemeasure] did on a `page`: the measurements it `updated`, the
 * ones it `skipped` and why, and the ones that `failed`. `error` is set, and nothing changed, when
 * the annotations hadn't loaded yet.
 */
public typealias AnnotationRemeasureReport = uniffi.epdf_plugin_annotation.AnnotationRemeasureReport
/** A measurement (`annotationRef`) a re-measure left as it was, with the `reason`. */
public typealias AnnotationRemeasureSkip = uniffi.epdf_plugin_annotation.AnnotationRemeasureSkip
/**
 * Why a re-measure left a measurement alone: `NO_AUTHORITY` (the session may not change it),
 * `LOCKED`, `FOREIGN_MEASURE` (its scale isn't a rectilinear one), or `UNAVAILABLE` (it has no
 * readout at the new scale).
 */
public typealias AnnotationRemeasureSkipReason = uniffi.epdf_plugin_annotation.AnnotationRemeasureSkipReason
/**
 * What [AnnotationCapability.observeEvents] delivers: one of the `AnnotationEvent*` variants below.
 *
 * [AnnotationEventCreated], [AnnotationEventUpdated] and [AnnotationEventDeleted] are confirmed
 * changes, whoever made them, and [AnnotationEventReordered] a page's new drawing order.
 * [AnnotationEventResynced] means the annotations were read again, on every page or on some. The
 * selection, draft, editing and hover events follow the editing state, and
 * [AnnotationEventThreadChanged] a comment thread. [AnnotationEventWriteFailed] is a change the
 * user made that the engine refused; it's already gone from the view when this arrives.
 */
public typealias AnnotationEvent = uniffi.epdf_plugin_annotation.AnnotationEvent
/**
 * The annotations were read again, as after a document opens, on the `pages` it names. It isn't a
 * list of creates: list those pages again.
 */
public typealias AnnotationEventResynced = uniffi.epdf_plugin_annotation.AnnotationEvent.Resynced
/**
 * An annotation was created, by anyone. `event` holds it as the engine confirmed it;
 * [AnnotationChangedEvent.annotationInfo] gives it typed.
 */
public typealias AnnotationEventCreated = uniffi.epdf_plugin_annotation.AnnotationEvent.Created
/** An annotation changed, by anyone. `event` holds it as it is now. */
public typealias AnnotationEventUpdated = uniffi.epdf_plugin_annotation.AnnotationEvent.Updated
/** Annotations were deleted. `event` lists everything that went and their page. */
public typealias AnnotationEventDeleted = uniffi.epdf_plugin_annotation.AnnotationEvent.Deleted
/** The drawing order of a `page`'s annotations changed. `order` lists them back to front. */
public typealias AnnotationEventReordered = uniffi.epdf_plugin_annotation.AnnotationEvent.Reordered
/** The selection changed: `refs` is selected now, `previousRefs` was before. */
public typealias AnnotationEventSelectionChanged = uniffi.epdf_plugin_annotation.AnnotationEvent.SelectionChanged
/**
 * A polygon or polyline started, changed or ended while being drawn. `draft` is the drawing in
 * progress, `null` when it ended.
 */
public typealias AnnotationEventDraftChanged = uniffi.epdf_plugin_annotation.AnnotationEvent.DraftChanged
/**
 * Typing in a text annotation started or ended. `annotationRef` is the annotation being typed in,
 * `null` when typing ended.
 */
public typealias AnnotationEventEditingChanged = uniffi.epdf_plugin_annotation.AnnotationEvent.EditingChanged
/**
 * The pointer moved onto or off an annotation. `annotationRef` is the one under the pointer, `null`
 * when there's none.
 */
public typealias AnnotationEventHoverChanged = uniffi.epdf_plugin_annotation.AnnotationEvent.HoverChanged
/**
 * A comment thread changed through this viewer: `rootRef` is the thread's first comment and
 * `change` says what changed.
 */
public typealias AnnotationEventThreadChanged = uniffi.epdf_plugin_annotation.AnnotationEvent.ThreadChanged
/**
 * The engine refused a change the user made to `refs`, for the reason in `error`. The change is
 * already gone from the view.
 */
public typealias AnnotationEventWriteFailed = uniffi.epdf_plugin_annotation.AnnotationEvent.WriteFailed
/**
 * One annotation being made, as nodes to draw over its page's bitmap: its `id`, its `source`
 * (`DRAFT` or `GHOST`), the `frame` it draws in and
 * the `frameRotation` to turn its nodes by about the frame's centre, the `opacity` the whole item
 * draws at, and its `nodes`, in unrotated page points. Read them with
 * [AnnotationDraftsCapability.overlayItems].
 */
public typealias AnnotationOverlayItem = uniffi.epdf_plugin_annotation.AnnotationOverlayItem
/**
 * Why an overlay item is drawn: `DRAFT` for something being made (a stroke being drawn, a markup
 * preview), `GHOST` for a see-through preview of what a tool would place.
 */
public typealias AnnotationOverlaySource = uniffi.epdf_plugin_annotation.AnnotationOverlaySource
/**
 * One thing an overlay item draws: one of the `AnnotationSceneNode*` variants below, each with its
 * `paint` and an optional `clip` rect, in unrotated page points.
 */
public typealias AnnotationSceneNode = uniffi.epdf_plugin_annotation.AnnotationSceneNode
/** A box, `rect`. */
public typealias AnnotationSceneNodeRectangle = uniffi.epdf_plugin_annotation.AnnotationSceneNode.Rectangle
/** The ellipse inside the box `rect`. */
public typealias AnnotationSceneNodeEllipse = uniffi.epdf_plugin_annotation.AnnotationSceneNode.Ellipse
/** A line from `a` to `b`. */
public typealias AnnotationSceneNodeLine = uniffi.epdf_plugin_annotation.AnnotationSceneNode.Line
/** `points` joined by lines, and back to the first when `closed`. */
public typealias AnnotationSceneNodePoly = uniffi.epdf_plugin_annotation.AnnotationSceneNode.Poly
/** A path, as its `segments`. */
public typealias AnnotationSceneNodePath = uniffi.epdf_plugin_annotation.AnnotationSceneNode.Path
/**
 * `text` at `fontSize` in `fontFamily` (the default font when `null`), its baseline starting at
 * `at`, turned by `rotation` degrees clockwise about `at`.
 */
public typealias AnnotationSceneNodeText = uniffi.epdf_plugin_annotation.AnnotationSceneNode.Text
/**
 * How a scene node paints: `fill` and `stroke` colours (`null` means none), stroke `width`,
 * `opacity`, `dash`, `blend`, `lineCap`, `join`, the `evenOdd` fill rule, and `hairline` (a 1-point
 * stroke in view space whatever the zoom).
 */
public typealias AnnotationScenePaint = uniffi.epdf_plugin_annotation.AnnotationScenePaint
/** One step of a scene path: one of the `AnnotationPathSegment*` variants below, in page points. */
public typealias AnnotationPathSegment = uniffi.epdf_plugin_annotation.AnnotationPathSegment
/** Starts a new subpath at `to`. */
public typealias AnnotationPathSegmentMoveTo = uniffi.epdf_plugin_annotation.AnnotationPathSegment.MoveTo
/** A straight line to `to`. */
public typealias AnnotationPathSegmentLineTo = uniffi.epdf_plugin_annotation.AnnotationPathSegment.LineTo
/** A quadratic curve to `to`, bent toward `control`. */
public typealias AnnotationPathSegmentQuadTo = uniffi.epdf_plugin_annotation.AnnotationPathSegment.QuadTo
/** A cubic curve to `to`, bent toward `control1` and then `control2`. */
public typealias AnnotationPathSegmentCubicTo = uniffi.epdf_plugin_annotation.AnnotationPathSegment.CubicTo
/** Closes the subpath with a line back to its start. */
public typealias AnnotationPathSegmentClose = uniffi.epdf_plugin_annotation.AnnotationPathSegment.Close
/**
 * The view an overlay is laid out for: the `zoom` from page points to view points and the page's
 * `rotation` in the view, in degrees clockwise.
 */
public typealias AnnotationViewEnv = uniffi.epdf_plugin_annotation.AnnotationViewEnv
/**
 * A created or updated annotation, as the engine confirmed it: `annotation` is the record, and
 * [annotationInfo] the same record typed.
 */
public typealias AnnotationChangedEvent = uniffi.epdf_plugin_annotation.AnnotationChangedEvent
/**
 * A confirmed delete: every annotation that went with it (replies, a popup) in `refs`, the deleted
 * annotation first, and their `page`.
 */
public typealias AnnotationDeletedEvent = uniffi.epdf_plugin_annotation.AnnotationDeletedEvent
/**
 * The pages an [AnnotationEventResynced] read again: [AnnotationResyncedPagesAll] or
 * [AnnotationResyncedPagesPages].
 */
public typealias AnnotationResyncedPages = uniffi.epdf_plugin_annotation.AnnotationResyncedPages
/** Every page was read again. */
public typealias AnnotationResyncedPagesAll = uniffi.epdf_plugin_annotation.AnnotationResyncedPages.All
/** These `pages` were read again. */
public typealias AnnotationResyncedPagesPages = uniffi.epdf_plugin_annotation.AnnotationResyncedPages.Pages
/**
 * What changed in a comment thread: a `REPLY` was added, a comment's `TEXT` changed, its review
 * `STATUS` or `MARKED` state changed, or a member was `DELETED`.
 */
public typealias AnnotationThreadChange = uniffi.epdf_plugin_annotation.AnnotationThreadChange
/**
 * What a style panel shows: the `properties` it can edit, their current values as an engine field
 * bag in `valuesJson`, and the keys whose values differ across the selection in `mixed`. For a tool
 * ([AnnotationToolsCapability.properties]), `mixed` is always empty.
 */
public typealias AnnotationSelectionProps = uniffi.epdf_plugin_annotation.AnnotationSelectionProps
/**
 * A text style that [AnnotationSelectionCapability.toggle] turns on or off: `BOLD`, `ITALIC` or
 * `UNDERLINE`.
 */
public typealias AnnotationTextFormat = uniffi.epdf_plugin_annotation.AnnotationTextFormat
/**
 * One authoring tool: its `id` (pass it to [InteractionCapability.activateTool]), the `subtype` it
 * creates, the `preset` its defaults are stored under (usually its `id`), its `cursor` as a CSS
 * cursor name, the interaction tags it `enables`, and whether it turns new annotations `upright` on
 * a rotated page. `toolJson` has every member.
 */
public typealias AnnotationTool = uniffi.epdf_plugin_annotation.AnnotationTool
/**
 * An image, or a one-page PDF, to stamp: its `bytes` (PNG, JPEG or PDF). The engine reads the
 * format from the bytes, so `mimeType` is only a hint. `name` and `subject` are written to the
 * stamp.
 */
public typealias AnnotationStampSource = uniffi.epdf_plugin_annotation.AnnotationStampSource
/**
 * Where a stamp lands: its `center` on `page`, in page space (points from the top-left, y down),
 * and an optional `rotation` in degrees clockwise (`null` is 0).
 */
public typealias AnnotationStampPlacement = uniffi.epdf_plugin_annotation.AnnotationStampPlacement
/**
 * A file to attach: its `bytes`, the `name` the PDF stores (`/UF`), and an optional `mimeType` and
 * `description`.
 */
public typealias AnnotationAttachmentFile = uniffi.epdf_plugin_annotation.AnnotationAttachmentFile
/**
 * The end of a run of selected text, where a caret goes: the last glyph's quad and the direction
 * the text runs, as the selection plugin's JSON in `anchorJson`.
 */
public typealias AnnotationTextEndAnchor = uniffi.epdf_plugin_annotation.AnnotationTextEndAnchor
/**
 * One page's text quads for a markup preview: the `page`, and the quads as the engine's `Quad[]`
 * JSON in `quadsJson`.
 */
public typealias AnnotationPageQuads = uniffi.epdf_plugin_annotation.AnnotationPageQuads
/**
 * One comment (a thread's root, a reply or a grouped part): its `annotationRef`, `author`, `contents` and
 * `modifiedAt` (the engine's ISO 8601 text, `null` when the document doesn't say).
 */
public typealias AnnotationComment = uniffi.epdf_plugin_annotation.AnnotationComment
/**
 * A comment thread: its `root`, the `replies` (oldest first, undated ones last), the latest review
 * `status` anyone set (`"accepted"`, `"rejected"`, ...), the users who marked it (`markedBy`), and
 * the comments of the annotations grouped with one in the thread (`groupedParts`), such as the
 * strikeout of a suggested replacement. Those aren't replies.
 */
public typealias AnnotationCommentThread = uniffi.epdf_plugin_annotation.AnnotationCommentThread
/**
 * What this session may do to a comment: `canReply`, `canEditText`, `canDelete` (the comment with
 * its replies), `canSetStatus` on the thread, and `canDeleteThread`.
 */
public typealias AnnotationCommentPermissions = uniffi.epdf_plugin_annotation.AnnotationCommentPermissions
/**
 * A review status from `/StateModel Review`: `ACCEPTED`, `REJECTED`, `CANCELLED`, `COMPLETED`, or
 * `NONE`, which clears a status set before.
 */
public typealias AnnotationThreadStatus = uniffi.epdf_plugin_annotation.AnnotationThreadStatus
/**
 * What deleting a thread did. It's all or nothing: either every member is in `deleted`, or
 * `deleted` is empty and `failed` says what blocked it.
 */
public typealias AnnotationThreadDeleteResult = uniffi.epdf_plugin_annotation.AnnotationThreadDeleteResult
/**
 * A thread member (`annotationRef`) that kept its thread from being deleted, and an `error` whose
 * message can be empty.
 */
public typealias AnnotationThreadDeleteFailure = uniffi.epdf_plugin_annotation.AnnotationThreadDeleteFailure
/**
 * What a placing tool asks the file picker for: the `toolId` and `subtype`, an optional MIME filter
 * in `accept` (`image/png,image/jpeg,application/pdf`), and the `page` and `point` (page space) the
 * file goes to.
 */
public typealias AnnotationFilePromptRequest = uniffi.epdf_plugin_annotation.AnnotationFilePromptRequest
/** The file a picker returns: its `bytes`, and an optional `name` and `mimeType`. */
public typealias AnnotationPickedFile = uniffi.epdf_plugin_annotation.AnnotationPickedFile

/**
 * The host's file picker: asked for a file when a tool places one (a stamp
 * image, an attachment). `null` is the user cancelling. `pick` is called
 * off the main thread and may suspend for as long as the user takes; build
 * the answer from bytes with [AnnotationPickedFile]'s constructor, or from a
 * document the user picked with `AnnotationPickedFile(resolver, uri)`.
 */
public typealias AnnotationFilePicker = uniffi.epdf_plugin_annotation.AnnotationFilePicker

/**
 * A document's annotations. Get one with [PdfViewer.annotations]; the viewer
 * needs `ViewerConfig(interaction = true, annotation = "")` (the settings JSON
 * over the defaults; `""` for the defaults). It keeps the viewer alive. Operations that need the
 * document fail with `instance-closed` after it closes. [observeEvents] completes.
 *
 * Pointer editing goes through the interaction hub: forward samples with
 * [InteractionCapability.dispatchPointer] and the plugin's own handlers draw,
 * select and move annotations under the active tool.
 *
 * Field bags (create fields, patches, tool defaults, selection values) cross
 * as the engine's JSON objects. Each JSON entry point stays when a typed one
 * joins it, as the way to set what the typed form doesn't cover.
 * @sample com.embedpdf.samples.highlightAWord
 */
public class AnnotationCapability internal constructor(
    private val handle: AnnotationHandle,
    /**
     * The viewer this capability belongs to. A model that follows the
     * capability reads the viewer's state revisions through it.
     */
    public val viewer: PdfViewer,
) {
    /** Current annotation settings, including the open per-tool engine field bags. */
    public suspend fun settings(): String = viewer.call { handle.settings() }

    /** Merges a settings JSON object using the shared Rust settings store. */
    public suspend fun updateSettings(changesJson: String) {
        viewer.call { handle.updateSettings(changesJson) }
    }

    /**
     * Puts the settings back to what the `ViewerConfig` registered over the defaults. Tools
     * registered at runtime stay. The settings are shared, so this reaches every open document.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    // Each sub-capability keeps the viewer alive, as this one does, so one
    // held on its own still answers. Nothing the viewer owns holds a
    // capability, so this makes no cycle; a handler the kernel keeps (a file
    // picker) that captures one does, as it would capturing this one.

    /** Select, group, rotate and restyle the selected annotations. */
    public val selection: AnnotationSelectionCapability
        get() = AnnotationSelectionCapability(handle.selection(), viewer)

    /** The authoring tools, their defaults and the snap settings. */
    public val tools: AnnotationToolsCapability
        get() = AnnotationToolsCapability(handle.tools(), viewer)

    /** Creation drafts, text editing, markup from text, stamps and placement. */
    public val drafts: AnnotationDraftsCapability
        get() = AnnotationDraftsCapability(handle.drafts(), viewer)

    /** Comment threads and the links attached to annotations. */
    public val threads: AnnotationThreadsCapability
        get() = AnnotationThreadsCapability(handle.threads(), viewer)

    /**
     * One annotation, as the plugin holds it now.
     *
     * It reads what the view shows, including a change still on its way to the engine (see
     * [isPending]); it doesn't ask the engine.
     *
     * @return the annotation, or `null` when the document has none with that ref.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun get(ref: AnnotationRef): AnnotationInfo? = viewer.call { handle.get(ref) }?.let(::AnnotationInfo)

    /**
     * @sample com.embedpdf.samples.listAnnotations
     */
    public suspend fun list(filter: AnnotationFilter? = null): List<AnnotationInfo> =
        viewer.call { handle.list(filter) }.map(::AnnotationInfo)

    /**
     * The selected annotations. Empty when nothing is selected.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun selected(): List<AnnotationInfo> = viewer.call { handle.selected() }.map(::AnnotationInfo)

    /**
     * A self-contained annotation bundle, including resource bytes encoded as
     * `$bytes`. Leaving out both filters selects all. Supplied pages and refs
     * contribute their union; an empty list contributes no members and does
     * not override the other filter.
     *
     * Needs `doc.annotate.read` ([canRead]) and `doc.download`.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the user lacks one of them.
     */
    public suspend fun export(refs: List<AnnotationRef>? = null, pages: List<PageRef>? = null): String =
        viewer.callCancellable { token -> handle.export(refs, pages, token) }

    /**
     * Copies a bundle using the engine's `AnnotationImportOptions` JSON
     * vocabulary.
     *
     * A copy that started lands even when the caller is cancelled, and the
     * caller then sees its cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun import(bundleJson: String, optionsJson: String = "{}"): AnnotationImportResult =
        viewer.callCancellable { token -> handle.import(bundleJson, optionsJson, token) }

    /**
     * Copies [refs] as one change, one step to undo. A copy carries its
     * original's fields, drawing, file and link under its own ref and name;
     * copies keep the links between them, and a reply comes only when it is
     * named. [uniffi.epdf_plugin_annotation.AnnotationDuplicateOptions.offset] moves each copy, in page
     * points (`x` to the right, `y` down), and
     * [uniffi.epdf_plugin_annotation.AnnotationDuplicateOptions.page] puts the copies on another page.
     * The result lists the copies in the order their originals were named.
     *
     * Throws `permission-denied` without `annotations:create`, `not-found`
     * for an annotation or page the document doesn't have, and
     * `invalid-input` for another plugin's record (a form field's box) or an
     * offset that is NaN or an infinity. An empty list copies nothing.
     *
     * A copy that started lands even when the caller is cancelled, and the
     * caller then sees its cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun duplicate(
        refs: List<AnnotationRef>,
        options: AnnotationDuplicateOptions = AnnotationDuplicateOptions(),
    ): AnnotationDuplicateResult = viewer.callCancellable { token -> handle.duplicate(refs, options, token) }

    /**
     * Whether this session may copy [refs]: it may create annotations, and
     * each is in the document, unlocked and copyable. `false` for an empty
     * list. [duplicate] copies a locked one all the same.
     */
    public suspend fun canDuplicate(refs: List<AnnotationRef>): Boolean = viewer.call { handle.canDuplicate(refs) }

    /**
     * Whether people move this annotation: `false` for one that sits on text
     * (a highlight, a caret, a redaction of words) and for one the document
     * doesn't have. Whether a move would succeed now is [canUpdate].
     */
    public suspend fun isMovable(ref: AnnotationRef): Boolean = viewer.call { handle.isMovable(ref) }

    /**
     * Waits until the measurements can be remeasured: the annotations loaded
     * (a failed load retried) and every pending load settled. Call it before
     * [stageRemeasure].
     */
    public suspend fun whenRemeasurable() {
        viewer.callCancellable { token -> handle.whenRemeasurable(token) }
    }

    /**
     * Updates every measurement on [page] to [scale] at once. Before the
     * annotations load it updates nothing and sets the report's
     * [uniffi.epdf_plugin_annotation.AnnotationRemeasureReport.error], so call [whenRemeasurable] first.
     *
     * Throws `invalid-input` for a NaN or an infinity anywhere in [scale],
     * before the engine sees it. Other values pass through unchecked: a scale
     * the readout can't use leaves each measurement in
     * [uniffi.epdf_plugin_annotation.AnnotationRemeasureReport.skipped] as
     * [uniffi.epdf_plugin_annotation.AnnotationRemeasureSkipReason.UNAVAILABLE].
     *
     * An update that started lands even when the caller is cancelled, and
     * the caller then sees its cancellation rather than the report (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun stageRemeasure(page: PageRef, scale: PdfMeasurement): AnnotationRemeasureReport {
        val scaleJson = try {
            AnnotationFieldBag.json(AnnotationMeasure.json(scale))
        } catch (e: PdfException) {
            throw PdfException(PdfException.Code.INVALID_INPUT, "the scale doesn't encode as JSON: ${e.detail}", "EncodingError", e)
        }
        return viewer.call { handle.stageRemeasure(page, scaleJson) }
    }

    /**
     * The topmost annotation the user can select under a page-space point (`getAt`). Hidden, `noView`
     * and read-only ones are passed over, and marks on text and redaction marks lie below the rest.
     * A shape without a fill is found only on its line, unless it's selected and can be moved.
     * A point on a handle of the selected annotation, or on its rotation handle, gives that annotation,
     * whatever else lies there. This call doesn't know the zoom: it places the handles as on a page
     * drawn at one dp a point.
     */
    public suspend fun hitTest(point: Point, page: PageRef): AnnotationInfo? =
        viewer.call { handle.hitTestAt(page, point) }?.let(::AnnotationInfo)

    /** Whether a change of this annotation is still on its way to the engine. */
    public suspend fun isPending(ref: AnnotationRef): Boolean = viewer.call { handle.isPending(ref) }

    /** The records mirror's status, as metadata, form and signature report it. */
    public suspend fun status(): ResourceStatus = viewer.call { handle.status() }

    /** Re-reads every annotation from the engine and waits for it. */
    public suspend fun refresh() {
        viewer.callCancellable { token -> handle.refresh(token) }
    }

    /** Waits until every load and page re-read in flight has settled. */
    public suspend fun whenSynced() {
        viewer.callCancellable { token -> handle.whenSynced(token) }
    }

    /**
     * Resolves with the created annotation's ref once the engine confirmed
     * it. [fieldsJson] is the engine's field bag for the subtype
     * (`{"subtype": "square", "box": …}`): the way to create a subtype, or set
     * a field, the typed drafts don't cover. [tool] picks the tool whose
     * defaults it starts from; [select] selects it afterwards, and leaving it
     * out is `false`, as in the engine (`AnnotationHandle::create` in
     * `crates/plugins/annotation/src/ffi/handle.rs`). [history] `false`
     * creates it without an undo step, for an annotation the app loads or
     * receives from its server. Throws `invalid-input` for a value the engine
     * refuses, naming the field.
     *
     * A create that started lands even when the caller is cancelled, and the
     * caller then sees its cancellation rather than the ref (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun create(
        fieldsJson: String,
        page: PageRef,
        tool: ToolId? = null,
        select: Boolean = false,
        history: Boolean = true,
    ): AnnotationRef =
        viewer.callCancellable { token -> handle.create(page, fieldsJson, tool?.value, select, history, token) }

    /**
     * Resolves with the created annotation's ref once the engine confirmed
     * it. [draft] is one of the typed drafts: [InkAnnotationDraft],
     * [HighlightAnnotationDraft], [UnderlineAnnotationDraft],
     * [StrikeoutAnnotationDraft], [SquigglyAnnotationDraft],
     * [NoteAnnotationDraft], [FreeTextAnnotationDraft],
     * [SquareAnnotationDraft], [CircleAnnotationDraft], [LineAnnotationDraft],
     * [PolylineAnnotationDraft], [PolygonAnnotationDraft],
     * [CaretAnnotationDraft], [LinkAnnotationDraft] or
     * [RedactionAnnotationDraft]. [tool] picks the tool whose defaults it
     * starts from; [select] selects it afterwards; [history] `false` creates
     * it without an undo step. Throws `invalid-input` for a value the engine
     * refuses, naming the field, or for a number JSON can't hold.
     *
     * A create that started lands even when the caller is cancelled, as with
     * the JSON form.
     */
    public suspend fun create(
        draft: AnnotationDraft,
        page: PageRef,
        tool: ToolId? = null,
        select: Boolean = false,
        history: Boolean = true,
    ): AnnotationRef =
        create(draft.json(), page, tool, select, history)

    /**
     * Changes an annotation. [patchJson] is the engine's field bag: members it
     * leaves out keep their values, and `null` clears one. Throws
     * `invalid-input` for a value the engine refuses, including another
     * subtype's fields. [history] `false` changes it without an undo step,
     * for a change the app receives from its server.
     *
     * A change that started lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun update(ref: AnnotationRef, patchJson: String, history: Boolean = true) {
        viewer.callCancellable { token -> handle.update(ref, patchJson, history, token) }
    }

    /**
     * Changes an annotation with the typed patch for its subtype:
     * [InkAnnotationPatch], [HighlightAnnotationPatch],
     * [UnderlineAnnotationPatch], [StrikeoutAnnotationPatch],
     * [SquigglyAnnotationPatch], [NoteAnnotationPatch],
     * [FreeTextAnnotationPatch], [SquareAnnotationPatch],
     * [CircleAnnotationPatch], [LineAnnotationPatch],
     * [PolylineAnnotationPatch], [PolygonAnnotationPatch],
     * [CaretAnnotationPatch], [LinkAnnotationPatch],
     * [RedactionAnnotationPatch], [StampAnnotationPatch] or
     * [FileAttachmentAnnotationPatch]. Members the patch leaves out keep
     * their values. [history] `false` changes it without an undo step.
     * Throws `invalid-input` for a value the engine refuses, including a
     * patch of another subtype's fields.
     *
     * A change that started lands even when the caller is cancelled, as with
     * the JSON form.
     * @sample com.embedpdf.samples.editAHighlight
     */
    public suspend fun update(ref: AnnotationRef, patch: AnnotationPatch, history: Boolean = true) {
        update(ref, patch.json(), history)
    }

    /**
     * Deletes an annotation. [history] `false` deletes it without an undo
     * step, for a delete the app receives from its server.
     *
     * A delete that started lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun delete(ref: AnnotationRef, history: Boolean = true) {
        viewer.callCancellable { token -> handle.delete(ref, history, token) }
    }

    /**
     * Moves [refs] together, in the order given, to [position] among their
     * page's annotations. The annotations and the neighbour a position names
     * must be on one page (`invalid-input` otherwise), and the neighbour must
     * exist (`not-found`).
     *
     * A move that started lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun reorder(refs: List<AnnotationRef>, position: AnnotationPosition) {
        viewer.callCancellable { token -> handle.reorder(refs, position.json, token) }
    }

    /**
     * Whether the session may see annotations: the `doc.annotate.read` permission.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canRead(): Boolean = viewer.call { handle.canRead() }

    /**
     * Whether the session may create annotations, as a create asks it. Replies and review statuses
     * need it too.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canCreate(): Boolean = viewer.call { handle.canCreate() }

    /**
     * Whether a person may move, resize or restyle the annotation now: its permission and its
     * flags (`locked`, `readOnly`, `hidden`, `noView`), asked fresh. `false` for an annotation the document doesn't have.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canUpdate(ref: AnnotationRef): Boolean = viewer.call { handle.canUpdate(ref) }

    /**
     * Whether a person may delete the annotation now: the permission and the flags of it, and the
     * permission and lock of every reply and popup that goes with it. [delete] doesn't look at flags,
     * so it still works on a locked one. `false` for an annotation the document doesn't have.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canDelete(ref: AnnotationRef): Boolean = viewer.call { handle.canDelete(ref) }

    /**
     * Installs the file picker a placing tool (a stamp, an attachment) asks
     * for its file. `null` removes it. Without one, such a tool asks the
     * [ViewerFilePicker] of [PdfViewer.setPlatform], and with neither it
     * declines the click. A file picked after the user switched tools is dropped. The
     * viewer keeps the picker until it is replaced or the document closes.
     */
    public suspend fun setFilePicker(picker: AnnotationFilePicker?) {
        viewer.call { handle.setFilePicker(picker?.let(::EncodableFilePicker)) }
    }

    /**
     * Confirmed changes, whoever made them, and selection, draft, editing and
     * comment-thread changes. Completes when the document closes (at once if
     * it already has) or the viewer is destroyed. An [AnnotationEventCreated]
     * or [AnnotationEventUpdated] event's [AnnotationChangedEvent.annotationInfo]
     * is its annotation as an [AnnotationInfo]. Each collection is a new
     * subscription.
     * @sample com.embedpdf.samples.followAnnotationChanges
     */
    public fun observeEvents(): Flow<AnnotationEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : AnnotationEventListener {
                override fun onEvent(event: AnnotationEvent) {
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
 * The selected annotations of one document: from
 * [AnnotationCapability.selection].
 */
public class AnnotationSelectionCapability internal constructor(
    private val handle: AnnotationSelectionHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Selects [refs], replacing the selection, or adding to it with [adding]. When none of them can
     * be selected, the selection stays as it was. An empty list clears it, unless [adding] is set.
     */
    public suspend fun select(refs: List<AnnotationRef>, adding: Boolean = false) {
        viewer.call { handle.select(refs, adding) }
    }

    /**
     * Every annotation, or every one on [page]. When there is none to select, the selection stays
     * as it was; a page the document doesn't have clears it.
     */
    public suspend fun selectAll(page: PageRef? = null) {
        viewer.call { handle.selectAll(page) }
    }

    /** Every annotation in a page-space [rect]. When there is none, the selection stays as it was. */
    public suspend fun select(rect: Rect, page: PageRef) {
        viewer.call { handle.selectInRect(page, rect) }
    }

    /**
     * Selects nothing.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clear() {
        viewer.call { handle.clear() }
    }

    /**
     * The refs of the selected annotations; empty when nothing is selected.
     * [AnnotationCapability.selected] gives the annotations themselves.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun refs(): List<AnnotationRef> = viewer.call { handle.refs() }

    /**
     * What a style panel for the selection shows: the properties the selected annotations can edit,
     * their shared values, and which ones differ between them.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun props(): AnnotationSelectionProps = viewer.call { handle.props() }

    /**
     * [patchJson] is the engine's field bag; each member takes the fields its
     * kind has. A change that started lands even when the caller is
     * cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun update(patchJson: String): AnnotationBatchResult =
        viewer.callCancellable { token -> handle.update(patchJson, token) }

    /**
     * Changes every selected annotation with a typed patch. Each member takes
     * the fields its kind has, as with the JSON form, and a change that
     * started lands even when the caller is cancelled.
     */
    public suspend fun update(patch: AnnotationPatch): AnnotationBatchResult = update(patch.json())

    /**
     * A delete that started lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun delete(): AnnotationBatchResult = viewer.callCancellable { token -> handle.delete(token) }

    /**
     * Sets, or with `null` clears, the selected annotations' links, as each
     * one's authority allows. A change that started lands even when the
     * caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun updateLink(target: PdfLinkTarget?): AnnotationBatchResult =
        viewer.callCancellable { token -> handle.updateLink(target, token) }

    /**
     * A rotation that started lands even when the caller is cancelled (see
     * the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun rotate(degrees: Double) {
        viewer.callCancellable { token -> handle.rotateBy(degrees, token) }
    }

    /**
     * Turns the selected annotations upright again, kept on their pages as [rotate] keeps them. An
     * annotation whose kind doesn't turn keeps its turn.
     *
     * A turn that started lands even when the caller is cancelled.
     *
     * @throws PdfException with the engine's refusal of the change, such as
     *   [PdfException.Code.PERMISSION_DENIED], or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun resetRotation() {
        viewer.callCancellable { token -> handle.resetRotation(token) }
    }

    /** Turns [format] on or off across the selected free text. */
    public suspend fun toggle(format: AnnotationTextFormat) {
        viewer.callCancellable { token -> handle.toggleTextFormat(format, token) }
    }

    /**
     * Groups the selected annotations, so they select and move as one.
     *
     * The first in drawing order becomes the group's primary, and every other one is written as a
     * member: a reply of type group to it. It does nothing when fewer than two are selected, when
     * they're on different pages, or when one is a form widget the form plugin lends.
     *
     * @throws PdfException with the engine's refusal of the change, such as
     *   [PdfException.Code.PERMISSION_DENIED], or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun group() {
        viewer.callCancellable { token -> handle.group(token) }
    }

    /**
     * Breaks up the groups the selection touches: each member's group link is removed, so every
     * annotation stands alone again.
     *
     * @throws PdfException with the engine's refusal of the change, such as
     *   [PdfException.Code.PERMISSION_DENIED], or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun ungroup() {
        viewer.callCancellable { token -> handle.ungroup(token) }
    }

    /**
     * Whether [group] would make a group: at least two annotations are selected, all on one page,
     * none of them a lent form widget, the session may update each, and they aren't already exactly
     * one group.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canGroup(): Boolean = viewer.call { handle.canGroup() }

    /**
     * Whether [ungroup] has something to do: the selection touches a group, and the session may
     * update every member it would change.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canUngroup(): Boolean = viewer.call { handle.canUngroup() }

    /**
     * Copies the selection beside it and selects the copies, as one step to
     * undo. They land [offset] away, in page points (`x` to the right, `y`
     * down), or 10 points right and down (left or up where that keeps them on
     * the page) when it is left out. A selected group is copied as a group of
     * its own. Nothing selected copies nothing. Throws `invalid-input` for an
     * offset that is NaN or an infinity.
     *
     * A copy that started lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun duplicate(offset: Point? = null): AnnotationDuplicateResult =
        viewer.callCancellable { token -> handle.duplicate(offset, token) }

    /**
     * Whether the selection can be copied: something is selected, the session
     * may create annotations, and nothing selected is locked.
     */
    public suspend fun canDuplicate(): Boolean = viewer.call { handle.canDuplicate() }
}

/** The authoring tools of one document: from [AnnotationCapability.tools]. */
public class AnnotationToolsCapability internal constructor(
    private val handle: AnnotationToolsHandle,
    internal val viewer: PdfViewer,
) {
    /** Activate one through [InteractionCapability.activateTool]. */
    public suspend fun tools(): List<AnnotationTool> = viewer.call { handle.tools() }

    /**
     * One tool, or `null` when no tool has that id.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun tool(id: ToolId): AnnotationTool? = viewer.call { handle.tool(id.value) }

    /** The engine's field bag a new annotation from this tool starts with, as JSON. */
    public suspend fun defaults(tool: ToolId): String = viewer.call { handle.defaults(tool.value) }

    /**
     * The tool's defaults as the patch of its subtype, read by that patch's
     * companion: `defaults(ToolId.INK, InkAnnotationPatch)`. What
     * [updateDefaults] wrote, read back typed.
     *
     * A default the tool doesn't set is left out of the patch (`null` or
     * [Nullable.Unchanged]), and one set to nothing is [Nullable.Clear]: the
     * engine leaves the first out of its JSON and writes `null` for the
     * second. A default the patch has no member for is left unread; the JSON
     * overload has every one. `common.nm` is the name the defaults hold,
     * which only the JSON overload can put there.
     *
     * Throws `invalid-input` when the defaults don't read as the patch: a
     * member of the patch holds a value of another shape, as it can after the
     * JSON overload stored one. Asking for another subtype's patch reads only
     * the members the two subtypes share, and throws only when a shared key
     * holds a value of another shape.
     */
    public suspend fun <P : AnnotationPatch> defaults(tool: ToolId, type: AnnotationPatch.Reader<P>): P {
        val json = defaults(tool)
        // Performance: the engine writes the defaults as a JSON string and
        // this parses it again on every call; nothing is kept between calls.
        // A style panel that reads a tool's defaults on every recomposition
        // keeps the typed value and reads it again when the defaults change.
        return try {
            type.fromJson(json)
        } catch (e: PdfException) {
            throw PdfException(
                PdfException.Code.INVALID_INPUT,
                "the defaults of ${tool.value} don't read as this patch: ${e.detail}",
                "DecodingError",
                e,
            )
        }
    }

    /**
     * Merges [changesJson], a field bag, over the tool's defaults, which every
     * annotation the tool creates starts from. A create keeps only the
     * defaults its subtype declares, and drops the rest without a word. A
     * `reply` or `groupId` stored here is the default for an annotation
     * created with this tool. A create without `tool` takes no defaults.
     */
    public suspend fun updateDefaults(changesJson: String, tool: ToolId) {
        viewer.call { handle.updateDefaults(tool.value, changesJson) }
    }

    /**
     * Merges [changes] over the tool's defaults, which every annotation the
     * tool creates starts from. Pass the patch of the tool's subtype
     * ([InkAnnotationPatch] for [ToolId.INK]); a create keeps only the
     * defaults its subtype declares, and drops the rest without a word.
     *
     * The patch's `common` is stored too. A `reply` or `groupId` set there is
     * the default for an annotation created with this tool: it becomes a reply
     * to that annotation or a member of that group unless its draft sets its
     * own value. A create without `tool` takes no defaults.
     */
    public suspend fun updateDefaults(changes: AnnotationPatch, tool: ToolId) {
        updateDefaults(changes.json(), tool)
    }

    /**
     * Adds a tool, or changes the one whose id is taken, from its JSON: an entry of the
     * annotation settings' `tools` list. Members the entry leaves out keep the tool's value.
     * The tool's registered defaults replace what [updateDefaults] set for them, on registering and
     * again on unregistering.
     *
     * [Registration.unregister] takes the registration back: a tool it added goes away, a tool
     * it changed returns to what it was. Registrations of one tool stack: removing the newest
     * restores the one before it, and removing them in any order ends with the tool as it was
     * before the first. Dropping the result keeps the registration.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when [toolJson] isn't JSON, and
     *   [PdfException.Code.OPERATION_FAILED] when it extends an unknown tool or sets a default its
     *   kind doesn't have.
     */
    public suspend fun register(toolJson: String): Registration =
        Registration(viewer.call { handle.register(toolJson) })

    /**
     * How an ink tool joins strokes and whether it straightens them, as [setInkBehavior] last
     * set it or the tool started out: `ink` joins strokes drawn within 800 ms and doesn't
     * straighten, `ink-highlight` joins within 800 ms and straightens a nearly straight stroke.
     * `null` for a tool without ink behavior, or no tool by that id.
     */
    public suspend fun inkBehavior(tool: ToolId): InkToolBehavior? =
        viewer.call { handle.inkSettings(tool.value) }?.let(InkToolBehavior::fromJson)

    /**
     * Sets how the ink tool [tool] joins strokes and whether it straightens them. The tool's
     * other members stay, but its registered defaults replace what [updateDefaults] set, here and
     * on unregistering. Each tool is set on its own: `ink-highlight` started as a copy of
     * `ink`, so changing `ink` leaves it alone.
     *
     * This registers the change through [register]. [Registration.unregister] restores the
     * behavior the tool had before this call, and a second call stacks on the first. A stroke
     * already waiting to join keeps the window it started with.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when the join window is
     *   negative.
     */
    public suspend fun setInkBehavior(behavior: InkToolBehavior, tool: ToolId): Registration {
        val alreadyStraightens = inkBehavior(tool)?.straightens == true
        return register(behavior.registrationJson(tool, alreadyStraightens))
    }

    /** What the tool's style panel shows. */
    public suspend fun properties(tool: ToolId): AnnotationSelectionProps = viewer.call { handle.properties(tool.value) }
}

/**
 * Creation drafts, text editing, markup, stamps and placement for one
 * document: from [AnnotationCapability.drafts].
 */
public class AnnotationDraftsCapability internal constructor(
    private val handle: AnnotationDraftsHandle,
    internal val viewer: PdfViewer,
) {
    /** The polygon or polyline being drawn. */
    public suspend fun creationDraft(): AnnotationCreationDraft? = viewer.call { handle.creationDraft() }

    /**
     * Commits the polygon or polyline being drawn. Returns the new
     * annotation, or `null` when it made none. A polygon with fewer than three corners, or a
     * polyline with fewer than two, is dropped. A commit that started lands even when the caller is
     * cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun finishCreationDraft(): AnnotationRef? = viewer.callCancellable { token -> handle.finishCreationDraft(token) }

    /**
     * Makes the ink drawing that waits for its next stroke an annotation now, instead of after the
     * tool's pause. A stroke still being drawn is left alone, and with no drawing waiting this does
     * nothing.
     *
     * It returns once the annotation is shown, before the engine confirms it; the confirmed
     * annotation arrives as an [AnnotationEventCreated] on [AnnotationCapability.observeEvents].
     *
     * @throws PdfException with the annotation plugin's error, passed through unchanged, when it
     *   can't commit the drawing, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed. The engine's later verdict on the annotation isn't thrown here.
     */
    public suspend fun finishInkDraft() {
        viewer.call { handle.finishInkDraft() }
    }

    /**
     * A shape made click by click waits for its next click: a polygon or
     * polyline corner, a callout knee or box, a distance line placement. That
     * click is the shape's, also where it lands on an existing annotation.
     */
    public suspend fun hasCreationAwaitingClick(): Boolean = viewer.call { handle.hasCreationAwaitingClick() }

    /** Drops every gesture in progress: drafts, ghosts, placement previews. */
    public suspend fun cancel() {
        viewer.call { handle.cancel() }
    }

    /**
     * What to draw over [page]'s bitmap for the annotations being made on it: a stroke being
     * drawn, a markup or placement preview. Empty when nothing is in progress. Read it again on
     * each [observeOverlayChanges] value.
     *
     * @param view the zoom and rotation the page is shown at.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun overlayItems(page: PageRef, view: AnnotationViewEnv): List<AnnotationOverlayItem> =
        viewer.call { handle.overlayItems(page, view) }

    /**
     * One value after every change that can move what [overlayItems] gives: the pages where a
     * drawing became an annotation in that change, often none. Keep drawing a committed drawing
     * until its page's bitmap shows the annotation; a cancelled drawing commits nothing. Completes
     * when the document closes (at once if it already has) or the viewer is destroyed. Each
     * collection is a new subscription.
     */
    public fun observeOverlayChanges(): Flow<List<PageRef>> = viewer.registry.stream { channel ->
        handle.subscribeOverlay(
            object : AnnotationOverlayListener {
                override fun onChanged(committed: List<PageRef>) {
                    channel.trySend(committed)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }

    /**
     * Starts typing into an annotation's text, and selects it. An annotation whose text a person
     * can't edit (locked contents, read-only, hidden) is left as it is.
     *
     * What's typed goes through [draftContents] and is saved at [endTextEdit].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun beginTextEdit(ref: AnnotationRef) {
        viewer.call { handle.beginTextEdit(ref) }
    }

    /**
     * Starts editing the free text under a page-space point. [scale],
     * [rotation] and [zoom] describe the view the point came from. `false`
     * when no free text is there.
     */
    public suspend fun beginTextEdit(
        point: Point,
        page: PageRef,
        scale: Double? = null,
        rotation: Double? = null,
        zoom: Double? = null,
    ): Boolean = viewer.call { handle.beginTextEditAt(page, point, scale, rotation, zoom) }

    /**
     * Sends what was typed and stops editing. Text sent before the caller was
     * cancelled lands (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun endTextEdit() {
        viewer.callCancellable { token -> handle.endTextEdit(token) }
    }

    /**
     * The annotation being typed into, or `null` when no text is being edited.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun editingRef(): AnnotationRef? = viewer.call { handle.editingRef() }

    /** Keystroke-level text, sent once typing pauses or at [endTextEdit]. */
    public suspend fun draftContents(text: String, ref: AnnotationRef) {
        viewer.call { handle.draftContents(ref, text) }
    }

    /**
     * [range] is in UTF-16 code units, as a `String` index is: `2 until 5`
     * selects three. `null` clears it. A bound below zero, or a reversed
     * range, throws `invalid-input`.
     */
    public suspend fun setTextSelection(range: IntRange?, ref: AnnotationRef) {
        val start = range?.first?.toWireUInt("text selection start")
        val end = range?.let { (it.last.toLong() + 1).toWireUInt("text selection end") }
        if (range != null && range.last < range.first - 1) {
            throw PdfException(PdfException.Code.INVALID_INPUT, "text selection $range is reversed", name = "RangeError")
        }
        viewer.call { handle.setTextSelection(ref, start, end) }
    }

    /**
     * Highlight, underline, squiggly or strikeout over text quads
     * ([quadsJson], the engine's `Quad[]`). [preset] picks a tool's defaults
     * other than the subtype's own. The new annotation arrives on
     * [AnnotationCapability.observeEvents].
     */
    public suspend fun createMarkup(subtype: AnnotationSubtype, quadsJson: String, page: PageRef, preset: ToolId? = null) {
        viewer.call { handle.createMarkup(page, subtype.value, quadsJson, preset?.value) }
    }

    /** An insert caret at the end of a run of text. */
    public suspend fun createCaret(anchor: AnnotationTextEndAnchor, page: PageRef) {
        viewer.call { handle.createCaret(page, anchor) }
    }

    /** A strikeout over [quadsJson] paired with an insert caret at [anchor]. */
    public suspend fun createReplaceText(quadsJson: String, anchor: AnnotationTextEndAnchor, page: PageRef, preset: ToolId? = null) {
        viewer.call { handle.createReplaceText(page, quadsJson, anchor, preset?.value) }
    }

    /**
     * Shows the markup a text selection would make, before anything is created: a highlight,
     * underline, squiggly or strikeout over each page's quads, in the tool's style. A new call
     * replaces the preview; [clearMarkupPreview] removes it.
     *
     * @param subtype the markup to preview.
     * @param pages the text quads, page by page.
     * @param preset a tool whose defaults style the preview, other than the subtype's own; `null`
     *   for the subtype's.
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when a page's `quadsJson` isn't
     *   JSON, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is
     *   destroyed.
     */
    public suspend fun previewMarkup(subtype: AnnotationSubtype, pages: List<AnnotationPageQuads>, preset: ToolId? = null) {
        viewer.call { handle.previewMarkup(subtype.value, pages, preset?.value) }
    }

    /**
     * Removes the preview [previewMarkup] shows. Without one, nothing changes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clearMarkupPreview() {
        viewer.call { handle.clearMarkupPreview() }
    }

    /**
     * Marks the current text selection (needs `ViewerConfig.selection`) with
     * a markup tool, one annotation per page. Empty when nothing is selected. A selected page whose
     * text isn't loaded is skipped: call [SelectionCapability.ensureLoaded] for it first.
     * [clear] drops the text selection afterwards; leaving it out is `true`,
     * as in the engine (`AnnotationDraftsHandle::create_from_selection` in
     * `crates/plugins/annotation/src/ffi/drafts.rs`).
     *
     * Marks that started land even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     * @sample com.embedpdf.samples.highlightTheSelection
     */
    public suspend fun createFromSelection(tool: ToolId, clear: Boolean = true): List<AnnotationRef> =
        viewer.callCancellable { token -> handle.createFromSelection(tool.value, clear, token) }

    /**
     * Arms a stamp: each tap on an empty spot of a page places it, until [disarmStamp]. A tap on an
     * annotation selects that.
     */
    public suspend fun armStamp(source: AnnotationStampSource, targetWidth: Double? = null) {
        viewer.callCancellable { token -> handle.armStamp(source, targetWidth, token) }
    }

    /**
     * Drops the stamp [armStamp] armed, so the next click places nothing. If the stamp tool is
     * still active, the tool that was active before the arm comes back (or the default tool, when
     * that one is gone). With nothing armed, this does nothing.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] from the interaction plugin when the
     *   tool from before the arm is gone and no default tool is registered, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun disarmStamp() {
        viewer.call { handle.disarmStamp() }
    }

    /**
     * Whether a stamp is armed and waits for the click that places it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun hasArmedStamp(): Boolean = viewer.call { handle.hasArmedStamp() }

    /**
     * Places a stamp centred on a point, without arming. A stamp that started
     * lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun placeStamp(
        source: AnnotationStampSource,
        placement: AnnotationStampPlacement,
        targetWidth: Double? = null,
    ): AnnotationRef = viewer.callCancellable { token -> handle.placeStamp(source, placement, targetWidth, token) }

    /**
     * `false` when no stamp is armed. The new annotation arrives on
     * [AnnotationCapability.observeEvents].
     */
    public suspend fun placeArmedStamp(point: Point, page: PageRef, displayRotation: Double? = null): Boolean =
        viewer.call { handle.placeArmedStamp(page, point, displayRotation) }

    /**
     * Asks the file picker for the active tool's file and places it at
     * [point]. `false` when the active tool takes no picked file or no picker
     * is installed.
     */
    public suspend fun requestStamp(point: Point, page: PageRef, displayRotation: Double? = null): Boolean =
        viewer.call { handle.requestStampAt(page, point, displayRotation) }

    /**
     * Shows, under the pointer, a faint copy of what a click with a tool would place: a note's
     * icon, a click-created shape. An armed stamp shows nothing. A tool that doesn't place on click, or a page the
     * viewer can't size, shows nothing. [clearGhost] removes it.
     *
     * @param tool the tool whose ghost to show. An unknown tool clears any ghost instead.
     * @param point the pointer, in page space (points from the top-left, y down).
     * @param page the page under the pointer.
     * @param displayRotation the page's total display rotation in degrees, so an upright tool's
     *   ghost stands upright on a turned page; `null` is an unturned page.
     * @param zoom the view's zoom, for a ghost that keeps its size on screen; `null` is 1.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun hoverGhost(tool: ToolId, point: Point, page: PageRef, displayRotation: Double? = null, zoom: Double? = null) {
        viewer.call { handle.hoverGhostAt(tool.value, page, point, displayRotation, zoom) }
    }

    /**
     * Removes the ghost [hoverGhost] shows, as when the pointer leaves the page.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clearGhost() {
        viewer.call { handle.clearGhost() }
    }

    /**
     * A sibling's drag-to-place gesture with one of this plugin's tools.
     * [displayRotation] is the page's total display rotation in degrees, so
     * an upright tool previews on a turned page the box its commit will
     * place; `null` previews as on an unturned page.
     */
    public suspend fun previewPlacement(tool: ToolId, from: Point, to: Point, page: PageRef, displayRotation: Double? = null) {
        viewer.call { handle.previewPlacement(tool.value, page, from, to, displayRotation) }
    }

    /**
     * Removes the box [previewPlacement] shows, as when the drag ends or is cancelled.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clearPlacementPreview() {
        viewer.call { handle.clearPlacementPreview() }
    }

    /**
     * Click-places with the active tool (a note, a stamp). `false` when the
     * tool places nothing on click.
     */
    public suspend fun place(point: Point, page: PageRef, displayRotation: Double? = null, zoom: Double? = null): Boolean =
        viewer.call { handle.placeAt(page, point, displayRotation, zoom) }

    /**
     * A file attachment annotation at [point], embedding [file]. Build the file
     * from bytes with its constructor, or from a document the user picked
     * with `AnnotationAttachmentFile(resolver, uri)`. An attachment that
     * started lands even when the caller is cancelled (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     */
    public suspend fun createAttachment(file: AnnotationAttachmentFile, point: Point, page: PageRef): AnnotationRef =
        viewer.callCancellable { token -> handle.createAttachment(page, point, file, token) }

    /** An attachment annotation's embedded bytes. */
    public suspend fun readAttachment(ref: AnnotationRef): ByteArray =
        viewer.callCancellable { token -> handle.readAttachment(ref, token) }
}

/**
 * Comment threads and annotation links of one document: from
 * [AnnotationCapability.threads].
 *
 * Each change that started lands even when the caller is cancelled, and the
 * caller then sees its cancellation rather than the result (see the
 * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
 */
public class AnnotationThreadsCapability internal constructor(
    private val handle: AnnotationThreadsHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Every comment thread in the document, in reading order: by page, then from the top of the
     * page.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun threads(): List<AnnotationCommentThread> = viewer.call { handle.threads() }

    /** The thread any member of it belongs to. */
    public suspend fun thread(ref: AnnotationRef): AnnotationCommentThread? = viewer.call { handle.thread(ref) }

    /**
     * Adds a reply to the thread [ref] is in: a note annotation with the comment icon, placed at
     * the top-left corner of the thread's root.
     *
     * @param ref any member of the thread.
     * @param text the reply's plain text.
     * @return the reply's ref, once the engine has confirmed it.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the session may not
     *   create annotations; [PdfException.Code.OPERATION_FAILED] when [ref] is in no thread or the
     *   engine made no reply; the engine's refusal of the create; or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun reply(ref: AnnotationRef, text: String): AnnotationRef =
        viewer.callCancellable { token -> handle.reply(ref, text, token) }

    /**
     * Replaces a comment's text with plain [text].
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] for a measurement, whose text is
     *   worked out from its points; [PdfException.Code.NOT_FOUND] when the document has no such
     *   annotation; the engine's refusal of the update, such as
     *   [PdfException.Code.PERMISSION_DENIED]; or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun setText(text: String, ref: AnnotationRef) {
        viewer.callCancellable { token -> handle.setText(ref, text, token) }
    }

    /**
     * Sets your review status on the thread [ref] is in.
     *
     * The status is a hidden note that answers your previous status when you set one before, and
     * the root otherwise. The thread's `status` is the latest anyone set.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the session may not
     *   create annotations; [PdfException.Code.OPERATION_FAILED] when [ref] is in no thread; the
     *   engine's refusal of the create; or [PdfException.Code.INSTANCE_CLOSED] after the document
     *   closes or the viewer is destroyed.
     */
    public suspend fun setStatus(status: AnnotationThreadStatus, ref: AnnotationRef) {
        viewer.callCancellable { token -> handle.setStatus(ref, status, token) }
    }

    /**
     * Marks or unmarks the thread [ref] is in, as a personal check mark. It's written as a hidden
     * note in the `marked` state model, answering the root.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the session may not
     *   create annotations; [PdfException.Code.OPERATION_FAILED] when [ref] is in no thread; the
     *   engine's refusal of the create; or [PdfException.Code.INSTANCE_CLOSED] after the document
     *   closes or the viewer is destroyed.
     */
    public suspend fun setMarked(marked: Boolean, ref: AnnotationRef) {
        viewer.callCancellable { token -> handle.setMarked(ref, marked, token) }
    }

    /**
     * Deletes one comment with its own replies and what else goes with it. Passing the thread's
     * root deletes the whole thread.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] when the document has no such
     *   annotation; the engine's refusal, such as [PdfException.Code.PERMISSION_DENIED]; or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun delete(ref: AnnotationRef) {
        viewer.callCancellable { token -> handle.delete(ref, token) }
    }

    /**
     * Deletes the whole thread [ref] is in, all or nothing.
     *
     * When something would block the delete (a locked member, or one the session may not delete),
     * nothing is deleted and the result names the blockers in `failed` instead of throwing. An
     * engine refusal comes back the same way, against the root.
     *
     * @return every member in `deleted`, or the reasons in `failed`.
     * @throws PdfException with [PdfException.Code.OPERATION_FAILED] when [ref] is in no thread, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun deleteThread(ref: AnnotationRef): AnnotationThreadDeleteResult =
        viewer.callCancellable { token -> handle.deleteThread(ref, token) }

    /**
     * What this session may do to a comment now, for enabling a thread's buttons. Replying and
     * setting a status need the right to create annotations; editing the text needs the comment's
     * contents unlocked, and isn't allowed for a measurement.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun permissions(ref: AnnotationRef): AnnotationCommentPermissions = viewer.call { handle.permissions(ref) }

    /**
     * The link attached to an annotation (a shape that acts as a link), as the
     * engine's `LinkTarget` JSON.
     */
    public suspend fun link(ref: AnnotationRef): String? = viewer.call { handle.link(ref) }

    /**
     * The link attached to an annotation, or `null` when it has none. Throws
     * `operation-failed` for a target [AnnotationLinkTarget] can't hold
     * (another file, a launch, a script); read those with [link].
     */
    public suspend fun linkTarget(ref: AnnotationRef): AnnotationLinkTarget? = link(ref)?.let(AnnotationLinkTarget::fromJson)

    /** [targetJson] is the engine's `LinkTarget`. */
    public suspend fun setLink(targetJson: String, ref: AnnotationRef) {
        viewer.callCancellable { token -> handle.setLink(ref, targetJson, token) }
    }

    /**
     * Makes an annotation act as a link to [target], as a shape drawn over something to click does.
     *
     * The link is written as link annotations grouped with [ref] that cover its shape; setting a
     * new target retargets them. It does nothing for a `link` annotation itself or for a ref the
     * document doesn't have.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] when [target] holds a number JSON
     *   can't (NaN or an infinity); the engine's refusal of the change, such as
     *   [PdfException.Code.PERMISSION_DENIED]; or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun setLink(target: AnnotationLinkTarget, ref: AnnotationRef) {
        setLink(target.json(), ref)
    }

    /**
     * Removes the link attached to an annotation, deleting the link annotations that carried it.
     * With no link attached, nothing changes.
     *
     * @throws PdfException with the engine's refusal of the change, such as
     *   [PdfException.Code.PERMISSION_DENIED], or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun clearLink(ref: AnnotationRef) {
        viewer.callCancellable { token -> handle.clearLink(ref, token) }
    }
}

/**
 * The annotation capability for [document]. Throws `unsupported` when the
 * viewer was built without the annotation plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.annotations(document: DocumentInfo): AnnotationCapability =
    AnnotationCapability(call { host.annotation(document.id) }, this)
