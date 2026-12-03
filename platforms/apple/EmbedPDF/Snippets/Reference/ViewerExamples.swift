// Work with a viewer's documents, actions and form fields.

import EmbedPDF
import Foundation

// snippet.openDocument
func openDocument(_ pdfData: Data) async throws {
  let viewer = try PDFViewer(ViewerConfigBuilder().render(RenderConfig()).search(SearchConfig()))
  try await viewer.start()
  let document = try await viewer.open(pdfData)
  let search = try await viewer.search(for: document)
  let hits = try await search.findAll(SearchQuery(text: "invoice"))
  print("\(hits.count) hits")
  try await viewer.destroy()
}
// snippet.end

// snippet.lockedDocuments
func watchForPasswordRequests(_ viewer: PDFViewer) async {
  for await event in viewer.documentEvents {
    if case let .locked(documentId, passwordProvided) = event, !passwordProvided {
      print("Password needed for \(documentId)")
      // Ask for a password, then call unlock(_:password:).
    }
  }
}
// snippet.end

// snippet.actionPolicy
func allowTrustedScripts(_ actions: ActionsCapability) async throws {
  try await actions.updatePolicy(
    ActionPolicyPatch(javascript: PartialActionPolicyRow(lifecycle: .allow)))
}
// snippet.end

// snippet.nextPage
func nextPage(_ actions: ActionsCapability) async throws {
  _ = try await actions.executeNamed("NextPage")
}
// snippet.end

// snippet.requiredFields
func focusMissingField(_ form: FormCapability) async throws {
  let result = try await form.validate()
  if let first = result.missing.first {
    _ = try await form.focus(first.fieldRef)
  }
}
// snippet.end
