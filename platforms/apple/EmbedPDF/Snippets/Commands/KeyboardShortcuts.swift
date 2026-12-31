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
      .task {
        guard case .idle = model.phase else { return }
        await model.open(url)
      }
  }
}

private struct ReaderKeys: ViewModifier {
  let model: PDFReaderModel

  @ViewBuilder func body(content: Content) -> some View {
    if case let .ready(session) = model.phase {
      content.modifier(SessionKeys(session: session)).id(ObjectIdentifier(session.reader))
    } else {
      content
    }
  }
}

@MainActor @Observable
private final class KeyCommands {
  private(set) var running = false
  private(set) var failure: String?

  func run(_ match: CommandShortcutMatch, using commands: CommandsCapability, for document: DocumentInfo) {
    guard !running else { return }
    if let refusal = match.refusal { failure = refusal.message; return }
    running = true
    Task {
      defer { running = false }
      do {
        switch try await commands.execute(match.commandId, document: document) {
        case .executed: failure = nil
        case .rejected: failure = "Command unavailable."
        }
      } catch {
        failure = "Check the document before trying again."
      }
    }
  }
}

private struct SessionKeys: ViewModifier {
  let session: PDFReaderModel.Session
  @FocusState private var focused: Bool
  @State private var send: AsyncStream<CommandKeyStroke>.Continuation?
  @State private var actions = KeyCommands()
  @State private var stopped = false

  func body(content: Content) -> some View {
    content
      .focusable()
      .focused($focused)
      .onAppear { focused = true }
      .onKeyPress(phases: .down) { press in
        guard focused, let send else { return .ignored }
        if !actions.running { send.yield(CommandKeyStroke(press)) }
        return .handled
      }
      .overlay(alignment: .bottom) {
        if stopped { Text("Shortcuts unavailable.") }
        else if let failure = actions.failure { Text(failure) }
      }
      .task(id: focused) {
        send = nil
        guard focused else { return }
        do {
          let commands = try await session.viewer.commands()
          try Task.checkCancellation()
          let (keys, sender) = AsyncStream.makeStream(
            of: CommandKeyStroke.self, bufferingPolicy: .bufferingNewest(0))
          send = sender
          stopped = false
          defer { sender.finish() }
          for await stroke in keys {
            guard focused, !Task.isCancelled else { break }
            let match = try await commands.matchStroke(stroke, isMac: true)
            guard focused, !Task.isCancelled else { break }
            if let match { actions.run(match, using: commands, for: session.document) }
          }
        } catch {
          if !Task.isCancelled { send = nil; stopped = true }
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
  let session: PDFReaderModel.Session
  private struct Row: Equatable {
    let label: String
    let keys: String
  }
  @State private var rows: [Row] = []
  @State private var failed = false

  var body: some View {
    List {
      if failed { Text("Can't load shortcuts.") }
      ForEach(rows.indices, id: \.self) { index in
        LabeledContent(rows[index].label, value: rows[index].keys)
      }
    }
    .task(id: ObjectIdentifier(session.reader)) {
      rows = []
      failed = false
      let revisions = session.viewer.observeStateRevisions()
      do {
        let commands = try await session.viewer.commands()
        let document = session.document
        @MainActor func refresh() async throws {
          var next: [Row] = []
          for binding in try await commands.shortcuts() {
            try Task.checkCancellation()
            guard let command = try await commands.resolve(binding.commandId, document: document),
              command.visible, try await commands.refusal(command.id, document: document) == nil
            else { continue }
            next.append(Row(label: command.label, keys: shortcutLabel(binding.shortcut)))
          }
          try Task.checkCancellation()
          if rows != next { rows = next }
        }
        try await refresh()
        for await _ in revisions { try await refresh() }
      } catch {
        if !Task.isCancelled { rows = []; failed = true }
      }
    }
  }
}
// snippet.end
