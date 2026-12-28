// A palette: type part of a command's label and run a match.

import EmbedPDF
import SwiftUI

struct CommandPaletteView: View {
  let commands: CommandsCapability
  let document: DocumentInfo
  @State private var query = ""
  @State private var matches: [ResolvedCommand] = []
  @Environment(\.dismiss) private var dismiss

  var body: some View {
    NavigationStack {
      List(matches, id: \.id) { command in
        Button {
          Task {
            _ = try? await commands.execute(command.id, document: document)
            dismiss()
          }
        } label: {
          LabeledContent(command.label, value: command.shortcuts.first ?? "")
        }
        .disabled(!command.enabled)
      }
      .searchable(text: $query)
      .navigationTitle("Commands")
    }
    // An empty query matches every command that's visible.
    .task(id: query) {
      matches = (try? await commands.search(query, document: document)) ?? []
    }
  }
}
