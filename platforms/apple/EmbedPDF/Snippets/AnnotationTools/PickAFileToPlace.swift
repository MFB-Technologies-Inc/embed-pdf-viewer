// Ask the user for a file when a tap with the stamp or attachment tool needs one.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

@MainActor @Observable
final class PlacedFilePicker: AnnotationFilePicker {
  var isPresented = false
  private(set) var types: [UTType] = [.item]
  private var answer: CheckedContinuation<AnnotationPickedFile?, Never>?

  func pick(request: AnnotationFilePromptRequest) async -> AnnotationPickedFile? {
    finish(nil)
    // The stamp tool accepts `image/png,image/jpeg,application/pdf`; an attachment takes any file.
    types = request.accept?.split(separator: ",").compactMap { UTType(mimeType: String($0)) } ?? [.item]
    return await withCheckedContinuation {
      answer = $0
      isPresented = true
    }
  }

  func finish(_ url: URL?) {
    var file: AnnotationPickedFile?
    if let url {
      let scoped = url.startAccessingSecurityScopedResource()
      defer { if scoped { url.stopAccessingSecurityScopedResource() } }
      let type = UTType(filenameExtension: url.pathExtension)?.preferredMIMEType
      file = (try? Data(contentsOf: url)).map {
        AnnotationPickedFile(bytes: $0, name: url.lastPathComponent, mimeType: type)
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
          print("No file picker:", error)
        }
      }
      .fileImporter(isPresented: $picker.isPresented, allowedContentTypes: picker.types, allowsMultipleSelection: false) {
        picker.finish(try? $0.get().first)
      } onCancellation: {
        picker.finish(nil)
      }
  }
}
