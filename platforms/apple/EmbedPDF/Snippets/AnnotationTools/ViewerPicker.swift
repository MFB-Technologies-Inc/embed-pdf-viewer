// Route taps from every document to two file choices in your app.

import EmbedPDF

struct ViewerPicker: ViewerFilePicker {
  typealias Choice = @MainActor @Sendable (PickFileRequest) async throws -> ViewerFile?
  let picture: Choice
  let attachment: Choice

  func pickFile(_ request: PickFileRequest) async throws -> ViewerFile? {
    try Task.checkCancellation()
    // Each choice can inspect request.documentId, request.tool and request.accept.
    let file: ViewerFile?
    switch request.kind {
    case .stamp: file = try await picture(request)
    case .attachment: file = try await attachment(request)
    default: return nil
    }
    return Task.isCancelled ? nil : file
  }
}

func installPicker(
  on viewer: PDFViewer, picture: @escaping ViewerPicker.Choice, attachment: @escaping ViewerPicker.Choice
) throws {
  try viewer.setPlatform(ViewerPicker(picture: picture, attachment: attachment))
}
