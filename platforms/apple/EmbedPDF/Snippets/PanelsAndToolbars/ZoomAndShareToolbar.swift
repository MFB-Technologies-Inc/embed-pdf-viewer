// Zoom buttons with the current level, and a button that shares the edited PDF.

import CoreTransferable
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

/// The document as a PDF, saved only when the user picks where it goes.
@MainActor @Observable
final class SharedPDF: Transferable {
  nonisolated static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .pdf) { pdf in
      try await pdf.bytes()
    }
    .suggestedFileName("Shared.pdf")
  }

  let session: PDFReaderModel.Session
  private(set) var saving = false
  private(set) var failed = false

  init(session: PDFReaderModel.Session) { self.session = session }

  private func bytes() async throws -> Data {
    guard !saving else { throw PDFError(.operationFailed, detail: "Already sharing") }
    saving = true
    defer { saving = false }
    do {
      let data = try await Task { try await session.viewer.save(session.document) }.value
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

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          if case let .ready(session) = model.phase {
            ToolbarItem {
              ReaderToolbar(session: session)
                .id(ObjectIdentifier(session.reader))
            }
          }
        }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

private struct ReaderToolbar: View {
  @State private var copy: SharedPDF
  private var session: PDFReaderModel.Session { copy.session }
  @State private var canShare = false
  @State private var permissionFailed = false
  @State private var stepFailed = false
  @State private var readFailed = false
  @State private var level: Double?

  init(session: PDFReaderModel.Session) {
    _copy = State(initialValue: SharedPDF(session: session))
  }

  var body: some View {
    HStack {
      Button("Zoom out", systemImage: "minus.magnifyingglass") { step(inward: false) }
      if let level {
        Text(level, format: .percent.precision(.fractionLength(0)))
          .monospacedDigit()
      }

      Button("Zoom in", systemImage: "plus.magnifyingglass") { step(inward: true) }
      ShareLink(item: copy, preview: SharePreview("Shared.pdf"))
        .disabled(!canShare || copy.saving)
      if permissionFailed { Text("Can’t check sharing permission.") }
      if copy.failed { Text("Couldn’t prepare PDF.") }
      if stepFailed { Text("Can’t change zoom.") }
      if readFailed { Text("Zoom unavailable.") }
    }
    .task {
      let allowed = try? await session.viewer.canDownload(session.document)
      guard !Task.isCancelled else { return }
      canShare = allowed == true
      permissionFailed = allowed == nil
    }
    .task(id: session.reader.camera) {
      let value = try? await session.viewer.pageZoom(for: session.document).zoomLevel()
      guard !Task.isCancelled else { return }
      level = value
      readFailed = value == nil
    }
  }

  private func step(inward: Bool) {
    Task {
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
