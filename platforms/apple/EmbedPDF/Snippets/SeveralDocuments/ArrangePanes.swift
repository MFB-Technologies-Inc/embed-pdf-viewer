// Put two documents side by side in panes, then close one pane.

// snippet.hide
import EmbedPDF
import Foundation

let reportData = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
let notesData = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[2]))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().viewManager())
try await viewer.start()
let panes = try await viewer.viewManager()

// Both land as tabs in the first pane, which shows the first one.
let report = try await viewer.open(reportData, name: "Report")
let notes = try await viewer.open(notesData, name: "Notes")
let left = try await panes.pane(holding: report)

// Notes gets a pane of its own beside it, and the focus.
let right = try await panes.splitPane(showing: notes)
for pane in try await panes.panes() {
  print(pane.id, pane.documentIds.count, "tab, shows", pane.activeDocumentId ?? "nothing")
}

// Drag the tab back. The pane it leaves stays, empty, until you remove it.
if let left {
  try await panes.moveDocument(notes, from: right, to: left)
  try await panes.removePane(right)
  // Switch which tab the pane shows.
  try await panes.setActiveDocument(report, in: left)
}
print(try await panes.paneOrder().count, "pane left")

try await viewer.destroy()
