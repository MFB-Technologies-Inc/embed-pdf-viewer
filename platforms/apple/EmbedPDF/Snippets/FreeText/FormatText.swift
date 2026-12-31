// Buttons that show and change the text style of the selected text boxes.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class FormatSubmission {
  let session: PDFReaderModel.Session
  init(session: PDFReaderModel.Session) { self.session = session }

  private(set) var completed = 0
  private(set) var busy = false
  private(set) var failure: String?

  func submit(
    _ operation: @escaping @MainActor () async throws -> Void
  ) {
    guard !busy else { return }
    busy = true
    failure = nil

    Task {
      defer {
        busy = false
        completed += 1
      }
      do {
        try await operation()
      } catch {
        failure = "Formatting wasn't confirmed: \(error)"
      }
    }
  }
}

struct TextFormatBar: View {
  let submission: FormatSubmission

  var body: some View {
    FormatControls(submission: submission).id(ObjectIdentifier(submission.session.reader))
  }
}

private struct FormatControls: View {
  let submission: FormatSubmission
  private var session: PDFReaderModel.Session { submission.session }
  @State private var style: TextStyle?
  @State private var readError: String?

  private enum Action: Equatable {
    case toggle(AnnotationTextFormat), size
  }

  var body: some View {
    VStack {
      HStack {
        ForEach([AnnotationTextFormat.bold, .italic, .underline], id: \.self) { format in
          Button(label(format)) { submit(.toggle(format)) }
            .fontWeight(style?.isOn(format) == true ? .bold : .regular)
        }
        Button("14 pt") { submit(.size) }
        Text(style?.mixed.contains("fontSize") == true ? "Mixed" : size)
      }
      .disabled(style == nil || submission.busy)
      if let failure = submission.failure { Text(failure) }
      if let readError { Text(readError) }
    }
    .task(id: submission.completed) {
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        let events = annotations.events
        await read(annotations)
        for await event in events {
          guard !Task.isCancelled else { return }
          switch event {
          case .writeFailed, .selectionChanged, .updated, .editingChanged, .resynced, .deleted:
            await read(annotations)
          default: break
          }
        }
      } catch {
        if !Task.isCancelled { readError = String(describing: error) }
      }
    }
  }

  private func submit(_ action: Action) {
    guard let style, !submission.busy else { return }
    let refs = style.refs
    let session = session
    self.style = nil

    submission.submit {
      let annotations = try await session.viewer.annotations(
        for: session.document)

      guard try await annotations.status() == .ready,
        try await annotations.drafts.editingRef() == nil,
        try await annotations.selection.refs() == refs
      else {
        throw PDFError(.notReady, detail: "Selection changed.")
      }

      switch action {
      case let .toggle(format):
        try await annotations.selection.toggle(format)

      case .size:
        let result = try await annotations.selection.update(
          FreeTextAnnotationPatch(fontSize: 14))

        guard result.failed.isEmpty else {
          let message = result.failed.map {
            "\($0.annotationRef): \($0.error.message)"
          }.joined(separator: "\n")
          throw PDFError(.notReady, detail: message)
        }
      }
    }
  }

  private func read(_ annotations: AnnotationCapability) async {
    guard !Task.isCancelled else { return }
    style = nil
    readError = nil
    do {
      try await annotations.whenSynced()
      guard try await annotations.status() == .ready else {
        throw PDFError(.notReady, detail: "Annotations unavailable.")
      }
      guard try await annotations.drafts.editingRef() == nil else { return }
      let refs = try await annotations.selection.refs()
      let props = try await annotations.selection.props()
      try Task.checkCancellation()
      if !submission.busy, props.properties.contains(where: { $0.control == "textFormat" }) {
        style = try TextStyle(props, refs: refs)
      }
    } catch {
      if !Task.isCancelled { readError = "Cannot read style: \(error)" }
    }
  }

  private var size: String { style?.values.fontSize.map { "\($0) pt" } ?? "" }

  private func label(_ format: AnnotationTextFormat) -> String {
    switch format {
    case .bold: "Bold"
    case .italic: "Italic"
    case .underline: "Underline"
    }
  }
}

struct TextStyle {
  struct Values: Decodable {
    var bold: Bool?
    var italic: Bool?
    var underline: Bool?
    var fontSize: Double?
  }

  var values: Values
  var mixed: [String]

  let refs: [AnnotationRef]

  init(_ props: AnnotationSelectionProps, refs: [AnnotationRef]) throws {
    self.refs = refs
    values = try JSONDecoder().decode(Values.self, from: Data(props.valuesJson.utf8))
    mixed = props.mixed
  }

  func isOn(_ format: AnnotationTextFormat) -> Bool {
    switch format {
    case .bold: !mixed.contains("bold") && values.bold == true
    case .italic: !mixed.contains("italic") && values.italic == true
    case .underline: !mixed.contains("underline") && values.underline == true
    }
  }
}
