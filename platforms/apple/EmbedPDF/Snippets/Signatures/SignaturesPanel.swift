// One status line for the whole file, and a list of its signatures that leads to each one.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SignaturesPanel: View {
  let session: PDFReaderModel.Session
  /// `describe` from "Read a verdict": the lines a person reads.
  let describe: (SignatureVerdict) -> [String]
  @State private var infos: [SignatureInfo] = []
  @State private var verdicts: [SignatureVerdict] = []
  @State private var whole: SignatureDocumentVerdict?
  @State private var isChecking = false
  @State private var hasFailed = false
  /// The fields with a box on a page, by index in `infos`.
  @State private var boxes: [UInt32: FormWidgetRecord] = [:]

  var body: some View {
    List {
      // Nothing is signed: no line at all.
      if !infos.isEmpty { Text(status).font(.headline) }
      if hasFailed { Button("Check again") { Task { await validate() } } }
      ForEach(infos, id: \.index) { info in
        VStack(alignment: .leading) {
          Text(info.kind == .timestamp ? "Document timestamp" : info.fieldName)
          if let verdict = verdicts.first(where: { $0.signature.field == info.field }) {
            ForEach(describe(verdict), id: \.self) { Text($0).font(.caption) }
          }
          if let box = boxes[info.index] {
            Button("Go to signature") { Task { await reveal(box) } }
          }
        }
      }
    }
    .task(id: session.document.id) { await follow() }
  }

  private var status: String {
    if isChecking { return "Checking…" }
    if hasFailed { return "Validation failed" }
    guard let whole else { return "Not checked yet" }
    let field = whole.decidedBy.signature.fieldName
    return switch whole.shownSummary {
    case .valid: "Signed, and all signatures are valid"
    case .validUntrusted:
      whole.decidedBy.trust == .unknown ? "Nobody could say who signed: \(field)" : "Not trusted: \(field)"
    case .invalid: "At least one signature is invalid: \(field)"
    case .indeterminate: "A signature can't be checked: \(field)"
    }
  }

  private func follow() async {
    guard let signatures = try? await session.viewer.signatures(for: session.document) else { return }
    // Pending checks have no event, so read everything again on each revision.
    let revisions = session.viewer.observeStateRevisions()
    _ = try? await signatures.refresh()
    await load(from: signatures)
    for await _ in revisions { await load(from: signatures) }
  }

  private func load(from signatures: SignatureCapability) async {
    let latest = (try? await signatures.signatures()) ?? []
    if latest != infos {
      infos = latest
      await loadBoxes()
    }
    verdicts = (try? await signatures.verdicts()) ?? []
    whole = try? await signatures.documentVerdict()
    isChecking = (try? await signatures.hasPendingVerdicts()) ?? false
    hasFailed = (try? await signatures.hasValidationFailed()) ?? false
  }

  private func loadBoxes() async {
    guard let form = try? await session.viewer.form(for: session.document) else { return }
    var found: [UInt32: FormWidgetRecord] = [:]
    for info in infos {
      // A seal or a document timestamp has no size, so there's nowhere to go.
      found[info.index] = try? await form.widgets(of: info.field)
        .first { $0.bounds.width > 0 && $0.bounds.height > 0 }
    }
    boxes = found
  }

  private func reveal(_ box: FormWidgetRecord) async {
    try? await session.viewer.stage(for: session.document)
      .reveal(box.page, options: StageRevealOptions(rect: box.bounds))
  }

  private func validate() async {
    _ = try? await session.viewer.signatures(for: session.document).validate()
  }
}
