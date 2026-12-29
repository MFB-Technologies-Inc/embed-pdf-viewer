// Add an arrow, a note and a link tool in the settings and a thin red pen later, then take the pen away again.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let settings = #"""
  {
    "tools": [
      {
        "id": "arrow",
        "extends": "line",
        "defaults": { "lineEndings": { "start": "none", "end": "closed-arrow" }, "strokeWidth": 2 },
        "meta": { "label": "Arrow" }
      },
      {
        "id": "question",
        "extends": "note",
        "defaults": { "contents": "Is this right?", "icon": "help" },
        "meta": { "label": "Question" }
      },
      {
        "id": "terms-link",
        "extends": "link",
        "defaults": { "target": { "kind": "uri", "uri": "https://example.com/terms" } },
        "meta": { "label": "Link to the terms" }
      }
    ]
  }
  """#
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation(settingsJSON: settings))
try await viewer.start()
let document = try await viewer.open(data)
let interaction = try await viewer.interaction(for: document)
let annotations = try await viewer.annotations(for: document)

try await interaction.activateTool("arrow")
print("Active:", try await interaction.activeToolID().rawValue)

let redPen = try await annotations.tools.register(
  toolJSON: ##"{"id":"red-pen","extends":"ink","defaults":{"color":"#ff0000","strokeWidth":2}}"##)
print("Has the pen:", try await interaction.hasTool("red-pen"))
try await redPen.unregister()
print("Has the pen:", try await interaction.hasTool("red-pen"))

try await viewer.destroy()
