// Show an editor over a free text box while its text is being edited.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct FreeTextReaderScreen: View {
  let data: Data
  @State private var model = PDFReaderModel()
  @State private var annotations: AnnotationCapability?
  @State private var edited: AnnotationInfo?
  @State private var text = ""
  /// The latest text on its way to the viewer.
  @State private var sending: Task<Void, Never>?
  @FocusState private var isTyping: Bool

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model) { page, session in
        // Marks where the box is. The editor itself goes over the reader, below.
        if let edited, edited.page == page.page, let info = session.pageInfo(for: page) {
          let box = page.localRect(edited.rect, info: info)
          Color.clear
            .frame(width: box.width, height: box.height)
            .anchorPreference(key: EditedBoxKey.self, value: .bounds) { $0 }
            .offset(x: box.minX, y: box.minY)
            .allowsHitTesting(false)
        }
      }
      // Not in the page overlay: a tap there also reaches the page, which ends the edit.
      .overlayPreferenceValue(EditedBoxKey.self) { anchor in
        GeometryReader { geometry in
          if let edited, let anchor {
            let box = geometry[anchor]
            editor(for: edited)
              .frame(width: box.width, height: box.height)
              .offset(x: box.minX, y: box.minY)
          }
        }
      }
      .toolbar {
        if edited == nil {
          Button("Edit Text") { Task { await editSelected() } }
        } else {
          Button("Done") {
            Task {
              await sending?.value
              try? await annotations?.drafts.endTextEdit()
            }
          }
        }
      }
    }
    .task { await model.open(data) }
    .task(id: session?.document.id) {
      edited = nil
      annotations = nil
      guard let session else { return }
      guard let capability = try? await session.viewer.annotations(for: session.document) else { return }
      annotations = capability
      // The freeText tool, beginTextEdit(_:) and a tap outside the box all report here.
      for await event in capability.events {
        guard case let .editingChanged(ref) = event else { continue }
        if let ref, let info = try? await capability.get(ref) {
          text = info.contents ?? ""
          edited = info
        } else {
          edited = nil
        }
      }
    }
  }

  private func editor(for edited: AnnotationInfo) -> some View {
    TextEditor(text: $text)
      .focused($isTyping)
      // Opaque: the page image under the editor still shows the text.
      .scrollContentBackground(.hidden)
      .foregroundStyle(.black)
      .background(.white)
      .onAppear { isTyping = true }
      .onChange(of: text) {
        // One after the other, so an older text can't land on a newer one.
        sending = Task { [previous = sending, text] in
          await previous?.value
          try? await annotations?.drafts.draftContents(text, of: edited.annotationRef)
        }
      }
      .id(edited.annotationRef)
  }

  private func editSelected() async {
    guard let annotations, let selected = try? await annotations.selected().first,
      selected.subtype == .freeText
    else { return }
    try? await annotations.drafts.beginTextEdit(selected.annotationRef)
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}

private struct EditedBoxKey: PreferenceKey {
  static var defaultValue: Anchor<CGRect>? { nil }
  static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
    value = value ?? nextValue()
  }
}
