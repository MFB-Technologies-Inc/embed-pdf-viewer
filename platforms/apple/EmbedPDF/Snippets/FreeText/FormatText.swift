// Buttons that show and change the text style of the selected text boxes.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct TextFormatBar: View {
  let session: PDFReaderModel.Session

  var body: some View {
    FormatControls(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct FormatControls: View {
  let session: PDFReaderModel.Session
  @State private var style: TextStyle?
  @State private var request: Request?
  @State private var failure: String?
  @State private var readError: String?

  private struct Request: Equatable {
    let action: Action
    let refs: [AnnotationRef]
  }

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
      .disabled(style == nil || request != nil)
      if let failure { Text(failure) }
      if let readError { Text(readError) }
    }
    .task(id: ObjectIdentifier(session.reader)) {
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        let events = annotations.events
        await read(annotations)
        for await event in events {
          guard !Task.isCancelled else { return }
          switch event {
          case .selectionChanged, .updated, .editingChanged, .resynced, .deleted:
            await read(annotations)
          default: break
          }
        }
      } catch {
        if !Task.isCancelled { readError = String(describing: error) }
      }
    }
    .task(id: request) { [request] in
      guard let request else { return }
      failure = nil
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        guard try await annotations.status() == .ready,
          try await annotations.drafts.editingRef() == nil,
          try await annotations.selection.refs() == request.refs else {
          throw PDFError(.notReady, detail: "Selection changed.")
        }
        try Task.checkCancellation()
        switch request.action {
        case let .toggle(format): try await annotations.selection.toggle(format)
        case .size:
          let result = try await annotations.selection.update(FreeTextAnnotationPatch(fontSize: 14))
          try Task.checkCancellation()
          if !result.failed.isEmpty {
            failure = result.failed.map { "\($0.annotationRef): \($0.error.message)" }.joined(separator: "\n")
          }
        }
        await read(annotations)
      } catch {
        if !Task.isCancelled { failure = "Change refused: \(error)" }
      }
      if !Task.isCancelled { self.request = nil }
    }
    .onDisappear { request = nil }
  }

  private func submit(_ action: Action) {
    guard let style, request == nil else { return }
    request = Request(action: action, refs: style.refs)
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
      if props.properties.contains(where: { $0.control == "textFormat" }) {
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
