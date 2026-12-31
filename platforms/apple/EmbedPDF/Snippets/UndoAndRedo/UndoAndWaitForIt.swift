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

enum TurnCheck: Error { case noPage, unconfirmed }

guard let first = try await viewer.page(at: 0, in: document) else { throw TurnCheck.noPage }
let layout = try await pageEdit.rotate([first.page], by: .clockwise)
guard layout.pages.first?.page == first.page,
  layout.pages.first?.rotation == (first.rotation + 90) % 360,
  try await history.canUndo()
else { throw TurnCheck.unconfirmed }

let events = history.events
try Task.checkCancellation()
try await history.undo()
let outcome = await withTaskGroup(of: HistoryEvent?.self) { group in
  group.addTask {
    for await event in events {
      switch event {
      case .undone(_, false, _), .undoFailed(_, false, _, _): return event
      default: continue
      }
    }
    return nil
  }
  group.addTask {
    try? await Task.sleep(for: .seconds(5))
    return nil
  }
  defer { group.cancelAll() }
  return await group.next() ?? nil
}
try Task.checkCancellation()
switch outcome {
case .undone(_, _, 0):
  guard try await viewer.page(first.page, in: document)?.rotation == first.rotation
  else { throw TurnCheck.unconfirmed }
  print("Original rotation restored")
case let .undone(_, _, skipped):
  print("Check the page. Undo skipped \(skipped) part(s).")
case let .undoFailed(_, _, reason, error):
  print("Check the page before retrying.", reason, error.message)
default:
  print("No confirmation. Check the page and history before retrying.")
}

try await viewer.destroy()
