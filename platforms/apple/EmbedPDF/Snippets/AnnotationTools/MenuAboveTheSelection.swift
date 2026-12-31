// Outline what's selected, and put a menu above it that goes away during a drag.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.lock
@MainActor @Observable
final class ReaderEdits {
  let url: URL
  let model = PDFReaderModel()
  init(url: URL) { self.url = url }

  private(set) var busy = false
  private var pending: Task<Void, Never>?
  private var submitted = false
  var visible = false

  func perform(_ edit: @escaping @MainActor (_ submit: @MainActor () throws -> Void) async -> Void) {
    guard visible, !busy else { return }
    busy = true
    pending = Task {
      defer {
        pending = nil
        submitted = false
        busy = false
      }
      await edit {
        try Task.checkCancellation()
        self.submitted = true
      }
    }
  }

  func cancelPending() {
    visible = false
    if !submitted { pending?.cancel() }
  }
}
// snippet.end

struct EditingReaderScreen<Controls: View>: View {
  let edits: ReaderEdits
  @ViewBuilder let controls: (PDFReaderModel.Session) -> Controls

  var body: some View {
    EditingReader(edits: edits, controls: controls)
      .id(ObjectIdentifier(edits))
  }
}

private struct EditingReader<Controls: View>: View {
  let edits: ReaderEdits
  let controls: (PDFReaderModel.Session) -> Controls
  private var model: PDFReaderModel { edits.model }
  @State private var revision = 0
  @State private var selected: [AnnotationInfo] = []
  @State private var offersDuplicate = false
  @State private var canDuplicate = false
  @State private var isDragging = false
  @State private var isTyping = false

  var body: some View {
    PDFReaderView(
      model: model,
      pageOverlay: { page, session in
        ZStack(alignment: .topLeading) {
          Color.clear
          if let info = session.pageInfo(for: page) {
            let boxes = selected.filter { $0.page == page.page }.map { page.localRect($0.rect, info: info) }
            ForEach(boxes.indices, id: \.self) { index in
              Rectangle().stroke(.tint, lineWidth: 1)
                .frame(width: boxes[index].width, height: boxes[index].height)
                .offset(x: boxes[index].minX, y: boxes[index].minY)
            }
            // The outlines are a picture: a drag has to reach the tool under them.
            .allowsHitTesting(false)
            if let first = boxes.first, !isDragging {
              // Marks the box around everything selected on the page. The menu goes over the reader, below.
              let all = boxes.dropFirst().reduce(first) { $0.union($1) }
              Color.clear
                .frame(width: all.width, height: all.height)
                .anchorPreference(key: SelectedBoxKey.self, value: .bounds) { [$0] }
                .offset(x: all.minX, y: all.minY)
                .allowsHitTesting(false)
            }
          }
        }
      }
    )
    // snippet.menu
    .allowsHitTesting(!edits.busy)
    .disabled(edits.busy)
    // Not in the page overlay: a tap there also reaches the page, which clears the selection.
    .overlayPreferenceValue(SelectedBoxKey.self) { anchors in
      GeometryReader { geometry in
        // Show the menu only while the box is in view.
        let visible = anchors.map { geometry[$0] }.first { geometry.frame(in: .local).intersects($0) }
        if let box = visible, let session {
          menu(for: session).disabled(edits.busy).offset(x: box.minX, y: max(0, box.minY - 48))
        }
      }
    }
    .safeAreaInset(edge: .bottom) {
      if let session {
        controls(session).id(session.document.id).disabled(edits.busy)
      }
    }
    // snippet.end
    .task {
      guard case .idle = model.phase else { return }
      await model.open(edits.url)
    }
    .task(id: session?.document.id) { await follow() }
    .task(id: session?.document.id) { await followDrags() }
    .onAppear { edits.visible = true }
    .onDisappear { edits.cancelPending() }
  }

  private func menu(for session: PDFReaderModel.Session) -> some View {
    let expected = selected.map(\.annotationRef)
    return HStack {
      // Only text boxes take a text style.
      if selected.allSatisfy({ $0.subtype == .freeText }) {
        Button("Bold") { edit(session, expected) { try await $0.toggle(.bold) } }
      }
      if offersDuplicate {
        Button("Duplicate") {
          edit(session, expected, duplicating: true) { selection in
            let result = try await selection.duplicate()
            if result.annotations.count != expected.count { print("Check the copies") }
          }
        }
          .keyboardShortcut("d")
          // While someone types, the keys belong to the text.
          .disabled(!canDuplicate || isTyping)
      }
      Button("Turn") { edit(session, expected) { try await $0.rotate(by: 90) } }
        .disabled(!selected.contains(where: \.canUpdate))
    }
    .buttonStyle(.bordered)
    .fixedSize()
  }

  private func edit(
    _ session: PDFReaderModel.Session, _ expected: [AnnotationRef],
    duplicating: Bool = false,
    _ change: @escaping @MainActor (AnnotationSelectionCapability) async throws -> Void
  ) {
    guard !expected.isEmpty, !isDragging, expected == selected.map(\.annotationRef) else { return }
    edits.perform { submit in
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        if duplicating {
          guard try await annotations.selection.canDuplicate(),
            try await annotations.drafts.editingRef() == nil else {
            await read(annotations, in: session)
            return
          }
        }
        if try await annotations.selection.refs() == expected, self.session?.document.id == session.document.id {
          try submit()
          try await change(annotations.selection)
        }
      } catch {
        if !Task.isCancelled { print("The edit failed:", error) }
      }
      await refresh(session)
    }
  }

  private func refresh(_ session: PDFReaderModel.Session) async {
    if let annotations = try? await session.viewer.annotations(for: session.document) {
      await read(annotations, in: session)
    } else if !Task.isCancelled {
      selected = []
    }
  }

  private func follow() async {
    selected = []
    guard let session, let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let events = annotations.events
    await read(annotations, in: session)
    for await event in events {
      guard !Task.isCancelled else { return }
      switch event {
      case .selectionChanged, .updated, .deleted, .editingChanged, .resynced:
        await read(annotations, in: session)
      default: break
      }
    }
  }

  private func followDrags() async {
    isDragging = false
    guard let session, let interaction = try? await session.viewer.interaction(for: session.document)
    else { return }
    for await event in interaction.events {
      guard !Task.isCancelled else { return }
      switch event {
      case .gestureStarted: isDragging = true
      case .gestureEnded, .gestureCancelled: isDragging = false
      default: break
      }
    }
  }

  private func read(_ annotations: AnnotationCapability, in session: PDFReaderModel.Session) async {
    guard !Task.isCancelled else { return }
    revision += 1
    let ticket = revision
    let selected = (try? await annotations.selected()) ?? []
    let canDuplicate = (try? await annotations.selection.canDuplicate()) ?? false
    // A copy of a mark on text would lie on the original, and nobody can drag it away.
    var isMovable = !selected.isEmpty
    for info in selected where isMovable { isMovable = (try? await annotations.isMovable(info.annotationRef)) ?? false }
    let typing = (try? await annotations.drafts.editingRef()) != nil
    guard !Task.isCancelled, ticket == revision, self.session?.document.id == session.document.id else { return }
    self.selected = selected
    self.canDuplicate = canDuplicate
    isTyping = typing
    offersDuplicate = isMovable
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}

private struct SelectedBoxKey: PreferenceKey {
  // One box per page. The first one in view gets the menu.
  static var defaultValue: [Anchor<CGRect>] { [] }
  static func reduce(value: inout [Anchor<CGRect>], nextValue: () -> [Anchor<CGRect>]) { value += nextValue() }
}
