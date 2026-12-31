/// A permission `PDFViewer.allows(_:in:)` asks the document's scope about.
/// `rawValue` is the wire string.
///
/// The set is open, so this is a struct rather than an enum: the constants
/// are the engine's document capabilities (`doc.*`) and `annotations:create`,
/// a plugin's own permission is a string literal
/// (`"protected-display.view"`), and a newer engine can add permissions
/// without breaking a caller's `switch`.
public struct DocumentPermission: RawRepresentable, Hashable, Sendable, Codable,
  ExpressibleByStringLiteral, CustomStringConvertible
{
  public let rawValue: String

  /// A permission from its wire string, such as `"doc.download"`. Any string is accepted.
  public init(rawValue: String) { self.rawValue = rawValue }

  /// A permission from its wire string, without the `rawValue:` label.
  public init(_ rawValue: String) { self.rawValue = rawValue }

  /// A permission written as a string literal: `"protected-display.view"`.
  public init(stringLiteral rawValue: String) { self.rawValue = rawValue }

  public var description: String { rawValue }

  /// `doc.open`: this viewer can open a document and list its pages without this grant.
  public static let open = DocumentPermission("doc.open")
  /// `doc.render`: render pages as images. It includes ``renderThumbnail``.
  public static let render = DocumentPermission("doc.render")
  /// The thumbnail pictures only; `render` implies it.
  public static let renderThumbnail = DocumentPermission("doc.render.thumbnail")
  /// `doc.text.select`: where the text is, for selecting it and for the text
  /// layout.
  public static let textSelect = DocumentPermission("doc.text.select")
  /// `doc.text.copy`: the text itself, for reading, copying and search
  /// snippets.
  public static let textCopy = DocumentPermission("doc.text.copy")
  /// `doc.text.search`: search, with where each match is. Snippets also need
  /// ``textCopy``.
  public static let textSearch = DocumentPermission("doc.text.search")
  /// `doc.content.copy`: taking part of a page as an image.
  public static let contentCopy = DocumentPermission("doc.content.copy")
  /// `doc.download`: the file's bytes, through `save(_:mode:)` and
  /// `saveLayer(_:)`, and attached files, stamp drawings, signed revisions,
  /// exported annotations and extracted pages.
  public static let download = DocumentPermission("doc.download")
  /// `doc.download.flattened`: a flattened copy of pages, such as a page
  /// extract with flattening or the PDF copy a print sends, but not the
  /// file through `save(_:mode:)`. The copy draws in annotations only where
  /// the scope also grants ``annotateRead``, and form fields only with
  /// ``formsRead``.
  ///
  /// The package has no call that makes a flattened copy:
  /// ``PageEditCapability/extract(_:)`` doesn't flatten, and printing isn't
  /// implemented.
  public static let downloadFlattened = DocumentPermission("doc.download.flattened")
  /// `doc.print`: print pictures of the pages at 150 DPI.
  public static let print = DocumentPermission("doc.print")
  /// `doc.print.high`: print at full quality, 300 DPI. With ``download`` or
  /// ``downloadFlattened`` too, and a printer that takes PDF, it prints the
  /// PDF copy instead of pictures.
  public static let printHigh = DocumentPermission("doc.print.high")
  /// `doc.pages.modify`: change page content, such as flattening, and
  /// redacting with ``redact``.
  public static let pagesModify = DocumentPermission("doc.pages.modify")
  /// `doc.pages.assemble`: rotate, move, delete and insert pages.
  public static let pagesAssemble = DocumentPermission("doc.pages.assemble")
  /// `doc.forms.read`: see form fields and their values.
  public static let formsRead = DocumentPermission("doc.forms.read")
  /// `doc.forms.fill`: fill in form fields. It includes ``formsRead``.
  public static let formsFill = DocumentPermission("doc.forms.fill")
  /// `doc.forms.modify`: create, change and delete form fields. It includes
  /// ``formsFill`` and ``formsRead``.
  public static let formsModify = DocumentPermission("doc.forms.modify")
  /// `doc.forms.import`: import form fields with who created them, and when.
  /// Only a scope that names it, or `*`, grants it.
  public static let formsImport = DocumentPermission("doc.forms.import")
  /// `doc.forms.script`: write scripts, submit buttons and links into form
  /// fields. It guards writing them, never running them. Only a scope that
  /// names it, or `*`, grants it.
  public static let formsScript = DocumentPermission("doc.forms.script")
  /// `doc.forms.submit`: deliver a form submission to the document's home.
  /// Only a scope that names it, or `*`, grants it.
  public static let formsSubmit = DocumentPermission("doc.forms.submit")
  /// `doc.annotate.read`: see annotations.
  public static let annotateRead = DocumentPermission("doc.annotate.read")
  /// `doc.annotate.modify`: create, change and delete any annotation. It
  /// includes ``annotateRead``.
  public static let annotateModify = DocumentPermission("doc.annotate.modify")
  /// `doc.annotate.import`: import annotations with their original authors
  /// and dates. Only a scope that names it, or `*`, grants it.
  public static let annotateImport = DocumentPermission("doc.annotate.import")
  /// `doc.metadata.modify`: change the title, author and other metadata.
  public static let metadataModify = DocumentPermission("doc.metadata.modify")
  /// `doc.attachments.modify`: add and remove attached files.
  public static let attachmentsModify = DocumentPermission("doc.attachments.modify")
  /// `doc.outline.modify`: add, change, move and delete outline items
  /// (bookmarks).
  public static let outlineModify = DocumentPermission("doc.outline.modify")
  /// `doc.redact`: apply redactions.
  public static let redact = DocumentPermission("doc.redact")
  /// `doc.sign`: sign the document.
  public static let sign = DocumentPermission("doc.sign")
  /// `doc.sign.certify`: sign as the certifying signature. Only a scope that
  /// names it, or `*`, grants it.
  public static let signCertify = DocumentPermission("doc.sign.certify")
  /// `annotations:create`: whether this caller may create annotations of
  /// their own.
  public static let annotationsCreate = DocumentPermission("annotations:create")

  /// The built-in constants above, the `doc.*` ones in the engine's order.
  /// It isn't every permission: any string is a `DocumentPermission`, and a
  /// plugin asks about permissions of its own.
  public static let builtIn: [DocumentPermission] = [
    .open, .render, .renderThumbnail, .textSelect, .textCopy, .textSearch, .contentCopy, .download,
    .downloadFlattened, .print, .printHigh, .pagesModify, .pagesAssemble, .formsRead, .formsFill,
    .formsModify, .formsImport, .formsScript, .formsSubmit, .annotateRead, .annotateModify,
    .annotateImport, .metadataModify, .attachmentsModify, .outlineModify, .redact, .sign,
    .signCertify, .annotationsCreate,
  ]
}
