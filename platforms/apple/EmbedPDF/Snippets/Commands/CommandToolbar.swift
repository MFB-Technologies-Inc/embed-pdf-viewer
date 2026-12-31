// Give each open document its own toolbar.
import EmbedPDF
import SwiftUI

struct CommandBar: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  @State private var items: [ResolvedCommand] = []
  @State private var request: String?
  @State private var failure: String?

  private let symbols = [
    "zoom:out": "minus.magnifyingglass", "zoom:in": "plus.magnifyingglass",
    "history:undo": "arrow.uturn.backward", "history:redo": "arrow.uturn.forward",
  ]
  private let keys = ["Mod+=": "⌘=", "Mod+-": "⌘−", "Mod+Z": "⌘Z", "Mod+Shift+Z": "⇧⌘Z"]

  var body: some View {
    VStack {
      HStack {
        ForEach(items, id: \.id) { item in
          let key = item.shortcuts.first.flatMap { keys[$0] } ?? ""
          let hint = [key, item.disabledReason ?? ""].filter { !$0.isEmpty }.joined(separator: " ")
          Button(item.label, systemImage: symbols[item.id] ?? "questionmark") { request = item.id }
            .disabled(!item.enabled || request != nil)
            .help(item.label + " " + hint)
            .accessibilityHint(Text(hint))
        }
      }
      if let failure { Text(failure) }
    }
    .task {
      let revisions = viewer.observeStateRevisions()
      do {
        let commands = try await viewer.commands()
        @MainActor func refresh() async throws {
          let next = try await commands.commands(document: document)
            .filter { $0.visible && symbols[$0.id] != nil }
          try Task.checkCancellation()
          if items != next { items = next }
        }
        try await refresh()
        for await _ in revisions { try await refresh() }
      } catch {
        if !Task.isCancelled {
          items = []
          failure = "Can't read the toolbar commands."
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
        case .executed: failure = nil
        case .rejected: failure = "Command unavailable."
        }
      } catch {
        if !Task.isCancelled { failure = "Check the document before trying again." }
      }
    }
  }
}
