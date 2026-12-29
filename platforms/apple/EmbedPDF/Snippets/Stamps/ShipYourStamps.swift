// Import the stamps your app ships at every launch, beside the libraries people made themselves.

import EmbedPDF
import Foundation

struct AppStamps {
  /// The library PDFs in the app's bundle. The id is yours, and stays the same at every launch.
  static let shipped = ["house-stamps": "HouseStamps"]

  let stamps: StampCapability
  private let persistence: Registration?

  init(viewer: PDFViewer, folder: URL) async throws {
    stamps = try await viewer.stamps()
    do {
      let store = try FileStampLibraryStore(directory: folder)
      _ = try await stamps.restore(from: store)
      persistence = try await stamps.persist(to: store, except: Array(Self.shipped.keys))
    } catch {
      // The shipped stamps still load. Tell the user that theirs are missing.
      print("Couldn't read the stored stamps:", error)
      persistence = nil
    }
    for (id, name) in Self.shipped {
      guard let url = Bundle.main.url(forResource: name, withExtension: "pdf") else { continue }
      _ = try await stamps.importLibrary(Data(contentsOf: url), options: StampImportOptions(id: id))
    }
  }

  /// Offer Rename and Delete only for these. A shipped library is back at the next launch anyway.
  func canEdit(_ library: StampLibrary) -> Bool {
    Self.shipped[library.id] == nil
  }
}
