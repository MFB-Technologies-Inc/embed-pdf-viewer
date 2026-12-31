// Ask the user for a file when a tap with the stamp or attachment tool needs one.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

@MainActor @Observable
final class PlacedFilePicker: AnnotationFilePicker {
  var isPresented = false
  var problem: String?
  private(set) var types: [UTType] = [.item]
  private var answer: CheckedContinuation<AnnotationPickedFile?, Never>?

  func pick(request: AnnotationFilePromptRequest) async -> AnnotationPickedFile? {
    guard answer == nil, !Task.isCancelled else { return nil }
    // The stamp tool accepts `image/png,image/jpeg,application/pdf`; an attachment takes any file.
    types = request.accept?.split(separator: ",").compactMap { UTType(mimeType: String($0)) } ?? [.item]
    let file = await withCheckedContinuation {
      answer = $0
      isPresented = true
    }
    return Task.isCancelled ? nil : file
  }

  func finish(_ url: URL?) {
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
    answer?.resume(returning: file)
    answer = nil
  }
}

struct PlacingReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @State private var picker = PlacedFilePicker()

  var body: some View {
    PDFReaderView(model: model)
      .task {
        await model.open(url)
        guard case let .ready(session) = model.phase else { return }
        do {
          try await session.viewer.annotations(for: session.document).setFilePicker(picker)
        } catch {
          picker.problem = error.localizedDescription
        }
      }
      .fileImporter(isPresented: $picker.isPresented, allowedContentTypes: picker.types, allowsMultipleSelection: false) {
        switch $0 {
        case .success(let urls): picker.finish(urls.first)
        case .failure(let error):
          picker.problem = error.localizedDescription
          picker.finish(nil)
        }
      } onCancellation: {
        picker.finish(nil)
      }
      .onDisappear { picker.finish(nil) }
      .alert("Couldn't pick a file", isPresented: Binding(
        get: { picker.problem != nil }, set: { if !$0 { picker.problem = nil } })
      ) { Button("OK") {} } message: { Text(picker.problem ?? "") }
  }
}
