// List a document's annotations and jump to one.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AnnotationList: View {
  let session: PDFReaderModel.Session

  var body: some View {
    DocumentRows(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct DocumentRows: View {
  let session: PDFReaderModel.Session
  @State private var rows: [AnnotationInfo]?
  @State private var readError: String?
  @State private var writeError: String?
  @State private var navigationError: String?
  @State private var retry = 0
  @State private var destination: AnnotationInfo?

  var body: some View {
    VStack {
      if let navigationError { Text(navigationError) }
      if let writeError { Text(writeError) }
      if let readError {
        Text(readError)
        Button("Retry") { retry += 1 }
      } else if let rows {
        List(rows) { info in
          Button { destination = info } label: {
            VStack(alignment: .leading) {
              Text(info.contents ?? info.subtype.rawValue)
              Text(info.author ?? "Unknown").font(.caption)
            }
          }
        }
        .navigationTitle("\(rows.count) annotations")
      } else { ProgressView() }
    }
    .task(id: retry) { await follow() }
    .task(id: destination) { [destination] in
      guard let info = destination else { return }
      navigationError = nil
      do {
        let stage = try await session.viewer.stage(for: session.document)
        let annotations = try await session.viewer.annotations(for: session.document)
        try Task.checkCancellation()
        try await stage.reveal(info.page, options: StageRevealOptions(rect: info.rect))
        try Task.checkCancellation()
        try await annotations.selection.clear()
        try await annotations.selection.select([info.annotationRef])
        guard try await annotations.selection.refs().contains(info.annotationRef) else {
          throw PDFError(.operationFailed, detail: "Couldn't select this annotation.")
        }
      } catch {
        if !Task.isCancelled { navigationError = "Couldn't show this annotation: \(error)" }
      }
      if !Task.isCancelled { self.destination = nil }
    }
    .onDisappear { destination = nil }
  }

  private func follow() async {
    rows = nil
    readError = nil
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      let events = annotations.events
      try await read(annotations, refresh: retry > 0)
      for await event in events {
        try Task.checkCancellation()
        switch event {
        case let .writeFailed(refs, error):
          writeError = "Couldn't save \(refs): \(error.message)"
          try await read(annotations)
        case .created, .updated, .deleted, .reordered, .resynced:
          try await read(annotations)
        default: break
        }
      }
    } catch {
      guard !Task.isCancelled else { return }
      rows = nil
      readError = "Couldn't read annotations: \(error)"
    }
  }

  private func read(_ annotations: AnnotationCapability, refresh: Bool = false) async throws {
    guard try await annotations.canRead() else {
      throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
    }
    if refresh { try await annotations.refresh() }
    try await annotations.whenSynced()
    let status = try await annotations.status()
    guard status == .ready else {
      throw PDFError(status == .forbidden ? .permissionDenied : .notReady, detail: "Read failed: \(status)")
    }
    let all = try await annotations.list()
    try Task.checkCancellation()
    rows = try all.filter { info in
      guard info.subtype != .popup else { return false }
      guard info.inReplyTo != nil else { return true }
      guard info.subtype != .link else { return false }
      let fields = try JSONDecoder().decode(AnnotationCommonFields.self, from: Data(info.fieldsJSON.utf8))
      guard case let .value(reply) = fields.reply else {
        throw PDFError(.notReady, detail: "Missing relationship for \(info.annotationRef)")
      }
      return reply.type == .group
    }
  }
}
