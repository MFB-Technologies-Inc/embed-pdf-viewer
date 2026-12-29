// An editor for the box being typed in, with buttons and shortcuts that format the selected letters.

import EmbedPDF
import SwiftUI

/// Show it over the box `.editingChanged` names, as the editor above. Give it `.id(box.annotationRef)`.
@available(iOS 18, macOS 15, *)
struct FormattingEditor: View {
  let annotations: AnnotationCapability
  let box: AnnotationInfo
  @State private var text: String
  @State private var selection: TextSelection?
  /// The latest text on its way to the viewer.
  @State private var sending: Task<Void, Never>?

  init(annotations: AnnotationCapability, box: AnnotationInfo) {
    self.annotations = annotations
    self.box = box
    _text = State(initialValue: box.contents ?? "")
  }

  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Button("Bold") { toggle(.bold) }.keyboardShortcut("b")
        Button("Italic") { toggle(.italic) }.keyboardShortcut("i")
        Button("Underline") { toggle(.underline) }.keyboardShortcut("u")
      }
      TextEditor(text: $text, selection: $selection)
        .scrollContentBackground(.hidden)
        .foregroundStyle(.black)
        .background(.white)
    }
    .onChange(of: text) {
      sending = Task { [previous = sending, text] in
        await previous?.value
        try? await annotations.drafts.draftContents(text, of: box.annotationRef)
      }
    }
  }

  private func toggle(_ format: AnnotationTextFormat) {
    guard let letters = selectedLetters else { return }
    Task {
      do {
        // The engine has to have the text before it can format a part of it.
        await sending?.value
        try await annotations.drafts.setTextSelection(letters, in: box.annotationRef)
        try await annotations.selection.toggle(format)
      } catch {
        print("The change was refused:", error)
      }
    }
  }

  /// In UTF-16 units. `nil` for a bare cursor, where a format does nothing.
  private var selectedLetters: Range<Int>? {
    guard case let .selection(range)? = selection?.indices, !range.isEmpty, range.upperBound <= text.endIndex
    else { return nil }
    return Range(NSRange(range, in: text))
  }
}
