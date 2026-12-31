import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SavedMarkPicker: View {
  let session: PDFReaderModel.Session
  let assetID: String
  let keep: (SignatureCompletion) -> Void

  var body: some View {
    PickerAction(session: session, assetID: assetID, keep: keep)
      .id(session.document.id).id(ObjectIdentifier(session.viewer))
  }
}

private struct PickerAction: View {
  let session: PDFReaderModel.Session
  let assetID: String
  let keep: (SignatureCompletion) -> Void
  @State private var target: FormFieldRef?
  @State private var choice: (field: FormFieldRef, asset: String?)?
  @State private var message = ""

  var body: some View {
    VStack {
      if let target, choice == nil {
        Button("Draw saved signature") { if choice == nil { choice = (target, assetID) } }
        Button("Dismiss") { if choice == nil { choice = (target, nil) } }
      }
      Text(message)
    }
    .task {
      do {
        let signatures = try await session.viewer.signatures(for: session.document)
        let events = signatures.events
        try await select(signatures.target(), in: signatures)
        for await event in events {
          guard !Task.isCancelled else { return }
          if case .targetChanged = event { try await select(signatures.target(), in: signatures) }
        }
      } catch { target = nil; message = "Can't read the target. \(error)" }
    }
    .task(id: choice != nil) { [choice] in
      guard let (field, asset) = choice else { return }
      defer { self.choice = nil }
      do {
        let signatures = try await session.viewer.signatures(for: session.document)
        guard try await signatures.target() == field else { message = "Choose the field again."; return }
        guard let asset else {
          try Task.checkCancellation()
          try await signatures.setTarget(nil)
          target = nil
          return
        }
        guard try await available(field, in: signatures), try await signatures.target() == field
        else { message = "Check the field and mode."; return }
        try Task.checkCancellation()
        switch try await signatures.place(.asset(assetId: asset), at: .field(field: field)) {
        case .filled(let actual):
          target = nil
          message = actual == field ? "Mark drawn. Save the copy." : "Check which field changed."
        case .requested: message = "Awaiting confirmation."
        case .signed(_, let result):
          keep(result)
          message = "Review the signing result and save separately."
        case .placed: message = "Check the page for a stamp."
        }
      } catch { message = "Check the target and document before retrying. \(error)" }
    }
    .onDisappear { target = nil; choice = nil }
  }

  private func select(_ field: FormFieldRef?, in signatures: SignatureCapability) async throws {
    target = nil
    if let field, try await available(field, in: signatures), try await signatures.target() == field {
      try Task.checkCancellation()
      target = field
    }
  }

  private func available(_ field: FormFieldRef, in signatures: SignatureCapability) async throws -> Bool {
    let form = try await session.viewer.form(for: session.document)
    try await form.refresh()
    guard try await form.status() == .ready, try await form.field(field)?.family == .signature,
      let snapshot = try await signatures.refresh(), snapshot.chainValid,
      try await signatures.status() == .ready,
      let box = try await signatures.signature(field), !box.signed, try await !signatures.isBusy(),
      try await signatures.mode() == .visual, try await signatures.canFill(field)
    else { return false }
    return true
  }
}
