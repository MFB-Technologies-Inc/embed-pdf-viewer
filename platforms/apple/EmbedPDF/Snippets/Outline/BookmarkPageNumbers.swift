// List the bookmarks with the page each goes to, and filter them by a word.

import EmbedPDF
import Foundation

enum BookmarkReadError: Error { case unavailable }

struct BookmarkRow: Identifiable {
  let id: OutlineItemRef
  let title: String
  /// Counted from 1, `nil` when the bookmark doesn't go to a page of this document.
  let pageNumber: Int?
}

func bookmarks(
  matching word: String, in document: DocumentInfo, of viewer: PDFViewer
) async throws -> [BookmarkRow] {
  let outline = try await viewer.outline(for: document)
  try await outline.ensureLoaded()
  guard try await outline.status() == .ready, try await !outline.isIncomplete()
  else { throw BookmarkReadError.unavailable }
  let pages = try await viewer.pages(of: document).map(\.page)
  return try await outline.list()
    .filter { word.isEmpty || $0.title.localizedStandardContains(word) }
    .map { item in
      var pageNumber: Int?
      if case let .goto(destination) = item.target {
        pageNumber = pages.firstIndex(of: destination.page).map { $0 + 1 }
      }
      return BookmarkRow(id: item.itemRef, title: item.title, pageNumber: pageNumber)
    }
}

extension PageDestination {
  var page: PageRef {
    switch self {
    case let .xyz(page, _, _, _), let .fit(page), let .fitH(page, _), let .fitV(page, _),
      let .fitR(page, _, _, _, _), let .fitB(page), let .fitBh(page, _), let .fitBv(page, _):
      page
    }
  }
}
// snippet.hide

let viewer = try PDFViewer(ViewerConfigBuilder().outline())
try await viewer.start()
let document = try await viewer.open(try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf")))
guard document.status == .ready, let page = try await viewer.page(at: 4, in: document)?.page
else { throw BookmarkReadError.unavailable }
let outline = try await viewer.outline(for: document)
_ = try await outline.create(OutlineItemInput(title: "Chapter 1", target: .goto(destination: .fit(page: page))))
_ = try await outline.create(OutlineItemInput(title: "Heading"))
print(try await bookmarks(matching: "chapter", in: document, of: viewer).count)
print(try await bookmarks(matching: "", in: document, of: viewer).count)
