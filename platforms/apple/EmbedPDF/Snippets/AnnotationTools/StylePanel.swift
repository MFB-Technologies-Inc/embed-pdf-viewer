// Draw a control for everything the selected annotations can change, and write each change back.

import EmbedPDF
import SwiftUI

struct StylePanel: View {
  let annotations: AnnotationCapability
  let perform: (@escaping @MainActor (_ submit: @MainActor () throws -> Void) async -> Void) -> Void
  let report: @MainActor (String) -> Void
  @Binding var drafts: [Set<AnnotationRef>: [String: String]]
  @State private var revision = 0
  @State private var controlRevision = 0
  @State private var targets: [AnnotationRef] = []
  @State private var properties: [StyleProperty] = []
  @State private var values: [String: JSONValue] = [:]
  @State private var mixed: Set<String> = []

  var body: some View {
    let expected = targets
    return Form {
      ForEach(properties) { property in
        LabeledContent(mixed.contains(property.key) ? "\(property.label) (mixed)" : property.label) {
          control(for: property, expected)
        }
      }
    }
    .id(controlRevision)
    .task { await follow() }
  }

  @ViewBuilder
  private func control(for property: StyleProperty, _ expected: [AnnotationRef]) -> some View {
    let value = values[property.key]
    switch property.control {
    case "color":
      ColorField(hex: value?.text, report: report) { write(expected, [property.key: .string($0)]) }
      if property.allowsNone == true {
        Button("None") { write(expected, [property.key: .null]) }
      }
    case "number":
      NumberField(value: value?.number ?? property.min ?? 0, range: (property.min ?? 0)...(property.max ?? 100), step: property.step ?? 1) {
        write(expected, [property.key: .number($0)])
      }
    case "choice" where property.key == "orientation":
      EmptyView()  // Form boxes only, and `update` ignores it.
    case "choice" where property.key == "lineEndings" && mixed.contains(property.key):
      Text("Select one line to change its ending")
    case "choice":
      Picker(property.label, selection: choice(of: property, expected)) {
        ForEach(property.options ?? []) { Text($0.label).tag($0.value) }
      }
      .labelsHidden()
    case "flag":
      Toggle(property.label, isOn: Binding(get: { value == .bool(true) }, set: { write(expected, [property.key: .bool($0)]) }))
        .labelsHidden()
    case "text":
      let key = property.key
      let selection = Set(expected)
      VStack(alignment: .leading) {
        TextField(property.label, text: Binding(
          get: { drafts[selection]?[key] ?? value?.text ?? "" },
          set: { drafts[selection, default: [:]][key] = $0 }))
          .onSubmit {
            guard let text = drafts[selection]?[key] else { return }
            write(expected, [key: .string(text)])
          }

        if drafts[selection]?[key] != nil {
          Text("Draft. Check the label before saving.")
            .font(.caption)
          if mixed.contains(key) {
            Text("The selected labels differ.")
              .font(.caption)
          } else {
            Text("Current label: \(value?.text ?? "")")
              .font(.caption)
          }
        }
      }
    case "textFormat":
      Button(value == .bool(true) ? "On" : "Off") { toggle(expected, property.format) }
    default:
      EmptyView()  // `link` needs a form of your own; a newer engine may add others.
    }
  }

  /// Two choices don't hold one option's value: the border is three fields, and a line has two ends.
  private func choice(of property: StyleProperty, _ expected: [AnnotationRef]) -> Binding<String> {
    Binding {
      switch property.key {
      case "borderStyle" where (values["cloudyIntensity"]?.number ?? 0) > 0: "cloudy"
      case "lineEndings": values["lineEndings"]?.fields["end"]?.text ?? "none"
      default: values[property.key]?.text ?? ""
      }
    } set: { option in
      switch property.key {
      case "borderStyle":
        write(expected, [
          "borderStyle": .string(option == "dashed" ? "dashed" : "solid"),
          "dashArray": option == "dashed" ? .array([.number(3), .number(3)]) : .null,
          "cloudyIntensity": option == "cloudy" ? .number(2) : .null,
        ])
      case "lineEndings":
        guard !mixed.contains("lineEndings") else { return }
        let start = values["lineEndings"]?.fields["start"] ?? .string("none")
        write(expected, ["lineEndings": .object(["start": start, "end": .string(option)])])
      case "subtype" where option == "highlight":
        write(expected, ["subtype": .string(option), "blendMode": .string("multiply")])
      default:
        write(expected, [property.key: .string(option)])
      }
    }
  }

