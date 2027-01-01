// Add a chapter with a section, change it, move it and list the tree.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().outline())
try await viewer.start()
let document = try await viewer.open(data)
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
let outline = try await viewer.outline(for: document)
try await outline.ensureLoaded()
guard try await outline.status() == .ready else { throw ReadError.outlineUnavailable }

if let page = try await viewer.page(at: 0, in: document)?.page, try await outline.canEdit() {
  let chapter = try await outline.create(
    OutlineItemInput(title: "Results", target: .goto(destination: .fit(page: page))))
  let section = try await outline.create(
    OutlineItemInput(
      title: "Method", parent: chapter.itemRef, position: .start,
      // Near the top left of the page, at the zoom the reader has.
      target: .goto(destination: .xyz(page: page, x: 0, y: 72, zoom: nil))))

  // `open` holds only once the item has children, so it comes after them.
  _ = try await outline.update(
    chapter.itemRef, OutlineItemPatch(title: "Results (revised)", color: "#c92a2a", open: true))

  // Out from under the chapter, to the top level.
  try await outline.move([section.itemRef], to: nil, position: .after(item: chapter.itemRef))
}

try await outline.expandAll()
let bookmarks = try await outline.rows().map {
  (title: $0.item.title, depth: $0.depth)
}
print("Bookmarks:", bookmarks.count)
if try await outline.isIncomplete() {
  print("Part of this outline couldn't be read")
}

try await viewer.destroy()

enum ReadError: Error { case outlineUnavailable }
