// One person comments and saves; the next answers and accepts in the file they were sent.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

func openForReview(_ data: Data, as reviewer: SyncIdentity) async throws -> (
  PDFViewer, DocumentInfo, AnnotationCapability
) {
  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().annotation().identity(reviewer))
  try await viewer.start()
  let document = try await viewer.open(data)
  let annotations = try await viewer.annotations(for: document)
  try await annotations.refresh()
  guard try await annotations.status() == .ready else {
    throw PDFError(.notReady, detail: "Annotations didn't load.")
  }
  return (viewer, document, annotations)
}

// Sam marks a paragraph and says why.
let (first, draft, samsAnnotations) = try await openForReview(
  data, as: SyncIdentity(userId: "user-1", displayName: "Sam"))
let page = try await first.pages(of: draft)[0].page
_ = try await samsAnnotations.create(
  SquareAnnotationDraft(
    box: Rect(x: 72, y: 92, width: 200, height: 60), contents: "Is this still the plan?"),
  on: page)
let sent = try await first.save(draft)
try await first.destroy()

/// Whether someone wrote on the annotation, or on one that's grouped with it.
func hasText(_ thread: AnnotationCommentThread) -> Bool {
  ([thread.root] + thread.groupedParts).contains { $0.contents?.isEmpty == false }
}

// Alex opens the saved file, answers every open comment and accepts it.
let (second, received, annotations) = try await openForReview(
  sent, as: SyncIdentity(userId: "user-2", displayName: "Alex"))
for thread in try await annotations.threads.threads() {
  // Every annotation starts a thread. Only the ones with text are comments.
  guard hasText(thread) else { continue }
  guard thread.status == nil || thread.status == "none" else { continue }
  let root = thread.root.annotationRef
  _ = try await annotations.threads.reply(to: root, "Yes, agreed.")
  try await annotations.threads.setStatus(.accepted, of: root)
}

// The review is finished when no comment waits for an answer.
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations didn't load.")
}
let comments = try await annotations.threads.threads().filter(hasText)
let open = comments.filter { $0.status == nil || $0.status == "none" }
print("\(comments.count) comments, \(open.count) open")
let reviewed = try await second.save(received)
print("saved \(reviewed.count) bytes")
try await second.destroy()
