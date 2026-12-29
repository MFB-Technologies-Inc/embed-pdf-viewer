// Find each reviewer's latest verdict on a comment.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show
extension AnnotationCapability {
  /// The state by the name of the reviewer.
  func latestVerdicts(on comment: AnnotationRef) async throws -> [String: String] {
    // Each verdict is a hidden note, and `replies` leaves them out. The first answers the comment,
    // and the next can answer the one before it, so ask which thread each is in.
    let verdicts = try await list()
      .filter { $0.note?.stateModel == "review" }
      .sorted { ($0.modifiedAt ?? .distantPast) < ($1.modifiedAt ?? .distantPast) }
    let root = try await threads.thread(comment)?.root.annotationRef
    var latest: [String: String] = [:]
    for verdict in verdicts
    where try await threads.thread(verdict.annotationRef)?.root.annotationRef == root {
      latest[verdict.author ?? "unknown"] = verdict.note?.state
    }
    // `none` is a verdict taken back.
    return latest.filter { $0.value != "none" }
  }
}
// snippet.hide

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation()
    .identity(SyncIdentity(userId: "user-17", displayName: "Alex")))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()
let note = try await annotations.create(
  NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), contents: "Right?"), on: page)
try await annotations.threads.setStatus(.rejected, of: note)
try await Task.sleep(for: .seconds(1.1))
try await annotations.threads.setStatus(.accepted, of: note)
try await annotations.threads.setMarked(true, note)
print(try await annotations.latestVerdicts(on: note))
try await viewer.destroy()
