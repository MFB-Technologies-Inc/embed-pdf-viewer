// Use only on a screen whose sole edit is adding annotations.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ViewOnlyLabel: View {
  let session: PDFReaderModel.Session
  @State private var isViewOnly = false

  var body: some View {
    Group {
      if isViewOnly { Label("View only", systemImage: "eye") }
    }
    .task(id: ObjectIdentifier(session.reader)) {
      isViewOnly = false
      let revisions = session.viewer.observeStateRevisions()
      guard await read() else { return }
      for await _ in revisions {
        guard await read() else { return }
      }
    }
  }

  private func read() async -> Bool {
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      let allowed = try await annotations.canCreate()
      guard !Task.isCancelled else { return false }
      isViewOnly = !allowed
      return true
    } catch {
      if !Task.isCancelled { isViewOnly = false }
      return false
    }
  }
}
