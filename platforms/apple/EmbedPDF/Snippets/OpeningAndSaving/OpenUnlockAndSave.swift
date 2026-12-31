// Open a password-protected PDF, unlock it and write a copy to disk.

// snippet.hide
import EmbedPDF
import Foundation

let url = URL(fileURLWithPath: "Sample.pdf")
let output = URL(fileURLWithPath: "Sample-copy.pdf")
let password = "secret"
// snippet.show

let viewer = try PDFViewer(ViewerConfig())
try await viewer.start()

// For a remote PDF, pass its https URL to open(_:) instead. The viewer's DocumentFetcher downloads it.
var document = try await viewer.open(try Data(contentsOf: url), name: "Sample.pdf")

// Without a password, or with a wrong one, the open succeeds and the document is locked.
if document.status == .locked {
  do {
    try await viewer.unlock(document, password: password)
  } catch PDFError.Code.permissionDenied {
    print("Wrong password")
  }
  document = try await viewer.document(id: document.id) ?? document
}

// A wrong password leaves the document locked, so check before saving.
if document.status == .ready {
  // .incremental appends your changes to the original bytes; .rewrite writes a fresh file.
  let bytes = try await viewer.save(document, mode: .incremental)
  try bytes.write(to: output, options: .withoutOverwriting)
}

try await viewer.close(document)
try await viewer.destroy()
