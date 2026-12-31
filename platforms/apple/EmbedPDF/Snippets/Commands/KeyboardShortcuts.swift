// Run a command from a hardware keyboard, and list every shortcut.

// snippet.reader
import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct KeyboardReaderScreen: View {
  let url: URL
  // Without `.search` there's no text field here for the key handler to compete with.
  @State private var model = PDFReaderModel(
    features: [.selection, .tools, .links],
    configure: { $0.history().commands().standardCommands([.stage, .annotation, .history]) })
  var body: some View {
    PDFReaderView(model: model)
      .modifier(ReaderKeys(model: model))
      .task { await model.open(url) }
  }
}

private struct ReaderKeys: ViewModifier {
  let model: PDFReaderModel

  @ViewBuilder func body(content: Content) -> some View {
    if case let .ready(session) = model.phase {
      content.modifier(SessionKeys(session: session)).id(session.document.id)
    } else {
      content
    }
  }
}

private struct SessionKeys: ViewModifier {
  let session: PDFReaderModel.Session
  @FocusState private var focused: Bool
  @State private var send: AsyncStream<CommandKeyStroke>.Continuation?
  @State private var failure: String?

  func body(content: Content) -> some View {
    content
      .focusable()
      .focused($focused)
      .onKeyPress(phases: [.down, .repeat]) { press in
        guard let send else { return .ignored }
        send.yield(CommandKeyStroke(press))
        return .handled
      }
      .overlay(alignment: .bottom) { if let failure { Text(failure) } }
      .task {
        do {
          let commands = try await session.viewer.commands()
          try Task.checkCancellation()
          let (keys, sender) = AsyncStream.makeStream(of: CommandKeyStroke.self)
          send = sender
          defer { sender.finish(); send = nil }
          focused = true
          for await stroke in keys {
            guard focused, !Task.isCancelled else { continue }
            guard let match = try await commands.matchStroke(stroke, isMac: true) else { continue }
            if let refusal = match.refusal { failure = refusal.message; continue }
            guard focused, !Task.isCancelled else { continue }
            switch try await commands.execute(match.commandId, document: session.document) {
            case .executed: failure = nil
            case .rejected: failure = "Command unavailable."
            }
          }
        } catch {
          if !Task.isCancelled { failure = "Shortcuts stopped. Check the last command." }
        }
      }
  }
}

extension CommandKeyStroke {
  /// Map SwiftUI characters to the names the registry expects.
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

// snippet.end

// snippet.sheet
func shortcutLabel(_ shortcut: String) -> String {
  let parts = shortcut.split(separator: "+", omittingEmptySubsequences: false)
  let modifiers = Set(parts.dropLast().map { $0.lowercased() })
  var label = ""
  if !modifiers.isDisjoint(with: ["ctrl", "control"]) { label += "⌃" }
  if !modifiers.isDisjoint(with: ["alt", "option"]) { label += "⌥" }
  if modifiers.contains("shift") { label += "⇧" }
  if !modifiers.isDisjoint(with: ["mod", "cmd", "command", "meta"]) { label += "⌘" }
  let key = String(parts.last ?? "")
  let names = ["ArrowLeft": "←", "ArrowRight": "→", "Escape": "⎋", "Backspace": "⌫",
               "Delete": "⌦", "Enter": "↩", "Home": "↖", "End": "↘"]
  return label + (names[key] ?? (key.count == 1 ? key.uppercased() : key))
}

struct ShortcutsSheet: View {
  let commands: CommandsCapability
  let document: DocumentInfo
  @State private var rows: [(label: String, keys: String)] = []
  @State private var failed = false

  var body: some View {
    List {
      if failed { Text("Can't load shortcuts.") }
      ForEach(rows.indices, id: \.self) { index in
        LabeledContent(rows[index].label, value: rows[index].keys)
      }
    }
    .task(id: document.id) {
      rows = []
      failed = false
      do {
        var next: [(String, String)] = []
        for binding in try await commands.shortcuts() {
          try Task.checkCancellation()
          guard let command = try await commands.resolve(binding.commandId, document: document),
            command.visible, try await commands.refusal(command.id, document: document) == nil
          else { continue }
          next.append((command.label, shortcutLabel(binding.shortcut)))
        }
        try Task.checkCancellation()
        rows = next
      } catch {
        if !Task.isCancelled { failed = true }
      }
    }
  }
}
// snippet.end
