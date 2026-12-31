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
  @State private var failure: String?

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
      .disabled(selectedLetters == nil || failure != nil)
      if let failure { Text(failure) }
      TextEditor(text: $text, selection: $selection)
        .scrollContentBackground(.hidden)
        .foregroundStyle(.black)
        .background(.white)
    }
    .onChange(of: text) {
      sending = Task { [previous = sending, text] in
        await previous?.value
        do {
          try Task.checkCancellation()
          guard try await annotations.drafts.editingRef() == box.annotationRef else {
            failure = "Editing ended. Keep a copy of your text."
            return
          }
          try await annotations.drafts.draftContents(text, of: box.annotationRef)
          failure = nil
        } catch {
          failure = "Could not send this draft: \(error)"
        }
      }
    }
  }

  private func toggle(_ format: AnnotationTextFormat) {
    guard let letters = selectedLetters else { return }
    Task { [text] in
      do {
        // The engine has to have the text before it can format a part of it.
        await sending?.value
        try Task.checkCancellation()
        guard failure == nil, text == self.text, letters == selectedLetters,
          try await annotations.drafts.editingRef() == box.annotationRef
        else { return }
        try await annotations.drafts.setTextSelection(letters, in: box.annotationRef)
        guard text == self.text, letters == selectedLetters else { return }
        try await annotations.selection.toggle(format)
      } catch {
        failure = "Could not format this selection: \(error)"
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
