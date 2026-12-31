// Record changes while this list is open.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ActivityList: View {
  let session: PDFReaderModel.Session

  var body: some View {
    ActivityLog(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct ActivityLog: View {
  let session: PDFReaderModel.Session
  @State private var entries: [String] = []
  @State private var failure: String?
  @State private var retry = 0

  var body: some View {
    VStack {
      if let failure {
        Text(failure)
        Button("Retry") { retry += 1 }
      }
      List(entries.indices, id: \.self) { Text(entries[$0]) }
    }
    .task(id: retry) {
      do { try await follow() } catch {
        if !Task.isCancelled { failure = "Cannot read annotations: \(error)" }
      }
    }
  }

  private func follow() async throws {
    failure = nil
    let annotations = try await session.viewer.annotations(for: session.document)
    var known: [AnnotationRef: String] = [:]
    let events = annotations.events
    guard try await annotations.canRead() else {
      throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
    }
    if retry > 0 { try await annotations.refresh() }
    try await annotations.whenSynced()
    let status = try await annotations.status()
    guard status == .ready else {
      throw PDFError(status == .forbidden ? .permissionDenied : .notReady, detail: "Read failed: \(status)")
    }
    for info in try await annotations.list() { known[info.annotationRef] = title(of: info) }
    try Task.checkCancellation()
    for await event in events {
      try Task.checkCancellation()
      switch event {
      case let .created(event):
        let title = title(of: event.annotationInfo)
        known[event.annotationInfo.annotationRef] = title
        entries.append("Added: \(title)")
      case let .updated(event):
        known[event.annotationInfo.annotationRef] = title(of: event.annotationInfo)
        entries.append("Changed: \(title(of: event.annotationInfo))")
      case let .deleted(event):
        // The deleted annotation comes first, then the replies and the popup that went with it.
        guard let ref = event.refs.first else { continue }
        entries.append("Deleted: \(known[ref] ?? "an annotation")")
      case let .writeFailed(refs, error):
        entries.append("Couldn't save \(refs): \(error.message)")
      default: break
      }
    }
  }

  private func title(of info: AnnotationInfo) -> String {
    "\(info.subtype.rawValue) by \(info.author ?? "someone")"
  }
}
