// Pick plugins with ViewerConfigBuilder, then move between pages and zoom.

import EmbedPDF
import Foundation

// snippet.hide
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
guard document.status == .ready else {
  throw PDFError(.notReady, detail: "Open an unlocked PDF for this example")
}

let navigator = try await viewer.pageNavigator(for: document)
// With no view to report a size, give the stage a viewport in points.
try await navigator.stage.setViewportSize(Size(width: 800, height: 600))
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
