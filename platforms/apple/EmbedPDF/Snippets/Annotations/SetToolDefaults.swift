// Give the ink tool a color and width of your own, and read them back.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
// snippet.show

let tools = try await viewer.annotations(for: document).tools

// Merged over the tool's defaults. What the tool draws next starts from them.
try await tools.updateDefaults(InkAnnotationPatch(color: "#1f6feb", strokeWidth: 3), for: .ink)

let defaults = try await tools.defaults(for: .ink, as: InkAnnotationPatch.self)
print(defaults.color as Any, defaults.strokeWidth as Any)

// snippet.hide
try await viewer.destroy()
