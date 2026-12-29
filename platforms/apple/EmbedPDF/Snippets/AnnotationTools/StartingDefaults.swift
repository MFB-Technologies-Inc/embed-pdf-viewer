// Give several built-in tools a look of your own before any document opens.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let settings = ##"""
  {
    "tools": [
      { "id": "square", "defaults": { "color": "#1f6feb", "interiorColor": "#dbeafe", "strokeWidth": 2 } },
      { "id": "highlight", "defaults": { "color": "#90ee90", "opacity": 0.6 } },
      { "id": "free-text", "defaults": { "fontFamily": "times-roman", "fontSize": 16, "fontColor": "#1e1e1e" } },
      { "id": "note", "defaults": { "icon": "help", "color": "#ffd700" } }
    ]
  }
  """##
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation(settingsJSON: settings))
try await viewer.start()
let document = try await viewer.open(data)
let tools = try await viewer.annotations(for: document).tools
print(try await tools.defaults(for: .square))
// snippet.hide
for id: ToolID in [.highlight, .freeText, .note] { print(try await tools.defaults(for: id)) }
try await viewer.destroy()
