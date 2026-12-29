// Say "View only" when the person can neither annotate nor fill in the document.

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
    .task(id: session.document.id) {
      let revisions = session.viewer.observeStateRevisions()
      await read()
      for await _ in revisions { await read() }
    }
  }

  private func read() async {
    var allowed = false
    // Add the other rights your app gives out, such as `.sign`. Under a rule such as `fields:fill:group=buyer`
    // `.formsFill` is refused: ask the form's `canFill(_:)` for the fields instead.
    for permission in [DocumentPermission.annotationsCreate, .formsFill] where !allowed {
      allowed = (try? await session.viewer.allows(permission, in: session.document)) ?? true
    }
    isViewOnly = !allowed
  }
}
