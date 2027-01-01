// List every link in a document, then follow one.

import EmbedPDF
import Foundation

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().link())
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
let link = try await viewer.link(for: document)

for page in try await viewer.pages(of: document) {
  // A page's links aren't there until it's loaded.
  try await link.ensureLoaded(page.page)
  for item in try await link.links(on: page.page) {
    let tooltip = try await link.label(for: item)
    print("Page", page.index + 1, "label length:", tooltip.count, item.bounds)
  }
}

// snippet.follow
if let item = try await link.allLinks().last {
  let activation = try await link.activate(item)
  switch activation {
  case let .uri(uri):
    // The PDF wrote the address, so open only the kinds you expect.
    if let url = URL(string: uri),
      ["http", "https", "mailto", "tel"].contains(url.scheme?.lowercased())
    {
      print("Ask before opening the address.")
    }
  case .openedUri: print("The viewer queued the address for your ViewerURIOpener")
  case .revealed: print("The stage moved to it")
  case .destination: print("A place in this document")
  case .named: print("A viewer action")
  case .reported: print("Not followed")
  case .dispatched: print("The actions plugin has it")
  case .none: print("Nothing to follow")
  }
}
// snippet.end

try await viewer.destroy()
