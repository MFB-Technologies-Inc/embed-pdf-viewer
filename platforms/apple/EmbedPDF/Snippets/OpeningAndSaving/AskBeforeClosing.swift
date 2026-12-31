// Ask whether to save before a document with unsaved changes closes.

import SwiftUI

struct CloseButton: View {
  /// The parent uses this binding to pause the editor and other edit commands.
  @Binding var editingPaused: Bool
  /// Wait for saves started outside this dialog, including toolbar commands.
  let waitForSaves: () async -> Void
  let needsSaving: () async throws -> Bool
  let save: () async throws -> Bool
  let close: () async throws -> Void
  @State private var checking = false
  @State private var checkFailed = false
  @State private var isAsking = false
  @State private var failure: String?

  var body: some View {
    Button("Close") {
      editingPaused = true
      checking = true
    }
    .disabled(editingPaused)
    .task(id: checking) {
      guard checking else { return }
      await waitForSaves()
      guard !Task.isCancelled else { return }
      do {
        let changed = try await needsSaving()
        guard !Task.isCancelled else { return }
        checkFailed = false
        failure = changed ? "There may be unsaved changes." : nil
      } catch {
        guard !Task.isCancelled else { return }
        checkFailed = true
        failure = "Could not check changes: \(error.localizedDescription)"
      }
      guard !Task.isCancelled else { return }
      checking = false
      // Even a clear indicator can miss an edit. Never discard it automatically.
      isAsking = true
    }
    .onDisappear {
      if checking { checking = false; editingPaused = false }
    }
    .sheet(isPresented: $isAsking, onDismiss: { editingPaused = false }) {
      CloseChoices(
        message: failure, canSave: !checkFailed,
        save: save, close: close)
    }
  }
}

private struct CloseChoices: View {
  let message: String?
  let canSave: Bool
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
        .disabled(!canSave)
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
        try Task.checkCancellation()
        try await close()
        dismiss()
      } catch { failure = error.localizedDescription }
    }
  }
}
