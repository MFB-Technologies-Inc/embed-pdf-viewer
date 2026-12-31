// A button for each registered tool, with a color and a width for the active one.

import EmbedPDF
import SwiftUI

struct ToolBar: View {
  let interaction: InteractionCapability
  let annotations: AnnotationCapability
  let registrationRevision: Int
  let perform: (@escaping @MainActor (_ submit: @MainActor () throws -> Void) async -> Void) -> Void
  let report: @MainActor (String) -> Void
  @State private var revision = 0
  @State private var tools: [AnnotationTool] = []
  @State private var active: ToolID = .pointer
  @State private var style = ToolStyle()

  var body: some View {
    // snippet.tools
    let toolID = active
    return HStack {
      ForEach(tools, id: \.id) { tool in
        Toggle(label(of: tool), isOn: Binding(
          get: { active.rawValue == tool.id },
          set: { isOn in activate(isOn ? ToolID(tool.id) : nil) }))
          .toggleStyle(.button)
      }
      if let color = style.color {
        ColorPicker("Color", selection: Binding(
          get: { AnnotationColor(hex: color).map { Color(cgColor: $0.cgColor) } ?? .black },
          set: {
            guard let hex = $0.hex else {
              report("Choose a color that converts to sRGB.")
              return
            }
            write(toolID, ["color": .string(hex)])
          }), supportsOpacity: false)
      }
      if let width = style.strokeWidth {
        Stepper("\(width.formatted()) pt", value: Binding(
          get: { width }, set: { write(toolID, ["strokeWidth": .number($0)]) }), in: 1...20)
      }
    }
    // snippet.end
    .task(id: registrationRevision) {
      let events = interaction.events
      let registered = (try? await annotations.tools.tools()) ?? []
      guard !Task.isCancelled else { return }
      tools = registered
      await read()
      for await event in events {
        guard !Task.isCancelled else { return }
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

  private func activate(_ id: ToolID?) {
    perform { submit in
      do {
        try submit()
        if let id { try await interaction.activateTool(id) } else { try await interaction.activateDefaultTool() }
      } catch {
        if !Task.isCancelled { report(error.localizedDescription) }
      }
      await read()
    }
  }

  // snippet.defaults
  private func read() async {
    guard !Task.isCancelled else { return }
    revision += 1
    let ticket = revision
    guard let tool = try? await interaction.activeToolID() else { return }
    let defaults = try? await annotations.tools.defaults(for: tool)
    guard (try? await interaction.activeToolID()) == tool,
      !Task.isCancelled, ticket == revision else { return }
    active = tool
    // The pointer and a tool without a color or a width leave these `nil`.
    style = defaults.flatMap { try? JSONDecoder().decode(ToolStyle.self, from: Data($0.utf8)) } ?? ToolStyle()
  }

  private func write(_ tool: ToolID, _ changes: [String: JSONValue]) {
    perform { submit in
      do {
        let json = String(decoding: try JSONEncoder().encode(changes), as: UTF8.self)
        if try await interaction.activeToolID() == tool {
          try submit()
          try await annotations.tools.updateDefaults(json, for: tool)
        } else if !Task.isCancelled {
          report("The active tool changed. Try the edit again.")
        }
      } catch {
        if !Task.isCancelled { report(error.localizedDescription) }
      }
      // No event reports a change of defaults.
      await read()
    }
  }
  // snippet.end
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
