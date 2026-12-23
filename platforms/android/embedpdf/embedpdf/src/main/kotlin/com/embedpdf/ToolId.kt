package com.embedpdf

import kotlinx.serialization.Serializable

/**
 * A tool's id in a document's interaction hub, which every plugin's tools
 * join: the annotation plugin's authoring tools, the form plugin's field
 * tools, and the hub's own. [value] is the wire string.
 *
 * The set is open, so this is a value class rather than an enum: the constants
 * are the built-in tools, and an app's own tool, registered through
 * [InteractionCapability.registerTool] or the annotation settings' tool table,
 * is `ToolId("laser")`. A tool a newer engine adds needs no new constant to
 * pass, and adding one breaks no caller's `when`.
 *
 * @property value The wire string, such as `"form-text"`. Any string is
 *   accepted.
 */
@Serializable
@JvmInline
public value class ToolId(public val value: String) {
    /** The wire string. */
    override fun toString(): String = value

    /** The built-in tools, and [builtIn], the list of them. */
    public companion object {
        // The hub's own.

        /**
         * `pointer`: selects text, edits annotations, fills forms and follows
         * links. The default tool.
         */
        public val POINTER: ToolId = ToolId("pointer")
        /**
         * `pan`: a drag scrolls, like a hand tool. It still edits annotations, fills
         * forms and follows links, but doesn't select text.
         */
        public val PAN: ToolId = ToolId("pan")
        /**
         * `zoom`: for zooming to a box. The Android readers draw no box, so a drag does
         * nothing by itself: drive it with [StageCapability.beginZoomDrag],
         * [StageCapability.moveZoomDrag] and [StageCapability.endZoomDrag].
         */
        public val ZOOM: ToolId = ToolId("zoom")

        // The render plugin's.
        /**
         * `snapshot`: a box dragged on a page, or a click for the whole page, takes
         * that part of the page as an image.
         */
        public val SNAPSHOT: ToolId = ToolId("snapshot")

        // The form plugin's.
        /**
         * `form-fill`: fill-only mode. Form fields are fillable, links still work,
         * and annotations can't be edited.
         */
        public val FORM_FILL: ToolId = ToolId("form-fill")
        /**
         * `form-edit`: form design mode's resting tool. Fields select, move and
         * resize like annotations instead of taking input.
         */
        public val FORM_EDIT: ToolId = ToolId("form-edit")
        /** Places a text field. */
        public val FORM_TEXT: ToolId = ToolId("form-text")
        /** Places a checkbox. */
        public val FORM_CHECKBOX: ToolId = ToolId("form-checkbox")
        /** Places a radio button. */
        public val FORM_RADIO: ToolId = ToolId("form-radio")
        /** Places a combo box: a drop-down list. */
        public val FORM_COMBOBOX: ToolId = ToolId("form-combobox")
        /** Places a list box. */
        public val FORM_LISTBOX: ToolId = ToolId("form-listbox")
        /**
         * Places a push button. Its caption is its text, and what it does is its
         * actions.
         */
        public val FORM_BUTTON: ToolId = ToolId("form-button")
        /**
         * Places a signature field: an empty box that signing draws the mark into
         * later.
         */
        public val FORM_SIGNATURE: ToolId = ToolId("form-signature")

        // The annotation plugin's.
        /** Draws a rectangle. A click places an 80 by 60 point one. */
        public val SQUARE: ToolId = ToolId("square")
        /** Draws an ellipse. A click places an 80 by 60 point one. */
        public val CIRCLE: ToolId = ToolId("circle")
        /** Draws a straight line. A click places an 80 point one. */
        public val LINE: ToolId = ToolId("line")
        /**
         * Draws a distance measurement: a dimension line with arrows at both ends
         * and the length as its caption.
         */
        public val DISTANCE: ToolId = ToolId("distance")
        /**
         * Draws the known length that calibrates a page's measurement scale. The
         * line is captured for the measurement plugin, not created as an annotation.
         */
        public val CALIBRATE: ToolId = ToolId("calibrate")
        /** Draws a closed polygon, one vertex per click. */
        public val POLYGON: ToolId = ToolId("polygon")
        /** Draws an open polyline, one vertex per click. */
        public val POLYLINE: ToolId = ToolId("polyline")
        /** Draws a perimeter measurement: a polyline captioned with its length. */
        public val PERIMETER: ToolId = ToolId("perimeter")
        /** Draws an area measurement: a polygon captioned with the area it encloses. */
        public val AREA: ToolId = ToolId("area")
        /**
         * Draws freehand. Strokes drawn within 800 ms of each other join one ink
         * annotation.
         */
        public val INK: ToolId = ToolId("ink")
        /**
         * Draws a freehand highlighter stroke, multiplied over the page, that
         * straightens a nearly straight stroke.
         */
        public val INK_HIGHLIGHT: ToolId = ToolId("ink-highlight")
        /**
         * Erases the part of an ink stroke it passes over, highlighter strokes
         * included. Its width is its `strokeWidth` default, in page points. One
         * gesture is one undo step.
         */
        public val INK_ERASER: ToolId = ToolId("ink-eraser")
        /** Places a text box. A click places a 180 by 40 point one. */
        public val FREE_TEXT: ToolId = ToolId("free-text")
        /** Draws a text box with a callout line that points at something. */
        public val FREE_TEXT_CALLOUT: ToolId = ToolId("free-text-callout")
        /** Highlights the text you select. */
        public val HIGHLIGHT: ToolId = ToolId("highlight")
        /**
         * Marks content for redaction: select text, or drag to mark an area. The
         * mark removes nothing until a redaction is applied.
         */
        public val REDACT: ToolId = ToolId("redact")
        /** Underlines the text you select. */
        public val UNDERLINE: ToolId = ToolId("underline")
        /** Strikes out the text you select. */
        public val STRIKEOUT: ToolId = ToolId("strikeout")
        /** Puts a squiggly underline under the text you select. */
        public val SQUIGGLY: ToolId = ToolId("squiggly")
        /** Marks where text should be inserted, with a caret at the selection. */
        public val INSERT_TEXT: ToolId = ToolId("insert-text")
        /**
         * Marks the selected text to be replaced: strikes it out and adds a caret
         * for the replacement.
         */
        public val REPLACE_TEXT: ToolId = ToolId("replace-text")
        /**
         * Places a stamp. Arming a stamp switches to this tool, and each click
         * places the armed stamp.
         */
        public val STAMP: ToolId = ToolId("stamp")
        /** Draws a link area. */
        public val LINK: ToolId = ToolId("link")
        /** Places a sticky note that doesn't scale or rotate with the page. */
        public val NOTE: ToolId = ToolId("note")
        /**
         * Places a file attachment, asking for the file. The icon doesn't scale or
         * rotate with the page.
         */
        public val ATTACHMENT: ToolId = ToolId("attachment")

        /**
         * The built-in tools this type names, not every possible id: any
         * string is valid, and an app or a plugin registers its own.
         */
        public val builtIn: List<ToolId> = listOf(
            POINTER, PAN, ZOOM, SNAPSHOT, FORM_FILL, FORM_EDIT, FORM_TEXT, FORM_CHECKBOX, FORM_RADIO,
            FORM_COMBOBOX, FORM_LISTBOX, FORM_BUTTON, FORM_SIGNATURE, SQUARE, CIRCLE, LINE, DISTANCE,
            CALIBRATE, POLYGON, POLYLINE, PERIMETER, AREA, INK, INK_HIGHLIGHT, INK_ERASER,
            FREE_TEXT, FREE_TEXT_CALLOUT, HIGHLIGHT, REDACT, UNDERLINE, STRIKEOUT, SQUIGGLY, INSERT_TEXT,
            REPLACE_TEXT, STAMP, LINK, NOTE, ATTACHMENT,
        )
    }
}

/** [uniffi.epdf_plugin_interaction.InteractionTool.id] as a [ToolId]. */
public val InteractionTool.toolId: ToolId get() = ToolId(id)
