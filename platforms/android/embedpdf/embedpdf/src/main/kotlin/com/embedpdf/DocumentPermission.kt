package com.embedpdf

/**
 * A permission [PdfViewer.allows] asks the document's scope about. [value] is
 * the wire string.
 *
 * The set is open, so this is a value class rather than an enum: the constants
 * are the engine's document capabilities (`doc.*`) and `annotations:create`, a
 * plugin's own permission is `DocumentPermission("protected-display.view")`,
 * and a newer engine can add permissions without breaking a caller's `when`.
 *
 * @property value the wire string, such as `doc.download`. Any string is
 *   accepted.
 * @sample com.embedpdf.samples.checkPermissions
 */
@JvmInline
public value class DocumentPermission(public val value: String) {
    /** The wire string. */
    override fun toString(): String = value

    /** The engine's named permissions. */
    public companion object {
        /** `doc.open`: open the document and list its pages. */
        public val OPEN: DocumentPermission = DocumentPermission("doc.open")
        /** `doc.render`: render pages as images. It includes [RENDER_THUMBNAIL]. */
        public val RENDER: DocumentPermission = DocumentPermission("doc.render")

        /** The thumbnail pictures only; [RENDER] implies it. */
        public val RENDER_THUMBNAIL: DocumentPermission = DocumentPermission("doc.render.thumbnail")
        /** `doc.text.select`: where the text is, for selecting it and for the text layout. */
        public val TEXT_SELECT: DocumentPermission = DocumentPermission("doc.text.select")
        /** `doc.text.copy`: the text itself, for reading, copying and search snippets. */
        public val TEXT_COPY: DocumentPermission = DocumentPermission("doc.text.copy")
        /** `doc.text.search`: search, with where each match is. Snippets also need [TEXT_COPY]. */
        public val TEXT_SEARCH: DocumentPermission = DocumentPermission("doc.text.search")
        /** `doc.content.copy`: taking part of a page as an image. */
        public val CONTENT_COPY: DocumentPermission = DocumentPermission("doc.content.copy")
        /**
         * `doc.download`: the file's bytes, through [PdfViewer.save] and
         * [PdfViewer.saveLayer], and attached files, stamp drawings, signed
         * revisions, exported annotations and extracted pages.
         */
        public val DOWNLOAD: DocumentPermission = DocumentPermission("doc.download")
        /**
         * `doc.download.flattened`: a flattened copy of pages, such as a page
         * extract with flattening or the PDF copy a print sends, but not the
         * file through [PdfViewer.save]. The copy draws in annotations only
         * where the scope also grants [ANNOTATE_READ], and form fields only
         * with [FORMS_READ].
         */
        public val DOWNLOAD_FLATTENED: DocumentPermission = DocumentPermission("doc.download.flattened")
        /** `doc.print`: print pictures of the pages at 150 DPI. */
        public val PRINT: DocumentPermission = DocumentPermission("doc.print")
        /**
         * `doc.print.high`: print at full quality, 300 DPI. With [DOWNLOAD] or
         * [DOWNLOAD_FLATTENED] too, and a printer that takes PDF, it prints the
         * PDF copy instead of pictures.
         */
        public val PRINT_HIGH: DocumentPermission = DocumentPermission("doc.print.high")
        /** `doc.pages.modify`: change page content, such as flattening, and redacting with [REDACT]. */
        public val PAGES_MODIFY: DocumentPermission = DocumentPermission("doc.pages.modify")
        /** `doc.pages.assemble`: rotate, move, delete, insert and name pages. */
        public val PAGES_ASSEMBLE: DocumentPermission = DocumentPermission("doc.pages.assemble")
        /** `doc.forms.read`: see form fields and their values. */
        public val FORMS_READ: DocumentPermission = DocumentPermission("doc.forms.read")
        /** `doc.forms.fill`: fill in form fields. It includes [FORMS_READ]. */
        public val FORMS_FILL: DocumentPermission = DocumentPermission("doc.forms.fill")
        /** `doc.forms.modify`: create, change and delete form fields. It includes [FORMS_FILL] and [FORMS_READ]. */
        public val FORMS_MODIFY: DocumentPermission = DocumentPermission("doc.forms.modify")
        /**
         * `doc.forms.import`: import form fields with who created them, and
         * when. Only a scope that names it, or `*`, grants it.
         */
        public val FORMS_IMPORT: DocumentPermission = DocumentPermission("doc.forms.import")
        /**
         * `doc.forms.script`: write scripts, submit buttons and links into form
         * fields. It guards writing them, never running them. Only a scope that
         * names it, or `*`, grants it.
         */
        public val FORMS_SCRIPT: DocumentPermission = DocumentPermission("doc.forms.script")
        /**
         * `doc.forms.submit`: deliver a form submission to the document's home.
         * Only a scope that names it, or `*`, grants it.
         */
        public val FORMS_SUBMIT: DocumentPermission = DocumentPermission("doc.forms.submit")
        /** `doc.annotate.read`: see annotations. */
        public val ANNOTATE_READ: DocumentPermission = DocumentPermission("doc.annotate.read")
        /** `doc.annotate.modify`: create, change and delete any annotation. It includes [ANNOTATE_READ]. */
        public val ANNOTATE_MODIFY: DocumentPermission = DocumentPermission("doc.annotate.modify")
        /**
         * `doc.annotate.import`: import annotations with their original authors
         * and dates. Only a scope that names it, or `*`, grants it.
         */
        public val ANNOTATE_IMPORT: DocumentPermission = DocumentPermission("doc.annotate.import")
        /** `doc.metadata.modify`: change the title, author and other metadata. */
        public val METADATA_MODIFY: DocumentPermission = DocumentPermission("doc.metadata.modify")
        /** `doc.attachments.modify`: add and remove attached files. */
        public val ATTACHMENTS_MODIFY: DocumentPermission = DocumentPermission("doc.attachments.modify")
        /** `doc.outline.modify`: add, change, move and delete outline items (bookmarks). */
        public val OUTLINE_MODIFY: DocumentPermission = DocumentPermission("doc.outline.modify")
        /** `doc.redact`: apply redactions. */
        public val REDACT: DocumentPermission = DocumentPermission("doc.redact")
        /** `doc.sign`: sign the document. */
        public val SIGN: DocumentPermission = DocumentPermission("doc.sign")
        /**
         * `doc.sign.certify`: sign as the certifying signature. Only a scope
         * that names it, or `*`, grants it.
         */
        public val SIGN_CERTIFY: DocumentPermission = DocumentPermission("doc.sign.certify")

        /**
         * `annotations:create`: whether this caller may create annotations of
         * their own. A question only: a scope entry needs a third part, such
         * as `annotations:create:self`.
         */
        public val ANNOTATIONS_CREATE: DocumentPermission = DocumentPermission("annotations:create")

        /**
         * The built-in permissions this type names, the `doc.*` ones in the
         * engine's order. Not every possible value: a plugin's own permission
         * is any string.
         */
        public val builtIn: List<DocumentPermission> = listOf(
            OPEN, RENDER, RENDER_THUMBNAIL, TEXT_SELECT, TEXT_COPY, TEXT_SEARCH, CONTENT_COPY, DOWNLOAD,
            DOWNLOAD_FLATTENED, PRINT, PRINT_HIGH, PAGES_MODIFY, PAGES_ASSEMBLE, FORMS_READ, FORMS_FILL,
            FORMS_MODIFY, FORMS_IMPORT, FORMS_SCRIPT, FORMS_SUBMIT, ANNOTATE_READ, ANNOTATE_MODIFY,
            ANNOTATE_IMPORT, METADATA_MODIFY, ATTACHMENTS_MODIFY, OUTLINE_MODIFY, REDACT, SIGN,
            SIGN_CERTIFY, ANNOTATIONS_CREATE,
        )
    }
}
