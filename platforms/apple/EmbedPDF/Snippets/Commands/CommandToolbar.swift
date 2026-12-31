// Give each open document its own toolbar.
import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class DocumentCommands {
  let session: PDFReaderModel.Session
  private(set) var running = false
  private(set) var failure: String?

  init(session: PDFReaderModel.Session) { self.session = session }

  func run(_ id: String, onExecution: @escaping () -> Void = {}) {
    guard !running else { return }
    running = true
    Task {
      defer { running = false }
      do {
        let commands = try await session.viewer.commands()
        switch try await commands.execute(id, document: session.document) {
        case .executed:
          failure = nil
          onExecution()
        case .rejected:
          failure = "Command unavailable."
        }
      } catch {
        failure = "Check the document before trying again."
      }
    }
  }
}

struct CommandBar: View {
  let actions: DocumentCommands
  @State private var items: [ResolvedCommand] = []
  @State private var readFailed = false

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
          Button(item.label, systemImage: symbols[item.id] ?? "questionmark") { actions.run(item.id) }
            .disabled(!item.enabled || actions.running)
            .help(item.label + " " + hint)
            .accessibilityHint(Text(hint))
        }
      }
      if readFailed { Text("Can’t read the toolbar commands.") }
      if let failure = actions.failure { Text(failure) }
    }
    .task(id: ObjectIdentifier(actions.session.reader)) {
      let viewer = actions.session.viewer
      let document = actions.session.document
      let revisions = viewer.observeStateRevisions()
      do {
        let commands = try await viewer.commands()
        @MainActor func refresh() async throws {
          let next = try await commands.commands(document: document)
            .filter { $0.visible && symbols[$0.id] != nil }
          try Task.checkCancellation()
          readFailed = false
          if items != next { items = next }
        }
        try await refresh()
        for await _ in revisions { try await refresh() }
      } catch {
        if !Task.isCancelled {
          items = []
          readFailed = true
        }
      }
    }
  }
}
