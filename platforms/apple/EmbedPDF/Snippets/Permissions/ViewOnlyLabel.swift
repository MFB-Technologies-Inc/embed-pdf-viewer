// Use only on a screen whose sole edit is adding annotations.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ViewOnlyLabel: View {
  let session: PDFReaderModel.Session

  var body: some View {
    Indicator(session: session)
      .id(ObjectIdentifier(session.reader))
  }

  private struct Indicator: View {
    let session: PDFReaderModel.Session
    @State private var isViewOnly = false

    var body: some View {
      HStack {
        if isViewOnly {
          Label("View only", systemImage: "eye")
        }
      }
      .task {
        let revisions = session.viewer.observeStateRevisions()
        guard await read() else { return }
        for await _ in revisions {
          guard await read() else { return }
        }
      }
    }

    private func read() async -> Bool {
      do {
        let annotations = try await session.viewer.annotations(
          for: session.document)
        let allowed = try await annotations.canCreate()
        try Task.checkCancellation()
        isViewOnly = !allowed
        return true
      } catch {
        if !Task.isCancelled { isViewOnly = false }
        return false
      }
    }
  }
}
