// Read a local PDF with URL fetching disabled and no actions plugin.

import EmbedPDF
import Foundation

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
/// Refuses every address, so `open(url)` can't make a request either.
final class NoNetwork: DocumentFetcher {
  final class Nothing: DocumentFetchCancellation { func cancel() {} }

  func fetch(url: String, completion: DocumentFetchCompletion) -> any DocumentFetchCancellation {
    completion.failWith(
      failure: HostFailure(name: "NoNetwork", code: "permission-denied", detail: "Remote PDFs are off."))
    return Nothing()
  }
}

let viewer = try PDFViewer(
  // No actions plugin or signature transport.
  ViewerConfigBuilder().scope(["doc.open", "doc.render", "doc.annotate.read"])
    .render(RenderConfig()).interaction().link(),
  documentFetcher: NoNetwork())
try await viewer.start()

do {
  let document = try await viewer.open(data, name: "Sample.pdf")
  print("Opened", try await viewer.pages(of: document).count, "pages")
  print("May save a copy:", try await viewer.canDownload(document))
} catch {
  print("Could not finish checking the PDF:", error.code, error.detail)
}

try await viewer.destroy()
