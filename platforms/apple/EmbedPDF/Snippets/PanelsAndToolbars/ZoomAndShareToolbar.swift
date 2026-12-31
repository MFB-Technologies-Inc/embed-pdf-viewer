// Zoom buttons with the current level, and a button that shares the edited PDF.

import CoreTransferable
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

/// The document as a PDF, saved when the system requests the transfer data.
@MainActor @Observable
final class SharedPDF: Transferable {
  nonisolated static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .pdf) { pdf in
      try await pdf.bytes()
    }
    .suggestedFileName("Shared.pdf")
  }

  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  private(set) var saving = false
  private(set) var failed = false

  init(model: PDFReaderModel, session: PDFReaderModel.Session) {
    self.model = model
    self.session = session
  }

  var current: Bool {
    guard case let .ready(now) = model.phase else { return false }
    return now.reader === session.reader
  }

  private func bytes() async throws -> Data {
    try Task.checkCancellation()
    guard current, !saving else {
      throw PDFError(.invalidState, detail: "Check the open document and pending share.")
    }
    saving = true
    defer { saving = false }

    do {
      let data = try await Task { @MainActor in
        guard current,
          try await session.viewer.canDownload(session.document),
          current else { throw CancellationError() }
        return try await session.viewer.save(session.document)
      }.value

      try Task.checkCancellation()
      guard current else { throw CancellationError() }
      failed = false
      return data
    } catch {
      failed = true
      throw error
    }
  }
}

struct ToolbarReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @State private var copy: SharedPDF?

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          if let copy, copy.current {
            ToolbarItem {
              ReaderToolbar(copy: copy)
                .id(ObjectIdentifier(copy.session.reader))
            }
          }
        }
    }
    .onChange(of: session.map { ObjectIdentifier($0.reader) }, initial: true) {
      guard let session else {
        copy = nil
        return
      }
      if copy?.session.reader !== session.reader {
        copy = SharedPDF(model: model, session: session)
      }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

private struct ReaderToolbar: View {
  let copy: SharedPDF
  private var session: PDFReaderModel.Session { copy.session }
  @State private var canShare = false
  @State private var permissionFailed = false
  @State private var stepFailed = false
  @State private var stepping = false

  var body: some View {
    HStack {
      Button("Zoom out", systemImage: "minus.magnifyingglass") { step(inward: false) }
      if let level = session.reader.camera?.zoom {
        Text(level, format: .percent.precision(.fractionLength(0)))
          .monospacedDigit()
      } else {
        Text("Zoom unavailable.")
      }

      Button("Zoom in", systemImage: "plus.magnifyingglass") { step(inward: true) }
      ShareLink(item: copy, preview: SharePreview("Shared.pdf"))
        .disabled(!canShare || !copy.current || copy.saving)
      if permissionFailed { Text("Can’t check sharing permission.") }
      if copy.failed { Text("Couldn’t prepare PDF.") }
      if stepFailed { Text("Can’t change zoom.") }
    }
    .task {
      let allowed = try? await session.viewer.canDownload(session.document)
      guard !Task.isCancelled else { return }
      canShare = allowed == true
      permissionFailed = allowed == nil
    }
  }

  private func step(inward: Bool) {
    guard !stepping else { return }
    stepping = true
    Task {
      defer { stepping = false }
      do {
        let zoom = try await session.viewer.pageZoom(for: session.document)
        let available = try await (inward ? zoom.canZoomIn() : zoom.canZoomOut())
        guard available else { stepFailed = true; return }
        if inward { try await zoom.zoomIn() } else { try await zoom.zoomOut() }
        stepFailed = false
      } catch {
        stepFailed = true
      }
    }
  }
}
