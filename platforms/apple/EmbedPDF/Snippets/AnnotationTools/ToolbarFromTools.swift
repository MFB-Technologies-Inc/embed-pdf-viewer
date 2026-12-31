// A button for each registered tool, with a color and a width for the active one.

import EmbedPDF
import SwiftUI

struct ToolBar: View {
  let interaction: InteractionCapability
  let annotations: AnnotationCapability
  @State private var tools: [AnnotationTool] = []
  @State private var active: ToolID = .pointer
  @State private var style = ToolStyle()

  var body: some View {
    HStack {
      ForEach(tools, id: \.id) { tool in
        Toggle(label(of: tool), isOn: Binding(
          get: { active.rawValue == tool.id },
          set: { isOn in Task { await activate(isOn ? ToolID(tool.id) : nil) } }))
          .toggleStyle(.button)
      }
      if let color = style.color {
        ColorPicker("Color", selection: Binding(
          get: { AnnotationColor(hex: color).map { Color(cgColor: $0.cgColor) } ?? .black },
          set: { if let hex = $0.hex { write(["color": .string(hex)]) } }), supportsOpacity: false)
      }
      if let width = style.strokeWidth {
        Stepper("\(width.formatted()) pt", value: Binding(
          get: { width }, set: { write(["strokeWidth": .number($0)]) }), in: 1...20)
      }
    }
    .task {
      let events = interaction.events
      tools = (try? await annotations.tools.tools()) ?? []
      await read()
      for await event in events {
        if case .toolChanged = event { await read() }
      }
    }
  }

  /// `meta` is yours, so a built-in tool has none and shows its id.
  private func label(of tool: AnnotationTool) -> String {
    struct Definition: Decodable {
      struct Meta: Decodable { var label: String? }
      var meta: Meta?
    }
    let definition = try? JSONDecoder().decode(Definition.self, from: Data(tool.toolJson.utf8))
    return definition?.meta?.label ?? tool.id
  }

  private func activate(_ id: ToolID?) async {
    do {
      if let id { try await interaction.activateTool(id) } else { try await interaction.activateDefaultTool() }
    } catch {
      print("Couldn't switch tools:", error)
    }
  }

  private func read() async {
    let tool = (try? await interaction.activeToolID()) ?? .pointer
    let defaults = try? await annotations.tools.defaults(for: tool)
    guard !Task.isCancelled else { return }
    active = tool
    // The pointer and a tool without a color or a width leave these `nil`.
    style = defaults.flatMap { try? JSONDecoder().decode(ToolStyle.self, from: Data($0.utf8)) } ?? ToolStyle()
  }

  private func write(_ changes: [String: JSONValue]) {
    let tool = active
    Task {
      do {
        let json = String(decoding: try JSONEncoder().encode(changes), as: UTF8.self)
        try await annotations.tools.updateDefaults(json, for: tool)
      } catch {
        print("The tool didn't take it:", error)
      }
      // No event reports a change of defaults.
      await read()
    }
  }
}

private struct ToolStyle: Decodable {
  var color: String?
  var strokeWidth: Double?
}

extension Color {
  fileprivate var hex: String? {
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
      let parts = resolve(in: EnvironmentValues()).cgColor
        .converted(to: space, intent: .defaultIntent, options: nil)?.components, parts.count >= 3
    else { return nil }
    let bytes = parts.prefix(3).map { UInt8((min(max($0, 0), 1) * 255).rounded()) }
    return AnnotationColor(red: bytes[0], green: bytes[1], blue: bytes[2]).hex
  }
}
