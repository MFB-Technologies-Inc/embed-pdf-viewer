import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct CommandPaletteView: View {
  let session: PDFReaderModel.Session
  let running: Bool
  let failure: String?
  let run: (String, @escaping () -> Void) -> Void
  let formatShortcut: (String) -> String
  @State private var query = ""
  @State private var matches: [ResolvedCommand] = []
  @State private var failedRead = false
  @Environment(\.dismiss) private var dismiss

  var body: some View {
    NavigationStack {
      List {
        if failedRead { Text("Can't load commands.") }
        if let failure { Text(failure) }
        ForEach(matches, id: \.id) { command in
          Button { run(command.id) { dismiss() } } label: {
            LabeledContent(command.label, value: command.shortcuts.first.map(formatShortcut) ?? "")
          }
          .disabled(!command.enabled || running)
        }
      }
      .searchable(text: $query)
      .navigationTitle("Commands")
    }
    .task(id: query) {
      matches = []
      let viewer = session.viewer
      let revisions = viewer.observeStateRevisions()
      do {
        let commands = try await viewer.commands()
        @MainActor func refresh() async throws {
          let next = try await commands.search(query, document: session.document)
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
  }
}
