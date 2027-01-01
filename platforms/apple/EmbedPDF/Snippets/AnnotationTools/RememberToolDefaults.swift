// Save every tool's defaults when they change, and put them back at the next launch.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

func rememberDefaults(of tools: AnnotationToolsCapability) async throws {
  var saved: [String: String] = [:]
  for tool in try await tools.tools() {
    saved[tool.id] = try await tools.defaults(for: ToolID(tool.id))
  }
  UserDefaults.standard.set(saved, forKey: "tool-defaults")
}

func restoreDefaults(of tools: AnnotationToolsCapability) async throws {
  let saved = UserDefaults.standard.dictionary(forKey: "tool-defaults") as? [String: String] ?? [:]
  for (id, defaults) in saved {
    // A tool that's gone since, or a default it no longer takes, costs only that tool.
    do { try await tools.updateDefaults(defaults, for: ToolID(id)) } catch { print("Skipped a tool:", error.code) }
  }
}

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let tools = try await viewer.annotations(for: document).tools

try await tools.updateDefaults(InkAnnotationPatch(color: "#1f6feb", strokeWidth: 3), for: .ink)
try await rememberDefaults(of: tools)

try await tools.updateDefaults(InkAnnotationPatch(color: "#000000"), for: .ink)
try await restoreDefaults(of: tools)
let restoredInk = try await tools.defaults(for: .ink)

try await viewer.destroy()
// snippet.hide
UserDefaults.standard.removeObject(forKey: "tool-defaults")
