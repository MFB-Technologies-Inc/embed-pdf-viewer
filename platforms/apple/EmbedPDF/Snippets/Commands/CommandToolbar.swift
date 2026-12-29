// Draw commands as toolbar buttons that follow each command's state.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct CommandReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel(configure: {
    $0.history().commands().standardCommands([.stage, .history])
  })
  @State private var commands: [ResolvedCommand] = []
  @State private var failure: String?

  // The commands to offer, and the symbol for each. A command carries only an icon name.
  private let symbols = [
    "zoom:out": "minus.magnifyingglass", "zoom:in": "plus.magnifyingglass",
    "history:undo": "arrow.uturn.backward", "history:redo": "arrow.uturn.forward",
  ]

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          ForEach(commands.filter(\.visible), id: \.id) { command in
            Button(command.label, systemImage: symbols[command.id] ?? "questionmark") {
              Task { await run(command.id) }
            }
            .disabled(!command.enabled)
            .help(command.disabledReason ?? ([command.label] + command.shortcuts.prefix(1)).joined(separator: "  "))
          }
        }
    }
    .task { await model.open(url) }
    .task(id: session?.document.id) { await follow() }
    .alert("The command failed", isPresented: .constant(failure != nil)) {
      Button("OK") { failure = nil }
    } message: {
      Text(failure ?? "")
    }
  }

  /// Reads the commands again after each change in the viewer.
  private func follow() async {
    commands = []
    guard let session, let capability = try? await session.viewer.commands() else { return }
    // Subscribe before the first read, so no change falls between the two.
    let revisions = session.viewer.observeStateRevisions()
    await read(capability, for: session.document)
    for await _ in revisions { await read(capability, for: session.document) }
  }

  private func read(_ capability: CommandsCapability, for document: DocumentInfo) async {
    let all = (try? await capability.commands(document: document)) ?? []
    let mine = all.filter { symbols[$0.id] != nil }
    // A scroll is a change too, so redraw only when a command differs.
    if mine != commands { commands = mine }
  }

  private func run(_ id: String) async {
    guard let session, let capability = try? await session.viewer.commands() else { return }
    do {
      _ = try await capability.execute(id, document: session.document)
    } catch {
      failure = error.detail
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
