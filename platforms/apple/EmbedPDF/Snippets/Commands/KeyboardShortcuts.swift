// Run a command from a hardware keyboard, and list every shortcut.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct KeyboardReaderScreen: View {
  let url: URL
  // Without `.search` there's no text field here for the key handler to compete with.
  @State private var model = PDFReaderModel(
    features: [.selection, .tools, .links],
    configure: { $0.history().commands().standardCommands([.stage, .annotation, .history]) })
  @State private var commands: CommandsCapability?
  @FocusState private var focused: Bool

  var body: some View {
    PDFReaderView(model: model)
      .focusable()
      .focused($focused)
      .onKeyPress(phases: [.down, .repeat]) { press in
        guard let commands, let session else { return .ignored }
        let stroke = CommandKeyStroke(press)
        // SwiftUI wants its answer now, so the match runs after the key is taken.
        Task {
          guard let match = try? await commands.matchStroke(stroke, isMac: true), match.refusal == nil
          else { return }
          _ = try? await commands.execute(match.commandId, document: session.document)
        }
        return .handled
      }
      .task { await model.open(url) }
      .task(id: session?.document.id) {
        commands = try? await session?.viewer.commands()
        focused = commands != nil
      }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}

extension CommandKeyStroke {
  /// SwiftUI gives characters, and the viewer reads the names the web gives keys.
  init(_ press: KeyPress) {
    let names: [KeyEquivalent: String] = [
      .leftArrow: "ArrowLeft", .rightArrow: "ArrowRight", .upArrow: "ArrowUp",
      .downArrow: "ArrowDown", .home: "Home", .end: "End", .escape: "Escape",
      // The Mac's Delete key sends U+007F, not the character of `.delete`.
      .delete: "Backspace", KeyEquivalent("\u{7F}"): "Backspace", .deleteForward: "Delete", .return: "Enter",
    ]
    self.init(
      key: names[press.key] ?? String(press.key.character),
      ctrl: press.modifiers.contains(.control), meta: press.modifiers.contains(.command),
      alt: press.modifiers.contains(.option), shift: press.modifiers.contains(.shift))
  }
}

// snippet.sheet
struct ShortcutsSheet: View {
  let commands: CommandsCapability
  @State private var rows: [(id: String, label: String, keys: String)] = []

  var body: some View {
    List(rows, id: \.id) { LabeledContent($0.label, value: $0.keys) }
      .task {
        var rows: [(id: String, label: String, keys: String)] = []
        for binding in (try? await commands.shortcuts()) ?? [] {
          guard let command = try? await commands.resolve(binding.commandId) else { continue }
          // "Mod+=" is Command on an Apple device. There's no formatter in the package.
          let keys = binding.shortcut.replacingOccurrences(of: "Mod+", with: "⌘")
            .replacingOccurrences(of: "Shift+", with: "⇧")
          // Two commands can share a shortcut, and one can have several.
          rows.append(("\(binding.commandId) \(binding.shortcut)", command.label, keys))
        }
        self.rows = rows
      }
  }
}
// snippet.end
