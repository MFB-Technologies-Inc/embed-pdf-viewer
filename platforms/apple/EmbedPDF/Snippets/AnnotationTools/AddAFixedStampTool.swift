// Add a tool that places the same picture at every tap.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let picture = try Data(contentsOf: URL(fileURLWithPath: "Approved.png"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let annotations = try await viewer.annotations(for: document)
let interaction = try await viewer.interaction(for: document)
// snippet.show
// `picture` is the bytes of a PNG, a JPEG or a one-page PDF.
let tool = """
  {"id": "approved", "extends": "stamp",
   "source": {"kind": "bytes", "source": {"$bytes": "\(picture.base64EncodedString())"}}}
  """
_ = try await annotations.tools.register(toolJSON: tool)
try await interaction.activateTool("approved")
// snippet.hide
try await viewer.destroy()