  // snippet.patch
  private func write(_ expected: [AnnotationRef], _ patch: [String: JSONValue]) {
    edit(expected) { selection in
      let json = String(decoding: try JSONEncoder().encode(patch), as: UTF8.self)
      let result = try await selection.update(json)
      for failure in result.failed { report(String(describing: failure.error)) }
    }
  }

  private func toggle(_ expected: [AnnotationRef], _ format: String?) {
    let formats: [String: AnnotationTextFormat] = ["bold": .bold, "italic": .italic, "underline": .underline]
    guard let format = formats[format ?? ""] else { return }
    edit(expected) { try await $0.toggle(format) }
  }

  private func edit(
    _ expected: [AnnotationRef],
    _ change: @escaping @MainActor (AnnotationSelectionCapability) async throws -> Void
  ) {
    perform { submit in
      do {
        let selection = annotations.selection
        if !expected.isEmpty, try await selection.refs() == expected {
          try submit()
          try await change(selection)
        } else if !Task.isCancelled {
          report("The selection changed. Try the edit again.")
        }
      } catch {
        if !Task.isCancelled { report(error.localizedDescription) }
      }
      await read()
      controlRevision += 1
    }
  }
  // snippet.end

  private func follow() async {
    let events = annotations.events
    await read()
    for await event in events {
      guard !Task.isCancelled else { return }
      switch event {
      case .selectionChanged, .updated, .deleted, .resynced: await read()
      default: break
      }
    }
  }

  private func read() async {
    guard !Task.isCancelled else { return }
    revision += 1
    let ticket = revision
    let selection = annotations.selection
    guard let refs = try? await selection.refs(), let props = try? await selection.props(),
      (try? await selection.refs()) == refs, !Task.isCancelled, revision == ticket
    else {
      if !Task.isCancelled, revision == ticket {
        targets = []
        properties = []
      }
      return
    }
    if targets != refs { controlRevision += 1 }
    targets = refs
    let decoder = JSONDecoder()
    properties = props.properties.compactMap { try? decoder.decode(StyleProperty.self, from: Data($0.propertyJson.utf8)) }
    values = (try? decoder.decode([String: JSONValue].self, from: Data(props.valuesJson.utf8))) ?? [:]
    mixed = Set(props.mixed)
    let selected = Set(refs)
    for (key, text) in drafts[selected] ?? [:] where !mixed.contains(key) && values[key]?.text == text {
      drafts[selected]?[key] = nil
    }
    if drafts[selected]?.isEmpty == true { drafts[selected] = nil }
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
  let report: @MainActor (String) -> Void
  let write: (String) -> Void
  @Environment(\.self) private var environment
  @State private var picked: Color?

  var body: some View {
    let shown = hex.flatMap(AnnotationColor.init(hex:)).map { Color(cgColor: $0.cgColor) } ?? .white
    ColorPicker("Color", selection: Binding(get: { picked ?? shown }, set: { picked = $0 }), supportsOpacity: false)
      .labelsHidden()
      .task(id: picked) {
        guard let picked, (try? await Task.sleep(for: .milliseconds(300))) != nil else { return }
        guard !Task.isCancelled, self.picked == picked else { return }
        self.picked = nil
        let color = picked.resolve(in: environment)
        let bytes = [color.red, color.green, color.blue].map { UInt8((min(max($0, 0), 1) * 255).rounded()) }
        write(AnnotationColor(red: bytes[0], green: bytes[1], blue: bytes[2]).hex)
      }
      .onChange(of: hex) { discardPendingColor() }
      .onDisappear { discardPendingColor() }
  }

  private func discardPendingColor() {
    guard picked != nil else { return }
    picked = nil
    report("The color changed before it could be applied. Pick it again.")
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
