// Copy the selection, or say why it can't be copied.

import EmbedPDF

/// The selected text, or a message for the user when the document forbids copying.
func textToCopy(from selection: SelectionCapability) async throws -> (text: String?, message: String?) {
  do {
    return (try await selection.readText(), nil)
  } catch PDFError.Code.permissionDenied {
    return (nil, "This document doesn't allow copying text.")
  }
}
