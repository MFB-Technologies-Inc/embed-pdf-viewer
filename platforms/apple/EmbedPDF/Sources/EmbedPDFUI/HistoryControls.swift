import SwiftUI

/// Undo and redo buttons over a `HistoryModel`.
///
/// Each button shows the model's title, such as "Undo" or a translated
/// description of the step, and is disabled when there's nothing to undo or
/// redo, or while a step is being submitted. Command-Z undoes and
/// Shift-Command-Z redoes. The model's `error` and `notice` show below the
/// buttons. At accessibility text sizes the buttons stack vertically.
///
/// The controls run the model's `task()`. Don't also run `task()` for a
/// model you give to them: a second `task()` on one model supersedes the
/// first.
///
/// Add the controls to a reader's toolbar.
///
/// @Snippet(path: "EmbedPDF/Snippets/Reference/ReaderComponents", slice: "historyControls")
@MainActor
public struct HistoryControls: View {
  let model: HistoryModel
  @Environment(\.dynamicTypeSize) private var dynamicTypeSize

  /// Creates the controls over a model.
  ///
  /// - Parameter model: The model whose state the buttons show and whose
  ///   `HistoryModel.undo()` and `HistoryModel.redo()` they call.
  public init(model: HistoryModel) { self.model = model }

  public var body: some View {
    let buttons = dynamicTypeSize.isAccessibilitySize
      ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8))
      : AnyLayout(HStackLayout())
    VStack(alignment: .leading, spacing: 4) {
      buttons {
        Button(model.undoTitle, systemImage: "arrow.uturn.backward") { Task { await model.undo() } }
          .disabled(!model.canUndo || model.submitting)
          .keyboardShortcut("z", modifiers: .command)
          .accessibilityIdentifier("historyUndo")
        Button(model.redoTitle, systemImage: "arrow.uturn.forward") { Task { await model.redo() } }
          .disabled(!model.canRedo || model.submitting)
          .keyboardShortcut("z", modifiers: [.command, .shift])
          .accessibilityIdentifier("historyRedo")
      }
      if let error = model.error {
        Text(error.detail).font(.caption).foregroundStyle(.red)
          .accessibilityIdentifier("historyError")
      }
      if let notice = model.notice { Text(notice).font(.caption).foregroundStyle(.secondary) }
    }
    .task(id: ObjectIdentifier(model)) { await model.task() }
  }
}
