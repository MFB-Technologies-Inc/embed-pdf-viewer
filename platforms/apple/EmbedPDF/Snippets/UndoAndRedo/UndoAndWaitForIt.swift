// Undo a page turn, and say what happened once the engine answers.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().pageEdit().history())
try await viewer.start()
let document = try await viewer.open(data)
let history = try await viewer.history(for: document)
let pageEdit = try await viewer.pageEdit(for: document)

if let page = try await viewer.page(at: 0, in: document)?.page {
  _ = try await pageEdit.rotate([page], by: .clockwise)
}

if try await history.canUndo() {
  // Subscribe first, so the answer can't arrive before you listen.
  let events = history.events
  try await history.undo()
  waiting: for await event in events {
    switch event {
    case .undone(_, _, skipped: 0):
      print("Undone")
      break waiting
    case let .undone(_, _, skipped):
      print("Undone, except \(skipped) parts that changed since")
      break waiting
    case let .undoFailed(_, _, reason, error):
      print(reason == .unavailable ? "This can't be undone any more" : error.message)
      break waiting
    case .settingsChanged:
      continue
    }
  }
}

try await viewer.destroy()
