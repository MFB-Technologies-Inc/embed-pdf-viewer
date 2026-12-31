// Ask the user for a file when a tap with the stamp or attachment tool needs one.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

@MainActor @Observable
final class PlacedFilePicker: AnnotationFilePicker {
  private(set) var requestID: UUID?
  private var active = true
  var isPresented = false
  var problem: String?
  private(set) var types: [UTType] = [.item]
  private var answer: CheckedContinuation<AnnotationPickedFile?, Never>?

  // snippet.pick
  func pick(request: AnnotationFilePromptRequest) async -> AnnotationPickedFile? {
    guard active, answer == nil, !Task.isCancelled else { return nil }
    // The stamp tool accepts `image/png,image/jpeg,application/pdf`; an attachment takes any file.
    types = request.accept?.split(separator: ",").compactMap { UTType(mimeType: String($0)) } ?? [.item]
    let id = UUID()
    let file: AnnotationPickedFile? = await withTaskCancellationHandler {
      await withCheckedContinuation { continuation in
        guard !Task.isCancelled else {
          continuation.resume(returning: nil)
          return
        }
        requestID = id
        answer = continuation
        isPresented = true
      }
    } onCancel: {
      Task { @MainActor in self.finish(nil, for: id) }
    }
    return Task.isCancelled ? nil : file
  }
  // snippet.end

  func stop() {
    active = false
    if let requestID { finish(nil, for: requestID) }
  }

  func finish(_ url: URL?, for id: UUID, error: Error? = nil) {
    guard requestID == id, let answer else { return }
    self.answer = nil
    requestID = nil
    isPresented = false
    if let error { problem = error.localizedDescription }
    var file: AnnotationPickedFile?
    if let url {
      let scoped = url.startAccessingSecurityScopedResource()
      defer { if scoped { url.stopAccessingSecurityScopedResource() } }
      let type = UTType(filenameExtension: url.pathExtension)?.preferredMIMEType
      do {
        file = AnnotationPickedFile(bytes: try Data(contentsOf: url), name: url.lastPathComponent, mimeType: type)
      } catch {
        problem = error.localizedDescription
      }
    }
    answer.resume(returning: file)
  }
}

@MainActor
final class PlacingDocument {
  let url: URL
  let model = PDFReaderModel()
  init(url: URL) { self.url = url }
}

struct PlacingReaderScreen: View {
  let document: PlacingDocument
  private var model: PDFReaderModel { document.model }

  var body: some View {
    PDFReaderView(model: model)
      .task {
        guard case .idle = model.phase else { return }
        await model.open(document.url)
      }
      .background {
        if case let .ready(session) = model.phase {
          DocumentImporter(session: session).id(session.document.id)
        }
      }
      .id(ObjectIdentifier(model))
  }
}

private struct DocumentImporter: View {
  let session: PDFReaderModel.Session
  @State private var picker = PlacedFilePicker()

  var body: some View {
    Color.clear
      .task {
        guard !Task.isCancelled else { return }
        picker.stop()
        let current = PlacedFilePicker()
        picker = current
        do {
          let annotations = try await session.viewer.annotations(for: session.document)
          try Task.checkCancellation()
          try await annotations.setFilePicker(current)
        } catch {
          if !Task.isCancelled { current.problem = error.localizedDescription }
        }
      }
      .background {
        if let id = picker.requestID {
          FilePrompt(picker: picker, id: id).id(id)
        }
      }
      .onDisappear { picker.stop() }
      .alert("Couldn't pick a file", isPresented: Binding(
        get: { picker.problem != nil }, set: { if !$0 { picker.problem = nil } })
      ) { Button("OK") {} } message: { Text(picker.problem ?? "") }
  }
}

private struct FilePrompt: View {
  let picker: PlacedFilePicker
  let id: UUID

  var body: some View {
    Color.clear.fileImporter(
      isPresented: Binding(
        get: { picker.requestID == id && picker.isPresented },
        set: { if picker.requestID == id { picker.isPresented = $0 } }),
      allowedContentTypes: picker.types, allowsMultipleSelection: false
    ) {
      switch $0 {
      case .success(let urls): picker.finish(urls.first, for: id)
      case .failure(let error): picker.finish(nil, for: id, error: error)
      }
    } onCancellation: {
      picker.finish(nil, for: id)
    }
  }
}
