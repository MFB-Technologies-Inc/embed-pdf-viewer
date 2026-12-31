// Restore a stamp library, listen for changes and try to stamp each page.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let folder = FileManager.default.temporaryDirectory.appending(path: "Stamps-\(UUID().uuidString)")
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().stamp(StampConfig()))
try await viewer.start()
let stamps = try await viewer.stamps()

enum RestoreError: Error { case needsRecovery }

// Keep your app's storage folder unchanged during restore.
let store = try FileStampLibraryStore(directory: folder)
let stored = try store.list().map(\.id)
let restored = try await stamps.restore(from: store)
guard restored == stored else { throw RestoreError.needsRecovery }
try Task.checkCancellation()
let persistence = try await stamps.persist(to: ReportingStore(store))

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
// snippet.show

final class ReportingStore: StampLibraryStore {
  private let files: FileStampLibraryStore
  init(_ files: FileStampLibraryStore) { self.files = files }

  func list() throws -> [StoredStampLibrary] { try files.list() }

  func put(id: String, bytes: Data) throws {
    do { try files.put(id: id, bytes: bytes) }
    catch {
      print("Couldn't save library", id, error)
      throw error
    }
  }

  func delete(id: String) throws {
    do { try files.delete(id: id) }
    catch {
      print("Couldn't remove library", id, error)
      throw error
    }
  }
}
