// Show an editor over a free text box while its text is being edited.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.store
@MainActor @Observable
final class TextDrafts {
  struct Draft {
    let revision = UUID()
    let text: String
    var refused = false
  }

  let session: PDFReaderModel.Session
  let annotations: AnnotationCapability
  private(set) var drafts: [AnnotationRef: Draft] = [:]
  var failure: String?

  init(session: PDFReaderModel.Session) async throws {
    self.session = session
    annotations = try await session.viewer.annotations(for: session.document)
  }

  func binding(for box: AnnotationInfo, send: @escaping (Draft) -> Void) -> Binding<String> {
    let ref = box.annotationRef
    return Binding {
      self.drafts[ref]?.text ?? box.contents ?? ""
    } set: { text in
      let draft = Draft(text: text)
      self.drafts[ref] = draft
      send(draft)
    }
  }

  // Run from the document root, even when no editor is on screen.
  func watchFailures() async {
    for await event in annotations.events {
      guard !Task.isCancelled else { return }
      if case let .writeFailed(refs, error) = event {
        for ref in refs { drafts[ref]?.refused = true }
        failure = "Couldn't save \(refs): \(error.message)"
      }
    }
  }

  func finish(_ ref: AnnotationRef, draft: Draft?) async throws {
    try Task.checkCancellation()
    guard try await annotations.drafts.editingRef() == ref else { return }
    try Task.checkCancellation()
    try await annotations.drafts.endTextEdit()
    guard let draft else { return }
    try Task.checkCancellation()
    try await annotations.whenSynced()
    guard try await annotations.status() == .ready, try await annotations.isPending(ref) == false,
      let saved = try await annotations.get(ref), saved.contents == draft.text
    else { throw PDFError(.notReady, detail: "The text is still unconfirmed.") }
    try Task.checkCancellation()
    guard drafts[ref]?.revision == draft.revision, drafts[ref]?.refused == false else { return }
    drafts[ref] = nil
  }
}
// snippet.end

// snippet.reader
struct FreeTextReaderScreen: View {
  let model: PDFReaderModel
  let store: TextDrafts
  var body: some View {
    if case let .ready(session) = model.phase, session.reader === store.session.reader {
      EditorOverlay(model: model, store: store)
        .id(ObjectIdentifier(store))
        .task(id: ObjectIdentifier(store)) { await store.watchFailures() }
    }
  }
}

private struct EditorOverlay: View {
  let model: PDFReaderModel
  let store: TextDrafts
  @State private var edited: AnnotationInfo?
  @State private var work: Work?
  @State private var next: Work?
  @FocusState private var isTyping: Bool

  private struct Work {
    let id = UUID()
    let locksEditor: Bool
    let run: @MainActor () async throws -> Void
  }

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model) { page, session in
        // Marks where the box is. The editor itself goes over the reader, below.
        if session.reader === store.session.reader, let edited, edited.page == page.page, let info = session.pageInfo(for: page) {
          let box = page.localRect(edited.rect, info: info)
          Color.clear
            .frame(width: box.width, height: box.height)
            .anchorPreference(key: EditedBoxKey.self, value: .bounds) { $0 }
            .offset(x: box.minX, y: box.minY)
            .allowsHitTesting(false)
        }
      }
      .disabled(work?.locksEditor == true)
      .allowsHitTesting(work?.locksEditor != true)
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
        Button(edited == nil ? "Edit Text" : "Done") {
          let annotations = store.annotations
          if let ref = edited?.annotationRef {
            let draft = store.drafts[ref]
            submit { try await store.finish(ref, draft: draft) }
          } else {
            submit {
              let boxes = try await annotations.selected()
              guard boxes.count == 1, let box = boxes.first, box.freeText != nil else { return }
              try Task.checkCancellation()
              try await annotations.drafts.beginTextEdit(box.annotationRef)
            }
          }
        }
        .disabled(work != nil)
      }
      if let failure = store.failure { Text(failure) }
    }
    .task(id: ObjectIdentifier(store)) { await followEditor() }
    .task(id: work?.id) { [work] in
      // Send one revision at a time. Only the newest waiting revision needs sending.
      guard let work, work.id == self.work?.id else { return }
      do {
        try Task.checkCancellation()
        try await work.run()
      } catch {
        if !Task.isCancelled { store.failure = String(describing: error) }
      }
      guard !Task.isCancelled else { return }
      self.work = next
      next = nil
    }
    .onDisappear {
      work = nil
      next = nil
    }
  }

  private func followEditor() async {
    let events = store.annotations.events
    await showEditor()
    for await event in events {
      if case .editingChanged = event { await showEditor() }
    }
  }

  private func showEditor() async {
    guard !Task.isCancelled else { return }
    edited = nil
    let annotations = store.annotations
    do {
      guard let ref = try await annotations.drafts.editingRef() else { return }
      try await annotations.whenSynced()
      guard try await annotations.status() == .ready, let box = try await annotations.get(ref),
        box.freeText != nil else { throw PDFError(.notReady, detail: "Text box unavailable.") }
      guard try await annotations.drafts.editingRef() == ref, !Task.isCancelled else { return }
      edited = box
    } catch {
      if !Task.isCancelled { store.failure = String(describing: error) }
    }
  }

  private func submit(_ run: @escaping @MainActor () async throws -> Void) {
    guard work == nil else { return }
    work = Work(locksEditor: true, run: run)
  }

  private func editor(for box: AnnotationInfo) -> some View {
    let annotations = store.annotations
    let ref = box.annotationRef
    let text = store.binding(for: box) { draft in
      let send = Work(locksEditor: false) {
        guard try await annotations.drafts.editingRef() == ref,
          store.drafts[ref]?.revision == draft.revision else { return }
        try Task.checkCancellation()
        try await annotations.drafts.draftContents(draft.text, of: ref)
      }
      if work == nil { work = send } else { next = send }
    }
    return TextEditor(text: text)
      .focused($isTyping)
      .scrollContentBackground(.hidden)
      .foregroundStyle(.black)
      .background(.white)
      .onAppear { isTyping = true }
      .disabled(work?.locksEditor == true)
      .id(ref)
  }
}

private struct EditedBoxKey: PreferenceKey {
  static var defaultValue: Anchor<CGRect>? { nil }
  static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
    value = value ?? nextValue()
  }
}
// snippet.end
