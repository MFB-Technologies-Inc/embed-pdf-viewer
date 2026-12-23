// Open several files as tabs, show the first that opened, and close one.

// snippet.hide
import EmbedPDF
import Foundation

let urls = CommandLine.arguments.dropFirst().map { URL(fileURLWithPath: $0) }
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().stage(StageConfig()))
try await viewer.start()

var opened: [DocumentInfo] = []
for url in urls {
  do {
    // The active tab stays as it is while the rest open.
    opened.append(
      try await viewer.open(url, name: url.lastPathComponent, activate: opened.isEmpty))
  } catch {
    // The failed tab stays in documents(). One bad file doesn't stop the others.
    print("\(url.lastPathComponent) didn't open: \(error.detail)")
  }
}

for tab in try await viewer.documents() {
  print(tab.name ?? "untitled", tab.status, tab.pageCount)
}

if opened.count > 1 {
  try await viewer.rename(opened[1], to: "Appendix")
  try await viewer.move(opened[1], to: 0)
  try await viewer.setActive(opened[1])
  // Closing frees the document's memory. Save first to keep its edits.
  try await viewer.close(opened[0])
}
print("Active:", try await viewer.activeDocument()?.name ?? "none")

try await viewer.destroy()
