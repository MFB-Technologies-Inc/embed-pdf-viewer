// Show commands in a menu, with a check mark on the ones that are on.

import EmbedPDF
import SwiftUI

struct CommandMenu: View {
  let title: String
  let commands: [ResolvedCommand]
  let run: (String) -> Void

  var body: some View {
    Menu(title) {
      ForEach(commands.filter(\.visible), id: \.id) { command in
        Group {
          if command.pressable {
            Toggle(command.label, isOn: Binding(get: { command.active }, set: { _ in run(command.id) }))
          } else {
            Button(command.label) { run(command.id) }
          }
        }
        .disabled(!command.enabled)
      }
    }
  }
}
