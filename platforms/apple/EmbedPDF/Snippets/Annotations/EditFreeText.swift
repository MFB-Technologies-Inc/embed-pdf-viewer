// Show an editor over a free text box while its text is being edited.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.store
@MainActor @Observable
final class TextDrafts {
  struct Draft: Identifiable {
    let revision = UUID()
    let ref: AnnotationRef
    let text: String
    var id: UUID { revision }
  }

  let session: PDFReaderModel.Session
  let annotations: AnnotationCapability

  private(set) var drafts: [AnnotationRef: Draft] = [:]
  private(set) var setAside: [Draft] = []

  func keepSeparately(_ draft: Draft) {
    guard !busy,
      drafts[draft.ref]?.revision == draft.revision
    else { return }

    setAside.append(draft)
    waiting[draft.ref] = nil
    drafts[draft.ref] = nil
    reload += 1
  }

  private(set) var busy = false
  private(set) var locked = false
  private(set) var failure: String?
  private(set) var writeFailure: String?
  private(set) var formatResult: String?

  private(set) var reload = 0
  private var waiting: [AnnotationRef: Draft] = [:]

  init(session: PDFReaderModel.Session) async throws {
    self.session = session
    annotations = try await session.viewer.annotations(for: session.document)
  }

  func binding(for box: AnnotationInfo) -> Binding<String> {
    let ref = box.annotationRef
    return Binding {
      self.drafts[ref]?.text ?? box.contents ?? ""
    } set: { text in
      self.formatResult = nil
      let normalized = text
        .replacingOccurrences(of: "\r\n", with: "\n")
        .replacingOccurrences(of: "\r", with: "\n")
      let draft = Draft(ref: ref, text: normalized)
      self.drafts[ref] = draft
      self.waiting[ref] = draft
      self.drain()
    }
  }

  private func drain() {
    guard !busy, !waiting.isEmpty else { return }
    busy = true
    Task {
      defer { busy = false }
      while let (ref, draft) = waiting.first {
        waiting[ref] = nil
        do {
          guard try await annotations.drafts.editingRef() == ref else {
            failure = "Editing ended. Review your unsaved draft."
            continue
          }
          guard drafts[ref]?.revision == draft.revision else { continue }
          try await annotations.drafts.draftContents(draft.text, of: ref)
        } catch {
          reload += 1
          failure = "Draft kept: \(error)"
        }
      }
    }
  }
}
// snippet.end

extension TextDrafts {
  func submit(
    _ operation: @escaping @MainActor () async throws -> Void
  ) {
    guard !busy else {
      failure = "Wait for typing to finish and try again."
      return
    }
    busy = true
    locked = true
    failure = nil
    writeFailure = nil
    formatResult = nil

    Task {
      defer {
        busy = false
        locked = false
        drain()
      }

      do {
        try await operation()
      } catch {
        reload += 1
        failure = "Change wasn't confirmed: \(error)"
      }
    }
  }

  func format(_ operation: @escaping @MainActor () async throws -> Void) {
    submit {
      try await operation()
      self.formatResult =
        "Formatting submitted. Typing again removes word formatting."
    }
  }

  func begin() async throws {
    let boxes = try await annotations.selected()
    guard boxes.count == 1, let box = boxes.first, box.freeText != nil else {
      throw PDFError(.notReady, detail: "Select one text box.")
    }
    try await annotations.drafts.beginTextEdit(box.annotationRef)
    guard try await annotations.drafts.editingRef() == box.annotationRef else {
      throw PDFError(.notReady, detail: "This box can't be edited.")
    }
    reload += 1
  }

  func finish(_ ref: AnnotationRef, draft: Draft?) async throws {
    guard try await annotations.drafts.editingRef() == ref
    else {
      throw PDFError(.notReady, detail: "Editing ended.")
    }

    try await annotations.drafts.endTextEdit()
    guard let draft else { return }

    try await annotations.whenSynced()

    guard try await annotations.status() == .ready,
      try await annotations.isPending(ref) == false,
      let saved = try await annotations.get(ref),
      saved.contents == draft.text
    else {
      throw PDFError(.notReady, detail: "Review your unsaved draft.")
    }

    guard drafts[ref]?.revision == draft.revision else { return }
    drafts[ref] = nil
  }

  func retry(_ opened: AnnotationInfo, draft: Draft) async throws {
    let ref = opened.annotationRef
    guard try await annotations.status() == .ready,
      try await annotations.isPending(ref) == false,
      try await annotations.drafts.editingRef() == ref,
      let box = try await annotations.get(ref), box.canUpdate,
      box.freeText != nil, box.freeText == opened.freeText, box.contents == opened.contents,
      try JSONDecoder().decode(AnnotationCommonFields.self, from: Data(box.fieldsJSON.utf8)).lockedContents != true
    else {
      throw PDFError(.notReady, detail: "Check the text box again.")
    }

    guard drafts[ref]?.revision == draft.revision else {
      throw PDFError(.notReady, detail: "The edit changed. Review your draft.")
    }
    if box.contents != draft.text {
      try await annotations.drafts.draftContents(draft.text, of: ref)
    }
    try await finish(ref, draft: draft)
  }

