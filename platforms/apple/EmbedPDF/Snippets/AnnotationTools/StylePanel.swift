// Draw a control for everything the selected annotations can change, and write each change back.

import EmbedPDF
import SwiftUI

struct StylePanel: View {
  let annotations: AnnotationCapability
  @State private var targets: [AnnotationRef] = []
  @State private var properties: [StyleProperty] = []
  @State private var values: [String: JSONValue] = [:]
  @State private var mixed: Set<String> = []

  var body: some View {
    Form {
      ForEach(properties) { property in
        LabeledContent(mixed.contains(property.key) ? "\(property.label) (mixed)" : property.label) {
          control(for: property)
        }
      }
    }
    .id(targets)  // Discard unfinished slider and color changes with the old selection.
    .task { await follow() }
  }

  @ViewBuilder
  private func control(for property: StyleProperty) -> some View {
    let value = values[property.key]
    switch property.control {
    case "color":
      ColorField(hex: value?.text) { write([property.key: .string($0)]) }
      if property.allowsNone == true {
        Button("None") { write([property.key: .null]) }
      }
    case "number":
      NumberField(value: value?.number ?? property.min ?? 0, range: (property.min ?? 0)...(property.max ?? 100), step: property.step ?? 1) {
        write([property.key: .number($0)])
      }
    case "choice" where property.key == "orientation":
      EmptyView()  // Form boxes only, and `update` ignores it.
    case "choice" where property.key == "lineEndings" && mixed.contains(property.key):
      Text("Select one line to change its ending")
    case "choice":
      Picker(property.label, selection: choice(of: property)) {
        ForEach(property.options ?? []) { Text($0.label).tag($0.value) }
      }
      .labelsHidden()
    case "flag":
      Toggle(property.label, isOn: Binding(get: { value == .bool(true) }, set: { write([property.key: .bool($0)]) }))
        .labelsHidden()
    case "text":
      TextField(property.label, text: Binding(get: { value?.text ?? "" }, set: { values[property.key] = .string($0) }))
        .onSubmit { write([property.key: values[property.key] ?? .null]) }
    case "textFormat":
      Button(value == .bool(true) ? "On" : "Off") { toggle(property.format) }
    default:
      EmptyView()  // `link` needs a form of your own; a newer engine may add others.
    }
  }

  /// Two choices don't hold one option's value: the border is three fields, and a line has two ends.
  private func choice(of property: StyleProperty) -> Binding<String> {
    Binding {
      switch property.key {
      case "borderStyle" where (values["cloudyIntensity"]?.number ?? 0) > 0: "cloudy"
      case "lineEndings": values["lineEndings"]?.fields["end"]?.text ?? "none"
      default: values[property.key]?.text ?? ""
      }
    } set: { option in
      switch property.key {
      case "borderStyle":
        write([
          "borderStyle": .string(option == "dashed" ? "dashed" : "solid"),
          "dashArray": option == "dashed" ? .array([.number(3), .number(3)]) : .null,
          "cloudyIntensity": option == "cloudy" ? .number(2) : .null,
        ])
      case "lineEndings":
        guard !mixed.contains("lineEndings") else { return }
        let start = values["lineEndings"]?.fields["start"] ?? .string("none")
        write(["lineEndings": .object(["start": start, "end": .string(option)])])
      case "subtype" where option == "highlight":
        write(["subtype": .string(option), "blendMode": .string("multiply")])
      default:
        write([property.key: .string(option)])
      }
    }
  }

  private func write(_ patch: [String: JSONValue]) {
    edit { selection in
      let json = String(decoding: try JSONEncoder().encode(patch), as: UTF8.self)
      let result = try await selection.update(json)
      for failure in result.failed { print("Not changed:", failure.error) }
    }
  }

  private func toggle(_ format: String?) {
    let formats: [String: AnnotationTextFormat] = ["bold": .bold, "italic": .italic, "underline": .underline]
    guard let format = formats[format ?? ""] else { return }
    edit { try await $0.toggle(format) }
  }

  private func edit(_ change: @escaping (AnnotationSelectionCapability) async throws -> Void) {
    let expected = targets
    Task {
      do {
        let selection = annotations.selection
        guard !expected.isEmpty, try await selection.refs() == expected else { return }
        try Task.checkCancellation()
        try await change(selection)
      } catch {
        print("The change failed:", error)
      }
      await read()
    }
  }

  private func follow() async {
    let events = annotations.events
    await read()
    for await event in events {
      switch event {
      case .selectionChanged, .updated, .deleted, .resynced: await read()
      default: break
      }
    }
  }

  private func read() async {
    let selection = annotations.selection
    guard let refs = try? await selection.refs(), let props = try? await selection.props(),
      (try? await selection.refs()) == refs, !Task.isCancelled
    else {
      if !Task.isCancelled {
        targets = []
        properties = []
      }
      return
    }
    targets = refs
    let decoder = JSONDecoder()
    properties = props.properties.compactMap { try? decoder.decode(StyleProperty.self, from: Data($0.propertyJson.utf8)) }
    values = (try? decoder.decode([String: JSONValue].self, from: Data(props.valuesJson.utf8))) ?? [:]
    mixed = Set(props.mixed)
  }
}

struct StyleProperty: Decodable, Identifiable {
  struct Option: Decodable, Identifiable {
    let value: String
    let label: String
    var id: String { value }
  }

  let key: String
  let control: String
  let label: String
  let min, max, step: Double?
  let options: [Option]?
  let allowsNone: Bool?
  let format: String?
  var id: String { key }
}

/// A color well that writes once the user stops, not at every step of a drag.
private struct ColorField: View {
  let hex: String?
  let write: (String) -> Void
  @Environment(\.self) private var environment
  @State private var picked: Color?

  var body: some View {
    let shown = hex.flatMap(AnnotationColor.init(hex:)).map { Color(cgColor: $0.cgColor) } ?? .white
    ColorPicker("Color", selection: Binding(get: { picked ?? shown }, set: { picked = $0 }), supportsOpacity: false)
      .labelsHidden()
      .task(id: picked) {
        guard let picked, (try? await Task.sleep(for: .milliseconds(300))) != nil else { return }
        let color = picked.resolve(in: environment)
        let bytes = [color.red, color.green, color.blue].map { UInt8((min(max($0, 0), 1) * 255).rounded()) }
        write(AnnotationColor(red: bytes[0], green: bytes[1], blue: bytes[2]).hex)
      }
      .onChange(of: hex) { picked = nil }
  }
}

/// A slider that writes when it's let go, so one drag is one undo step.
private struct NumberField: View {
  let value: Double
  let range: ClosedRange<Double>
  let step: Double
  let write: (Double) -> Void
  @State private var dragged: Double?

  var body: some View {
    Slider(value: Binding(get: { dragged ?? value }, set: { dragged = $0 }), in: range, step: step) { isDragging in
      guard !isDragging, let dragged else { return }
      write(dragged)
    }
    .onChange(of: value) { dragged = nil }
  }
}

extension JSONValue {
  fileprivate var text: String? { if case let .string(text) = self { text } else { nil } }
  fileprivate var number: Double? { if case let .number(number) = self { number } else { nil } }
  fileprivate var fields: [String: JSONValue] { if case let .object(fields) = self { fields } else { [:] } }
}
