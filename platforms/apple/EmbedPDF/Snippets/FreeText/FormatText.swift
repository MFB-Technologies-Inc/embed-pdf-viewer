// Buttons that show and change the text style of the selected text boxes.

import EmbedPDF
import SwiftUI

struct TextFormatBar: View {
  let annotations: AnnotationCapability
  @State private var style: TextStyle?

  var body: some View {
    HStack {
      ForEach([AnnotationTextFormat.bold, .italic, .underline], id: \.self) { format in
        Button(label(format)) {
          Task { await change { try await annotations.selection.toggle(format) } }
        }
        .fontWeight(style?.isOn(format) == true ? .bold : .regular)
      }
      Button("14 pt") {
        Task {
          await change {
            let result = try await annotations.selection.update(FreeTextAnnotationPatch(fontSize: 14))
            for failure in result.failed { print("Not changed:", failure.error) }
          }
        }
      }
      // The boxes, or the letters in one, don't agree on a size.
      Text(style?.mixed.contains("fontSize") == true ? "Mixed" : size)
    }
    .disabled(style == nil)
    .task {
      let events = annotations.events
      await read()
      for await event in events {
        switch event {
        case .selectionChanged, .updated, .editingChanged: await read()
        default: break
        }
      }
    }
  }

  private func change(_ edit: () async throws -> Void) async {
    do { try await edit() } catch { print("The change was refused: \(error)") }
    await read()
  }

  private func read() async {
    do {
      guard try await annotations.drafts.editingRef() == nil else {
        style = nil
        return
      }
      let props = try await annotations.selection.props()
      style = props.properties.contains(where: { $0.control == "textFormat" })
        ? try TextStyle(props) : nil
    } catch {
      style = nil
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

  init(_ props: AnnotationSelectionProps) throws {
    values = try JSONDecoder().decode(Values.self, from: Data(props.valuesJson.utf8))
    mixed = props.mixed
  }

  func isOn(_ format: AnnotationTextFormat) -> Bool {
    switch format {
    case .bold: values.bold == true
    case .italic: values.italic == true
    case .underline: values.underline == true
    }
  }
}
