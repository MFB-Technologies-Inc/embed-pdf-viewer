// Restore the user's stamps or save the first library in Application Support.

import EmbedPDF
import Foundation

enum LibraryError: Error { case needsRecovery, unverified, cannotPlace }

// snippet.restore
func reviewStore() throws -> FileStampLibraryStore {
  try FileStampLibraryStore(directory: URL.applicationSupportDirectory.appending(path: "Stamps"))
}

func prepareLibrary(in viewer: PDFViewer) async throws -> String {
  let stamps = try await viewer.stamps()
  let store = try reviewStore()
  let stored = try store.list().map(\.id)
  let restored = try await stamps.restore(from: store)
  guard restored == stored else { throw LibraryError.needsRecovery }
  try Task.checkCancellation()

  if !stored.isEmpty {
    guard let id = UserDefaults.standard.string(forKey: "paidStamp"),
      let paid = try await stamps.asset(id), paid.kind == .stamp
    else { throw LibraryError.needsRecovery }
    return id
  }

  return try await createReviewLibrary(in: stamps, store: store)
}
// snippet.end

// snippet.create
func createReviewLibrary(in stamps: StampCapability, store: FileStampLibraryStore) async throws -> String {
  let library = try await stamps.createLibrary("Review marks", options: StampCreateLibraryOptions(kind: "review"))
  _ = try await stamps.createAsset(
    StampAddAssetInput(
      libraryId: library, label: "Tick",
      mark: .ink(
        strokes: [[Point(x: 0, y: 10), Point(x: 6, y: 16), Point(x: 20, y: 0)]], color: "#15803d", strokeWidth: 3)))
  let paidID = try await stamps.createAsset(
    StampAddAssetInput(
      libraryId: library, label: "Paid",
      mark: .text(text: "PAID", fontFamily: "helvetica", color: "#b91c1c", fontSize: 24)))
  let pending = PendingLibrary(id: library, paidID: paidID)
  do {
    return try await pending.save(from: stamps, to: store)
  } catch {
    throw SaveFailure(pending: pending, cause: error)
  }
}
// snippet.end

// snippet.save
struct SaveFailure: Error {
  let pending: PendingLibrary
  let cause: Error
}

struct PendingLibrary {
  let id: String
  let paidID: String

  func save(from stamps: StampCapability, to store: FileStampLibraryStore) async throws -> String {
    try Task.checkCancellation()
    let bytes = try await stamps.exportLibrary(id)
    try Task.checkCancellation()
    try store.put(id: id, bytes: bytes)
    guard let saved = try store.list().first(where: { $0.id == id }),
      saved.bytes == bytes
    else { throw LibraryError.unverified }
    UserDefaults.standard.set(paidID, forKey: "paidStamp")
    return paidID
  }
}
// snippet.end

// snippet.place
func placePaid(_ paidID: String, in document: DocumentInfo, using stamps: StampCapability) async throws {
  guard let paid = try await stamps.asset(paidID), paid.kind == .stamp else { throw LibraryError.needsRecovery }
  guard try await stamps.canPlace(in: document) else { throw LibraryError.cannotPlace }
  try Task.checkCancellation()
  let placed = try await stamps.place(paid.id, in: document, onPages: nil, center: Point(x: 300, y: 80))
  print("Placed: \(placed.applied.count), skipped: \(placed.skipped.count), failed: \(placed.failed.count)")
}
// snippet.end
