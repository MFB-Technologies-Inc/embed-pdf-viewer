import EmbedPDF
import SwiftUI

struct CommandPaletteView: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  let formatShortcut: (String) -> String
  @State private var query = ""
  @State private var matches: [ResolvedCommand] = []
  @State private var request: String?
  @State private var failedRead = false
  @State private var failure: String?
  @Environment(\.dismiss) private var dismiss

  var body: some View {
    NavigationStack {
      List {
        if failedRead { Text("Can't load commands.") }
        if let failure { Text(failure) }
        ForEach(matches, id: \.id) { command in
          Button { request = command.id } label: {
            LabeledContent(command.label, value: command.shortcuts.first.map(formatShortcut) ?? "")
          }
          .disabled(!command.enabled || request != nil)
        }
      }
      .searchable(text: $query)
      .navigationTitle("Commands")
    }
    .task(id: query) {
      matches = []
      let revisions = viewer.observeStateRevisions()
      do {
        let commands = try await viewer.commands()
        @MainActor func refresh() async throws {
          let next = try await commands.search(query, document: document)
          try Task.checkCancellation()
          failedRead = false
          if next != matches { matches = next }
        }
        try await refresh()
        for await _ in revisions { try await refresh() }
      } catch {
        if !Task.isCancelled {
          matches = []
          failedRead = true
        }
      }
    }
    .task(id: request) {
      guard let request else { return }
      defer { self.request = nil }
      do {
        let commands = try await viewer.commands()
        try Task.checkCancellation()
        let result = try await commands.execute(request, document: document)
        guard !Task.isCancelled else { return }
        switch result {
        case .executed: dismiss()
        case .rejected: failure = "Command unavailable."
        }
      } catch {
        if !Task.isCancelled { failure = "Check the result before trying again." }
      }
    }
  }
}
