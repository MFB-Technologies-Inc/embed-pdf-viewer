// Tell the user why an edit was refused, and read the list again when it's old.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// Deletes `ref`. Returns what to tell the user, or `nil` when it worked, and
/// reads `list` again when someone else got there first.
func delete(
  _ ref: AnnotationRef, with annotations: AnnotationCapability, list: inout [AnnotationInfo]
) async throws -> String? {
  do {
    try await annotations.delete(ref)
    return nil
  } catch PDFError.Code.permissionDenied {
    return "You can only change your own annotations."
  } catch PDFError.Code.notFound {
    list = try await annotations.list()
    return "Someone already deleted this annotation."
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
for scope in [nil, ["doc.open", "doc.annotate.read", "annotations:delete:self"]] {
  // `:self` needs an identity. The file's first annotation has to be someone else's.
  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().annotation()
      .identity(SyncIdentity(userId: "user-17")).scope(scope))
  try await viewer.start()
  let document = try await viewer.open(data)
  let annotations = try await viewer.annotations(for: document)
  try await annotations.whenSynced()
  var list = try await annotations.list()
  if let first = list.first {
    for _ in 1...2 {
      print(try await delete(first.annotationRef, with: annotations, list: &list) ?? "deleted", list.count)
    }
  }
  try await viewer.destroy()
}
