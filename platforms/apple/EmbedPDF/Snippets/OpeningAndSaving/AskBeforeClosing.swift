// Ask whether to save before a document with unsaved changes closes.

import SwiftUI

struct CloseButton: View {
  /// The parent uses this binding to pause the editor and other edit commands.
  @Binding var editingPaused: Bool
  let needsSaving: () async throws -> Bool
  let save: () async throws -> Bool
  let close: () async throws -> Void
  @State private var isAsking = false
  @State private var failure: String?

  var body: some View {
    Button("Close") {
      editingPaused = true
      Task {
        do {
          failure = try await needsSaving() ? "There may be unsaved changes." : nil
        } catch {
          failure = "Could not check changes: \(error.localizedDescription)"
        }
        // Even a clear indicator can miss an edit. Never discard it automatically.
        isAsking = true
      }
    }
    .disabled(editingPaused)
    .sheet(isPresented: $isAsking, onDismiss: { editingPaused = false }) {
      CloseChoices(message: failure, save: save, close: close)
    }
  }
}

private struct CloseChoices: View {
  let message: String?
  let save: () async throws -> Bool
  let close: () async throws -> Void
  @Environment(\.dismiss) private var dismiss
  @State private var busy = false
  @State private var failure: String?

  var body: some View {
    VStack {
      Text("Save before closing?")
      if let detail = failure ?? message { Text(detail) }
      Button("Save and Close") { finish(saving: true) }
      Button("Discard Changes", role: .destructive) { finish(saving: false) }
      Button("Cancel") { dismiss() }
    }
    .padding()
    .disabled(busy)
    .interactiveDismissDisabled(busy)
  }

  private func finish(saving: Bool) {
    guard !busy else { return }
    busy = true
    Task {
      defer { busy = false }
      do {
        if saving {
          guard try await save() else {
            failure = "Check for new edits, failed writes or unfinished input and save again."
            return
          }
        }
        try await close()
        dismiss()
      } catch { failure = error.localizedDescription }
    }
  }
}
