import Foundation
import SwiftUI
import UniformTypeIdentifiers

/// An attachment's bytes as a `FileDocument`, so a `fileExporter` can save
/// them.
///
/// `AttachmentPanel` saves a downloaded file through it. Use it the same way
/// in a panel of your own, with the content `AttachmentModel.download(_:)`
/// returns:
///
/// ```swift
/// .fileExporter(
///   isPresented: $exporting,
///   document: content.map { AttachmentExportDocument(data: $0.data) },
///   contentType: .data,
///   defaultFilename: content?.name ?? "Attachment"
/// ) { _ in content = nil }
/// ```
public struct AttachmentExportDocument: FileDocument {
  /// Plain data: the document reads any file as bytes.
  public static let readableContentTypes: [UTType] = [.data]
  /// Plain data: the document writes its bytes as they are, whatever the
  /// attachment's declared type.
  public static let writableContentTypes: [UTType] = [.data]
  /// The bytes to save.
  public var data: Data

  /// Creates a document that saves `data`.
  ///
  /// - Parameter data: The attachment's bytes, such as an
  ///   `AttachmentContent`'s `data`.
  public init(data: Data) { self.data = data }
  /// Reads a file's bytes.
  ///
  /// - Parameter configuration: The file to read.
  /// - Throws: `CocoaError.fileReadCorruptFile` when the file isn't a regular
  ///   file with contents.
  public init(configuration: ReadConfiguration) throws {
    guard let data = configuration.file.regularFileContents else { throw CocoaError(.fileReadCorruptFile) }
    self.data = data
  }
  /// A regular file holding ``data``.
  ///
  /// - Parameter configuration: The write's configuration, which the document
  ///   ignores.
  public func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
    FileWrapper(regularFileWithContents: data)
  }
  /// Arbitrary attachment bytes use the document's declared writable type.
  /// The suggested filename retains the attachment's original extension.
  public static func contentType(for _: String?) -> UTType { .data }
}
