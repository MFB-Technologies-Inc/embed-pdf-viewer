package com.embedpdf

import kotlinx.serialization.Serializable

/**
 * An annotation's subtype, the PDF's own `/Subtype` as the engine spells it.
 * [value] is the wire string.
 *
 * The set is open, so this is a value class rather than an enum: the constants
 * are the engine's subtype catalog, but the annotation plugin takes any kind
 * name, and a newer engine can add subtypes without breaking a caller's
 * `when`. Any other subtype is `AnnotationSubtype("sound")`.
 *
 * @property value the wire string, such as `free-text`. Any string is accepted.
 */
@Serializable
@JvmInline
public value class AnnotationSubtype(public val value: String) {
    /** The wire string. */
    override fun toString(): String = value

    /** The engine's subtype catalog, and [builtIn], every one of them. */
    public companion object {
        /** `/Text`: a sticky note, an icon that opens a comment. */
        public val TEXT: AnnotationSubtype = AnnotationSubtype("text")
        /** `/Link`: a clickable area that goes to a destination or a URI. */
        public val LINK: AnnotationSubtype = AnnotationSubtype("link")
        /** `/FreeText`: text drawn on the page, in a box or as a callout. */
        public val FREE_TEXT: AnnotationSubtype = AnnotationSubtype("free-text")
        /** `/Line`: a straight line between two points, with optional line endings. */
        public val LINE: AnnotationSubtype = AnnotationSubtype("line")
        /** `/Square`: a rectangle, which needn't be square. */
        public val SQUARE: AnnotationSubtype = AnnotationSubtype("square")
        /** `/Circle`: an ellipse inscribed in its rectangle. */
        public val CIRCLE: AnnotationSubtype = AnnotationSubtype("circle")
        /** `/Polygon`: a closed shape through its vertices. */
        public val POLYGON: AnnotationSubtype = AnnotationSubtype("polygon")
        /** `/PolyLine`: an open path through its vertices. */
        public val POLYLINE: AnnotationSubtype = AnnotationSubtype("polyline")
        /** `/Highlight`: text markup that tints the text behind it. */
        public val HIGHLIGHT: AnnotationSubtype = AnnotationSubtype("highlight")
        /** `/Underline`: text markup drawn under the text. */
        public val UNDERLINE: AnnotationSubtype = AnnotationSubtype("underline")
        /** `/Squiggly`: text markup drawn as a wavy line under the text. */
        public val SQUIGGLY: AnnotationSubtype = AnnotationSubtype("squiggly")
        /** `/StrikeOut`: text markup drawn through the text. */
        public val STRIKEOUT: AnnotationSubtype = AnnotationSubtype("strikeout")
        /** `/Stamp`: a picture or a drawing placed on the page. */
        public val STAMP: AnnotationSubtype = AnnotationSubtype("stamp")
        /** `/Caret`: a mark where text should be inserted. */
        public val CARET: AnnotationSubtype = AnnotationSubtype("caret")
        /** `/Ink`: freehand strokes. */
        public val INK: AnnotationSubtype = AnnotationSubtype("ink")
        /** `/Popup`: the window that shows another annotation's comment. */
        public val POPUP: AnnotationSubtype = AnnotationSubtype("popup")
        /** `/FileAttachment`: an icon that carries an embedded file. */
        public val FILE_ATTACHMENT: AnnotationSubtype = AnnotationSubtype("file-attachment")
        /** `/Redact`: an area marked for redaction, not yet applied. */
        public val REDACT: AnnotationSubtype = AnnotationSubtype("redact")
        /** `/Widget`: a form field's appearance on the page. */
        public val WIDGET: AnnotationSubtype = AnnotationSubtype("widget")

        /** An annotation whose PDF subtype the engine has no reader for. */
        public val UNSUPPORTED: AnnotationSubtype = AnnotationSubtype("unsupported")

        /**
         * The built-in subtypes this type names, in the engine catalog's
         * order. Not every possible value: any string is valid.
         */
        public val builtIn: List<AnnotationSubtype> = listOf(
            TEXT, LINK, FREE_TEXT, LINE, SQUARE, CIRCLE, POLYGON, POLYLINE, HIGHLIGHT, UNDERLINE,
            SQUIGGLY, STRIKEOUT, STAMP, CARET, INK, POPUP, FILE_ATTACHMENT, REDACT, WIDGET, UNSUPPORTED,
        )
    }
}

/**
 * An annotation's `/IT` as a read reports it, in the engine's spelling.
 * [value] is the wire string.
 *
 * The set is open, so this is a value class rather than an enum: the constants
 * are the intents the engine names
 * (`crates/epdf-engine/src/features/annotation/intent.rs`), and a newer engine
 * can name more without breaking a caller's `when`. Each kind reads only its
 * own intents.
 *
 * @property value the wire string, such as `line-dimension`. Any string is accepted.
 */
@Serializable
@JvmInline
public value class AnnotationIntent(public val value: String) {
    /** The wire string. */
    override fun toString(): String = value

    /** The intents the engine names. */
    public companion object {
        /** An ink's: a freehand highlighter. */
        public val INK_HIGHLIGHT: AnnotationIntent = AnnotationIntent("ink-highlight")

        /** A strikeout's: text marked for deletion. */
        public val STRIKEOUT_TEXT_EDIT: AnnotationIntent = AnnotationIntent("strikeout-text-edit")

        /** A line's. */
        public val LINE_ARROW: AnnotationIntent = AnnotationIntent("line-arrow")

        /** A line's: a distance measurement. */
        public val LINE_DIMENSION: AnnotationIntent = AnnotationIntent("line-dimension")

        /** A polygon's. */
        public val POLYGON_CLOUD: AnnotationIntent = AnnotationIntent("polygon-cloud")

        /** A polygon's: an area measurement. */
        public val POLYGON_DIMENSION: AnnotationIntent = AnnotationIntent("polygon-dimension")

        /** A polyline's: a perimeter measurement. */
        public val POLYLINE_DIMENSION: AnnotationIntent = AnnotationIntent("polyline-dimension")

        /** A free text's: a text box. */
        public val FREE_TEXT: AnnotationIntent = AnnotationIntent("free-text")

        /** A free text's: a text box with a leader line to what it calls out. */
        public val FREE_TEXT_CALLOUT: AnnotationIntent = AnnotationIntent("free-text-callout")

        /** A free text's: typewriter text. A read reports it; no draft writes it. */
        public val FREE_TEXT_TYPEWRITER: AnnotationIntent = AnnotationIntent("free-text-typewriter")

        /** A caret's: the caret of a replacement, paired with a strikeout. */
        public val REPLACE: AnnotationIntent = AnnotationIntent("replace")
    }
}

/** [uniffi.epdf_plugin_annotation.AnnotationTool.id] as a [ToolId]. */
public val AnnotationTool.toolId: ToolId get() = ToolId(id)
