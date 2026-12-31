// Outline what's selected, and put a menu above it that goes away during a drag.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct EditingReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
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
    // Not in the page overlay: a tap there also reaches the page, which clears the selection.
    .overlayPreferenceValue(SelectedBoxKey.self) { anchors in
      GeometryReader { geometry in
        // Only while the box is in view, so that nobody deletes what they can't see.
        let visible = anchors.map { geometry[$0] }.first { geometry.frame(in: .local).intersects($0) }
        if let box = visible, let session {
          menu(for: session).offset(x: box.minX, y: max(0, box.minY - 48))
        }
      }
    }
    .task { await model.open(url) }
    .task(id: session?.document.id) { await follow() }
    .task(id: session?.document.id) { await followDrags() }
  }

  private func menu(for session: PDFReaderModel.Session) -> some View {
    HStack {
      // Only text boxes take a text style.
      if selected.allSatisfy({ $0.subtype == .freeText }) {
        Button("Bold") { edit(session) { try await $0.toggle(.bold) } }
      }
      if offersDuplicate {
        Button("Duplicate") { edit(session) { _ = try await $0.duplicate() } }
          .keyboardShortcut("d")
          // While someone types, the keys belong to the text.
          .disabled(!canDuplicate || isTyping)
      }
      Button("Turn") { edit(session) { try await $0.rotate(by: 90) } }
        .disabled(!selected.contains(where: \.canUpdate))
      Button("Delete", role: .destructive) {
        edit(session, deleting: true) { selection in
          let result = try await selection.delete()
          for failure in result.failed { print("Not deleted:", failure.error) }
        }
      }
      .disabled(!selected.allSatisfy(\.canDelete))
    }
    .buttonStyle(.bordered)
    .fixedSize()
  }

  private func edit(
    _ session: PDFReaderModel.Session, deleting: Bool = false,
    _ change: @escaping (AnnotationSelectionCapability) async throws -> Void
  ) {
    let expected = selected.map(\.annotationRef)
    Task {
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        let current = try await annotations.selected()
        guard !expected.isEmpty, current.map(\.annotationRef) == expected else { return }
        if deleting && !current.allSatisfy(\.canDelete) { return }
        try Task.checkCancellation()
        try await change(annotations.selection)
        await read(annotations)
      } catch {
        print("The edit failed:", error)
      }
    }
  }

  private func follow() async {
    selected = []
    guard let session, let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    for await event in annotations.events {
      switch event {
      case .selectionChanged, .updated, .deleted: await read(annotations)
      case let .editingChanged(ref): isTyping = ref != nil
      default: break
      }
    }
  }

  private func followDrags() async {
    isDragging = false
    guard let session, let interaction = try? await session.viewer.interaction(for: session.document)
    else { return }
    for await event in interaction.events {
      switch event {
      case .gestureStarted: isDragging = true
      case .gestureEnded, .gestureCancelled: isDragging = false
      default: break
      }
    }
  }

  private func read(_ annotations: AnnotationCapability) async {
    selected = (try? await annotations.selected()) ?? []
    canDuplicate = (try? await annotations.selection.canDuplicate()) ?? false
    // A copy of a mark on text would lie on the original, and nobody can drag it away.
    var isMovable = !selected.isEmpty
    for info in selected where isMovable { isMovable = (try? await annotations.isMovable(info.annotationRef)) ?? false }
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
