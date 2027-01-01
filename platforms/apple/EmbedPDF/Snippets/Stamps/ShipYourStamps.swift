// Import the stamps your app ships at every launch, beside the libraries people made themselves.

import EmbedPDF
import Foundation

struct AppStamps {
  /// The library PDFs in the app's bundle. The id is yours, and stays the same at every launch.
  static let shipped = ["house-stamps": "HouseStamps"]

  let stamps: StampCapability
  let persistence: Registration?
  private let excluded: Set<String>

  init(viewer: PDFViewer, folder: URL) async throws {
    stamps = try await viewer.stamps()
    var reserved = Set(Self.shipped.keys)
    var writable: FileStampLibraryStore?
    do {
      let store = try FileStampLibraryStore(directory: folder)
      let stored = try store.list().map(\.id)
      let restored = try await stamps.restore(from: store)
      if restored == stored {
        writable = store
      } else {
        print("Stored stamps need recovery. Saving is off.")
      }
    } catch {
      print("Saving is off. Couldn't read the stored stamps.")
      try Task.checkCancellation()
    }
    // snippet.bundled
    for (id, name) in Self.shipped {
      guard let url = Bundle.main.url(forResource: name, withExtension: "pdf") else { continue }
      try Task.checkCancellation()
      guard try await stamps.library(id) == nil else {
        print("Preserved a stored library. Review it before replacing:", id)
        continue
      }
      let actual = try await stamps.importLibrary(Data(contentsOf: url), options: StampImportOptions(id: id))
      reserved.insert(actual)
      if actual != id { print("Bundled library imported as", actual) }
    }
    // snippet.end
    // snippet.automatic
    excluded = reserved
    try Task.checkCancellation()
    if let writable {
      persistence = try await stamps.persist(to: ReportingStore(writable), except: Array(reserved))
    } else {
      persistence = nil
    }
    // snippet.end
  }

  /// Check this for every edit, including adding or moving a stamp here.
  func canEdit(_ library: StampLibrary) -> Bool {
    persistence != nil && !excluded.contains(library.id)
  }
}

// snippet.reporting
final class ReportingStore: StampLibraryStore {
  private let files: FileStampLibraryStore
  init(_ files: FileStampLibraryStore) { self.files = files }

  func list() throws -> [StoredStampLibrary] { try files.list() }

  func put(id: String, bytes: Data) throws {
    do { try files.put(id: id, bytes: bytes) }
    catch {
      print("Couldn't save the stamp library.")
      throw error
    }
  }

  func delete(id: String) throws {
    do { try files.delete(id: id) }
    catch {
      print("Couldn't remove the stamp library.")
      throw error
    }
  }
}
// snippet.end
