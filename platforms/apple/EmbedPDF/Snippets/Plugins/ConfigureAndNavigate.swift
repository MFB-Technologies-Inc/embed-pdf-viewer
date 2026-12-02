// Pick plugins with ViewerConfigBuilder, then move between pages and zoom.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

// Each method turns one plugin on. A plugin you leave out throws unsupported at its accessor.
let config = ViewerConfigBuilder()
  .stage(StageConfig())
  .render(RenderConfig())
  .interaction()
  .metadata()

let viewer = try PDFViewer(config)
try await viewer.start()
let document = try await viewer.open(data)

let navigator = try await viewer.pageNavigator(for: document)
if try await navigator.canGoNext() {
  try await navigator.nextPage()
}

let zoom = try await viewer.pageZoom(for: document)
try await zoom.fitWidth()

do {
  _ = try await viewer.search(for: document)
} catch PDFError.Code.unsupported {
  print("search is not in this viewer's config")
}

try await viewer.destroy()
