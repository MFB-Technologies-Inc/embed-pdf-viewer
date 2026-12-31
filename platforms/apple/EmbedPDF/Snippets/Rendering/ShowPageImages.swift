// Show one page as an image, and a thumbnail strip that follows and drives a reader.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.singlePage
struct SinglePage: View {
  let render: RenderCapability
  let info: PageInfo
  @State private var revisions: RenderRevisions
  @Environment(\.displayScale) private var displayScale

  init(render: RenderCapability, info: PageInfo) {
    self.render = render
    self.info = info
    _revisions = State(initialValue: RenderRevisions(render: render))
  }

  var body: some View {
    let size = info.geometry.displayCGSize
    GeometryReader { proxy in
      let turned = info.rotation % 180 != 0
      let scale = proxy.size.width / size.width
      PageImageView(
        render: render, page: info.page, scale: scale * displayScale,
        revision: revisions.revision(for: info.page),
        onPhase: { phase in print("Page \(info.index + 1): \(phase)") }
      ) {
        Rectangle().fill(.white)
      }
      // The image is unrotated, so turn it to the way the page shows.
      .frame(
        width: turned ? proxy.size.height : proxy.size.width,
        height: turned ? proxy.size.width : proxy.size.height
      )
      .rotationEffect(.degrees(Double(info.rotation)))
      .frame(width: proxy.size.width, height: proxy.size.height)
    }
    .aspectRatio(size.width / size.height, contentMode: .fit)
    .accessibilityLabel("Page \(info.index + 1)")
  }
}
// snippet.end

// snippet.strip
struct ReaderWithThumbnails: View {
  let session: PDFReaderModel.Session

  var body: some View {
    ReaderWithThumbnailsContent(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct ReaderWithThumbnailsContent: View {
  let session: PDFReaderModel.Session
  @State private var target: PageRef?
  @State private var thumbnails: ThumbnailModel?

  var body: some View {
    VStack(spacing: 0) {
      StageReaderView(model: session.reader)
      if let thumbnails {
        ScrollViewReader { proxy in
          ScrollView(.horizontal) {
            LazyHStack(spacing: 8) {
              ForEach(session.pages, id: \.page) { info in
                ThumbnailCell(
                  model: thumbnails, page: info,
                  isCurrent: Int(info.index) == session.reader.pageIndex
                ) {
                  target = info.page
                }
                .id(info.index)
              }
            }
            .padding(8)
          }
          .frame(height: 112)
          .onChange(of: session.reader.pageIndex, initial: true) { _, index in
            withAnimation { proxy.scrollTo(UInt32(index), anchor: .center) }
          }
        }
      }
    }
    .task(id: target) {
      guard let target else { return }
      try? await session.reader.stage.goToPage(target)
      if !Task.isCancelled { self.target = nil }
    }
    .task {
      guard let render = try? await session.viewer.render(for: session.document), !Task.isCancelled else { return }
      thumbnails = ThumbnailModel(render: render, pages: session.pages)
    }
  }
}
// snippet.end
