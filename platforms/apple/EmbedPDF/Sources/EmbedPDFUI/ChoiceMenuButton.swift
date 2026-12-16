#if os(iOS)
  import EmbedPDF
  import SwiftUI
  import UIKit

  /// A clear button that opens a menu of a dropdown's options and says each
  /// time it does.
  ///
  /// SwiftUI's `Menu` doesn't: on iOS 26.5, 26.7.3 and 27.3 a `TapGesture`
  /// beside it never fired, so the widget's action never ran. UIKit sends
  /// `.menuActionTriggered` when the menu opens, after a tap or a hold.
  ///
  /// The view carries its own accessibility, because the button is the element
  /// VoiceOver finds.
  struct ChoiceMenuButton: UIViewRepresentable {
    let label: String
    let hint: String?
    let options: [FormChoiceOption]
    let selected: [String]
    /// The chosen options' labels, read as the button's value.
    let value: String
    let onOpen: () -> Void
    let onSelect: (String) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> UIButton {
      let button = UIButton(type: .custom)
      button.showsMenuAsPrimaryAction = true
      let coordinator = context.coordinator
      button.addAction(
        UIAction { [weak coordinator] _ in coordinator?.shown.onOpen() }, for: .menuActionTriggered)
      button.menu = coordinator.menu()
      return button
    }

    func updateUIView(_ button: UIButton, context: Context) {
      let coordinator = context.coordinator
      let previous = coordinator.shown
      coordinator.shown = self
      // Only when it changed: the box is read again while its menu is open,
      // after the action has run.
      if previous.options != options || previous.selected != selected { button.menu = coordinator.menu() }
      button.accessibilityLabel = label
      button.accessibilityHint = hint
      button.accessibilityValue = value
    }

    /// Takes the size it is offered; a button with no title has none of its own.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIButton, context: Context) -> CGSize? {
      proposal.replacingUnspecifiedDimensions()
    }

    @MainActor
    final class Coordinator {
      /// What the button shows now, so an action runs the newest closures.
      var shown: ChoiceMenuButton

      init(_ shown: ChoiceMenuButton) { self.shown = shown }

      func menu() -> UIMenu {
        UIMenu(
          children: shown.options.map { option in
            UIAction(title: option.label, state: shown.selected.contains(option.value) ? .on : .off) {
              [weak self] _ in self?.shown.onSelect(option.value)
            }
          })
      }
    }
  }
#endif
