// Make an area of a page open a web address, and give a shape a link of its own.

import EmbedPDF
import Foundation

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().link())
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
guard let page = try await viewer.pages(of: document).first?.page else {
  throw PDFError(.notReady, detail: "No page available.")
}

let annotations = try await viewer.annotations(for: document)
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.operationFailed, detail: "The document's annotations are unavailable.")
}
guard try await annotations.canCreate() else {
  throw PDFError(.permissionDenied, detail: "Can't create a link.")
}
let link = try await annotations.create(
  LinkAnnotationDraft(
    rect: Rect(x: 72, y: 300, width: 200, height: 24), target: .uri("https://example.com/")),
  on: page)
try await annotations.update(link, LinkAnnotationPatch(target: .value(.named(.nextPage))))

// Any other annotation can act as a link too.
let square = try await annotations.create(
  SquareAnnotationDraft(box: Rect(x: 72, y: 400, width: 200, height: 40), color: "#1f6feb"),
  on: page)
try await annotations.threads.setLink(.uri("https://example.com/help"), on: square)
let target = try await annotations.threads.linkTarget(square)
if case let .uri(address)? = target {
  print("Expected link:", address == "https://example.com/help")
}

let links = try await viewer.link(for: document)
try await links.ensureLoaded(page)
for item in try await links.links(on: page) {
  let tooltip = try await links.label(for: item)
  print("Label length:", tooltip.count)
}

try await viewer.destroy()
