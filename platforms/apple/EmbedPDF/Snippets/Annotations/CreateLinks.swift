// Create a link to a page and one to a website, then read where each goes.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let pages = try await viewer.pages(of: document)
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

_ = try await annotations.create(
  LinkAnnotationDraft(
    rect: Rect(x: 72, y: 72, width: 120, height: 20),
    target: .goto(.fit(page: pages[pages.count - 1].page))),
  on: pages[0].page)
let website = try await annotations.create(
  LinkAnnotationDraft(
    rect: Rect(x: 72, y: 102, width: 120, height: 20), target: .uri("https://example.com")),
  on: pages[0].page)
try await annotations.update(
  website, LinkAnnotationPatch(target: .value(.uri("https://example.com/pricing"))))

guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
for info in try await annotations.list(AnnotationFilter(subtype: "link")) {
  do {
    switch try await annotations.threads.linkTarget(info.annotationRef) {
    case let .goto(destination): print("page", destination)
    case let .uri(address): print("web", address)
    case let .named(verb): print("command", verb)
    case nil: print("does nothing")
    }
  } catch where error.code == .operationFailed {
    // A script, another file or an app: the file keeps it, and Swift has no type for it.
    print("not supported")
  }
}

try await viewer.destroy()
