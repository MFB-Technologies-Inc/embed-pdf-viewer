// Menus for the zoom and the page layout, with the current choice marked.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.zoom
struct ZoomMenu: View {
  let stage: StageCapability
  @State private var mode: StageZoomMode?
  @State private var level = 1.0

  var body: some View {
    Menu {
      Toggle("Fit width", isOn: choice(mode == .mode(mode: .fitWidth)) { try await stage.fitWidth() })
      Toggle("Fit page", isOn: choice(mode == .mode(mode: .fitPage)) { try await stage.fitPage() })
      Divider()
      ForEach([0.5, 1, 2], id: \.self) { step in
        Toggle(
          step.formatted(.percent),
          isOn: choice(mode == .custom && abs(level - step) < 0.005) {
            try await stage.zoomTo(.level(level: step))
          })
      }
    } label: {
      Text(level, format: .percent.precision(.fractionLength(0)))
    }
    .task {
      let events = stage.events
      await read()
      for await event in events {
        switch event {
        case .zoomChanged, .settingsChanged: await read()
        default: break
        }
      }
    }
  }

  private func read() async {
    mode = try? await stage.zoomMode()
    level = (try? await stage.zoomLevel()) ?? level
  }
}
// snippet.end

// snippet.layout
struct LayoutMenu: View {
  let stage: StageCapability
  @State private var settings: StageSettings?

  var body: some View {
    Menu("Layout", systemImage: "rectangle.split.2x1") {
      row("One page", settings?.spread == StageSpreadMode.none, StageSettingsPatch(spread: StageSpreadMode.none))
      row("Two pages", settings?.spread == .odd, StageSettingsPatch(spread: .odd))
      Divider()
      row("Scroll", settings?.flow == .continuous, StageSettingsPatch(flow: .continuous))
      row("Turn pages", settings?.flow == .paged, StageSettingsPatch(flow: .paged))
    }
    .task {
      let events = stage.events
      settings = try? await stage.settings()
      for await event in events {
        if case let .settingsChanged(change) = event { settings = change.settings }
      }
    }
  }

  private func row(_ title: String, _ isOn: Bool, _ patch: StageSettingsPatch) -> some View {
    Toggle(title, isOn: choice(isOn) { try await stage.updateSettings(patch) })
  }
}
// snippet.end

/// A menu row that shows a check mark while `isOn`, and does `pick` when it's tapped.
@MainActor
private func choice(_ isOn: Bool, pick: @escaping @Sendable () async throws -> Void) -> Binding<Bool> {
  Binding(get: { isOn }, set: { _ in Task { try? await pick() } })
}
