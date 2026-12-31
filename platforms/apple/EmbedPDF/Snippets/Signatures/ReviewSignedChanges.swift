// See what changed since each signature, and get the exact file it sealed.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Signed.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
try await viewer.start()
let document = try await viewer.open(data)

let signatures = try await viewer.signatures(for: document)
guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
  try await signatures.status() == .ready
else { throw PDFError(.notReady, detail: "Signature history unavailable.") }

for signature in snapshot.signatures where signature.signed {
  try Task.checkCancellation()
  let analysis = try await signatures.analyzeChanges(since: Int(signature.index), until: .persisted)
  print(signature.fieldName, analysis.verdict, "\(analysis.laterRevisions) later revisions")
  if analysis.verdict == .forbidden, let change = analysis.primary {
    print(change.rule, change.detail ?? "")
  }

  if try await signatures.canReadRevision() {
    let sealed = try await signatures.readRevision(signature.field)
    print("sealed \(sealed.count) of \(data.count) bytes")
  }
}

try await viewer.destroy()
