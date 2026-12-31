// An editor for the box being typed in, with buttons and shortcuts that format the selected letters.

import EmbedPDF
import SwiftUI

/// Use the document's draft binding and the reader's serial submit function.
@available(iOS 18, macOS 15, *)
struct FormattingEditor: View {
  let annotations: AnnotationCapability
  let box: AnnotationInfo
  @Binding var text: String
  let busy: Bool
  let submit: (@escaping @MainActor () async throws -> Void) -> Void
  @State private var selection: TextSelection?

  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Button("Bold") { toggle(.bold) }.keyboardShortcut("b")
        Button("Italic") { toggle(.italic) }.keyboardShortcut("i")
        Button("Underline") { toggle(.underline) }.keyboardShortcut("u")
      }
      .disabled(busy || selectedLetters == nil)
      TextEditor(text: $text, selection: $selection)
        .scrollContentBackground(.hidden)
        .foregroundStyle(.black)
        .background(.white)
    }
    .onDisappear { selection = nil }
  }

  private func toggle(_ format: AnnotationTextFormat) {
    guard !busy, let letters = selectedLetters else { return }
    let ref = box.annotationRef
    submit { [text] in
      guard try await annotations.status() == .ready, try await annotations.drafts.editingRef() == ref,
        let current = try await annotations.get(ref), current.contents == text
      else { throw PDFError(.notReady, detail: "Check the draft before formatting.") }
      try Task.checkCancellation()
      try await annotations.drafts.setTextSelection(letters, in: ref)
      try Task.checkCancellation()
      guard try await annotations.drafts.editingRef() == ref,
        try await annotations.selection.refs() == [ref],
        try await annotations.get(ref)?.contents == text,
        text == self.text, letters == selectedLetters
      else { return }
      try Task.checkCancellation()
      try await annotations.selection.toggle(format)
    }
  }

  /// In UTF-16 units. `nil` for a bare cursor, where typing stays plain.
  private var selectedLetters: Range<Int>? {
    guard case let .selection(range)? = selection?.indices, !range.isEmpty, range.upperBound <= text.endIndex
    else { return nil }
    return Range(NSRange(range, in: text))
  }
}
