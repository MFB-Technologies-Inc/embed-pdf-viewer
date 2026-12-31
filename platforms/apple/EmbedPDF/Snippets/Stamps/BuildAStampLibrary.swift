// Build a stamp library that's kept on disk, and place one of its stamps on every page.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let folder = FileManager.default.temporaryDirectory.appending(path: "Stamps-\(UUID().uuidString)")
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().stamp(StampConfig()))
try await viewer.start()
let stamps = try await viewer.stamps()

// `folder` is a directory in your app's container.
let store = try FileStampLibraryStore(directory: folder)
let restored = try await stamps.restore(from: store)
let stored = Set(try store.list().map(\.id))
let missing = stored.subtracting(restored)
if !missing.isEmpty { print("Couldn't restore:", missing) }
try Task.checkCancellation()
let persistence = try await stamps.persist(to: store, except: Array(missing))

if stored.isEmpty {
  let library = try await stamps.createLibrary("Review marks", options: StampCreateLibraryOptions(kind: "review"))
  _ = try await stamps.createAsset(
    StampAddAssetInput(
      libraryId: library, label: "Tick",
      mark: .ink(
        strokes: [[Point(x: 0, y: 10), Point(x: 6, y: 16), Point(x: 20, y: 0)]], color: "#15803d", strokeWidth: 3)))
  _ = try await stamps.createAsset(
    StampAddAssetInput(
      libraryId: library, label: "Paid",
      mark: .text(text: "PAID", fontFamily: "helvetica", color: "#b91c1c", fontSize: 24)))
}

let document = try await viewer.open(data)
let reviews = try await stamps.libraries(kinds: ["review"])
if let library = reviews.first, try await stamps.canPlace(in: document),
  let paid = try await stamps.assets(StampAssetFilter(libraryId: library.id)).first(where: { $0.label == "Paid" })
{
  let placed = try await stamps.place(paid.id, in: document, onPages: nil, center: Point(x: 300, y: 80))
  print("Placed: \(placed.applied.count), skipped: \(placed.skipped.count), failed: \(placed.failed.count)")
}

// Stop listening when you're done. This doesn't confirm a save.
persistence.unregister()
// snippet.hide
try await viewer.destroy()
print("Stored:", try store.list().count)
try FileManager.default.removeItem(at: folder)
