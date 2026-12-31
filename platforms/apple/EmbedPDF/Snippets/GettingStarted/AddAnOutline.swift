// Show the document's bookmarks in a sidebar beside the reader.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct OutlinedReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel {
    $0.outline()
  }

  var body: some View {
    NavigationSplitView {
      if case let .ready(session) = model.phase {
        ReaderOutline(session: session)
          .id(ObjectIdentifier(session.reader))
      }
    } detail: {
      PDFReaderView(model: model)
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

private struct ReaderOutline: View {
  let session: PDFReaderModel.Session
  @State private var outline: OutlineModel?
  @State private var failure: String?

  var body: some View {
    Group {
      if let outline { OutlinePanel(model: outline) }
      else if let failure { Text(failure) }
      else { ProgressView() }
    }
    .task {
      guard outline == nil else { return }
      failure = nil
      do throws(PDFError) {
        let capability = try await session.viewer.outline(
          for: session.document)
        guard !Task.isCancelled else { return }
        outline = OutlineModel(
          viewer: session.viewer, outline: capability)
      } catch {
        if !Task.isCancelled { failure = error.detail }
      }
    }
  }
}