  func watchFailures() async {
    for await event in annotations.events {
      guard !Task.isCancelled else { return }
      if case let .writeFailed(refs, error) = event {
        if refs.contains(where: { drafts[$0] != nil }) { reload += 1 }
        writeFailure = "Couldn't save \(refs): \(error.message)"
      }
    }
  }
}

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
  @State private var reviewing = false
  @State private var readError: String?
  @State private var retry = 0
  @FocusState private var isTyping: Bool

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
      .disabled(store.locked)
      .allowsHitTesting(!store.locked)
      // Not in the page overlay: a tap there also reaches the page, which ends the edit.
      .overlayPreferenceValue(EditedBoxKey.self) { anchor in
        GeometryReader { geometry in
          if !reviewing, let edited, let anchor {
            let box = geometry[anchor]
            editor(for: edited)
              .frame(width: box.width, height: box.height)
              .offset(x: box.minX, y: box.minY)
          }
        }
      }
      .toolbar {
        Button(edited == nil ? "Edit Text" : "Done") {
          if let ref = edited?.annotationRef {
            let draft = store.drafts[ref]
            store.submit { try await store.finish(ref, draft: draft) }
          } else {
            store.submit { try await store.begin() }
          }
        }
        .disabled(store.busy)
      }
    }
    .safeAreaInset(edge: .bottom) { VStack { recovery } }
    .task(id: [store.reload, retry]) { await followEditor() }
  }

  // snippet.recovery
  @ViewBuilder private var recovery: some View {
    if edited != nil && !reviewing {
      Text("Typing removes individual word styles. Format words after typing.")
        .font(.caption)
        .fixedSize(horizontal: false, vertical: true)
    }
    if !store.drafts.isEmpty {
      DisclosureGroup("\(store.drafts.count) unconfirmed drafts") {
        ScrollView {
          ForEach(Array(store.drafts.values)) { draft in
            VStack(alignment: .leading) {
              Text(String(describing: draft.ref))
              Text(draft.text).textSelection(.enabled)
              Text("Reopen the box to submit this text.")
              Button("Keep Separately From the PDF") {
                store.keepSeparately(draft)
              }
              .disabled(store.busy || edited?.annotationRef == draft.ref)
            }
          }
        }
        .frame(maxHeight: 160)
      }
    }

    if !store.setAside.isEmpty {
      DisclosureGroup("\(store.setAside.count) drafts kept outside the PDF") {
        ScrollView {
          ForEach(store.setAside) { draft in
            Text(String(describing: draft.ref))
            Text(draft.text).textSelection(.enabled)
          }
        }
        .frame(maxHeight: 160)
      }
    }
    if let error = store.writeFailure ?? store.failure {
      Text(error)
    } else if let result = store.formatResult {
      Text(result)
    }
    if let readError {
      Text(readError)
      Button("Retry") { retry += 1 }.disabled(store.busy)
    }
    if reviewing, let box = edited, let draft = store.drafts[box.annotationRef] {
      ScrollView {
        Text("Text when opened: \(box.contents ?? "")")
        Text("Your draft: \(draft.text)").textSelection(.enabled)
      }.frame(maxHeight: 120)
      if box.contents != draft.text {
        Text("Use My Draft replaces the text and removes individual word styles.")
          .font(.caption)
          .fixedSize(horizontal: false, vertical: true)
      }
      Button(box.contents == draft.text ? "Confirm Text" : "Use My Draft") {
        store.submit { try await store.retry(box, draft: draft) }
      }
      .disabled(store.busy)
    }
  }
  // snippet.end

  private func followEditor() async {
    let events = store.annotations.events
    if readError != nil {
      do { try await store.annotations.refresh() } catch {
        if !Task.isCancelled { readError = String(describing: error) }
        return
      }
    }
    await showEditor()
    for await event in events {
      guard !Task.isCancelled else { return }
      if case .editingChanged = event { await showEditor() }
    }
  }

  private func showEditor() async {
    guard !Task.isCancelled else { return }
    edited = nil
    readError = nil
    let annotations = store.annotations
    do {
      guard let ref = try await annotations.drafts.editingRef() else { return }
      try await annotations.whenSynced()
      guard try await annotations.status() == .ready, let box = try await annotations.get(ref),
        box.freeText != nil else { throw PDFError(.notReady, detail: "Text box unavailable.") }
      guard try await annotations.drafts.editingRef() == ref, !Task.isCancelled else { return }
      reviewing = store.drafts[ref] != nil
      edited = box
    } catch {
      if !Task.isCancelled { readError = String(describing: error) }
    }
  }

  // snippet.reader
  private func editor(for box: AnnotationInfo) -> some View {
    return TextEditor(text: store.binding(for: box))
      .focused($isTyping)
      .scrollContentBackground(.hidden)
      .foregroundStyle(.black)
      .background(.white)
      .onAppear { isTyping = true }
      .disabled(store.locked)
      .id(box.annotationRef)
  }
  // snippet.end
}

private struct EditedBoxKey: PreferenceKey {
  static var defaultValue: Anchor<CGRect>? { nil }
  static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
    value = value ?? nextValue()
  }
}
