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
      let restored = try await stamps.restore(from: store)
      let missing = Set(try store.list().map(\.id)).subtracting(restored)
      if !missing.isEmpty { print("Couldn't restore:", missing) }
      reserved.formUnion(missing)
      writable = store
    } catch {
      // The shipped stamps still load. Tell the user that theirs are missing.
      print("Couldn't read the stored stamps:", error)
      try Task.checkCancellation()
    }
    for (id, name) in Self.shipped {
      guard let url = Bundle.main.url(forResource: name, withExtension: "pdf") else { continue }
      try Task.checkCancellation()
      guard try await stamps.library(id) == nil else {
        print("Preserved a stored library. Review it before replacing:", id)
        continue
      }
      let actual = try await stamps.importLibrary(Data(contentsOf: url), options: StampImportOptions(id: id))
      reserved.insert(actual)
    }
    excluded = reserved
    try Task.checkCancellation()
    if let writable {
      persistence = try await stamps.persist(to: writable, except: Array(reserved))
    } else {
      persistence = nil
    }
  }

  /// Check this for every edit, including adding or moving a stamp here.
  func canEdit(_ library: StampLibrary) -> Bool {
    persistence != nil && !excluded.contains(library.id)
  }
}
