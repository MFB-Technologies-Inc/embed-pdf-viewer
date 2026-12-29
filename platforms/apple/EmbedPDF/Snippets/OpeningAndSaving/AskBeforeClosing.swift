// Ask whether to save before a document with unsaved changes closes.

import SwiftUI

struct CloseButton: View {
  /// `needsSaving(_:)` and `save(_:to:)` of the sample that tracks unsaved changes.
  let needsSaving: () async throws -> Bool
  let save: () async throws -> Bool
  let close: () async -> Void
  @State private var isAsking = false
  @State private var failure: String?

  var body: some View {
    Button("Close") { Task { await closeTapped() } }
      .confirmationDialog("Save your changes before you close?", isPresented: $isAsking) {
        Button("Save") { Task { await saveAndClose() } }
        Button("Don't Save", role: .destructive) { Task { await close() } }
        Button("Cancel", role: .cancel) {}
      }
    if let failure { Text(failure) }
  }

  private func closeTapped() async {
    // When it can't tell, as without the right to save, it asks.
    if (try? await needsSaving()) ?? true { isAsking = true } else { await close() }
  }

  private func saveAndClose() async {
    do {
      if try await save() { await close() } else { failure = "Something couldn't be saved. Check the form." }
    } catch {
      failure = "The file wasn't saved."
    }
  }
}
