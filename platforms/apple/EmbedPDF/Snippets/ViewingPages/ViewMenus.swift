// Menus for the zoom and the page layout, with the current choice marked.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.zoom
struct ZoomMenu: View {
  let reader: StageReaderModel
  let changes: MenuChanges

  var body: some View {
    ZoomMenuContent(stage: reader.stage, changes: changes).id(ObjectIdentifier(reader))
  }
}

private struct ZoomMenuContent: View {
  let stage: StageCapability
  let changes: MenuChanges
  @State private var mode: StageZoomMode?
  @State private var level = 1.0

  var body: some View {
    Menu {
      Toggle("Fit width", isOn: changes.choice(mode == .mode(mode: .fitWidth)) { try await stage.fitWidth() })
      Toggle("Fit page", isOn: changes.choice(mode == .mode(mode: .fitPage)) { try await stage.fitPage() })
      Divider()
      ForEach([0.5, 1, 2], id: \.self) { step in
        Toggle(
          step.formatted(.percent),
          isOn: changes.choice(mode == .custom && abs(level - step) < 0.005) {
            try await stage.zoomTo(.level(level: step))
          })
      }
    } label: {
      Text(level, format: .percent.precision(.fractionLength(0)))
    }
    .disabled(changes.busy)
    .task {
      let events = stage.events
      await read()
      for await event in events {
        guard !Task.isCancelled else { return }
        switch event {
        case .zoomChanged, .settingsChanged: await read()
        default: break
        }
      }
    }
  }

  private func read() async {
    let current = try? await stage.zoomMode()
    let value = try? await stage.zoomLevel()
    guard !Task.isCancelled else { return }
    mode = current
    level = value ?? level
  }
}
// snippet.end

// snippet.layout
struct LayoutMenu: View {
  let reader: StageReaderModel
  let changes: MenuChanges

  var body: some View {
    LayoutMenuContent(stage: reader.stage, changes: changes).id(ObjectIdentifier(reader))
  }
}

private struct LayoutMenuContent: View {
  let stage: StageCapability
  let changes: MenuChanges
  @State private var settings: StageSettings?

  var body: some View {
    Menu("Layout", systemImage: "rectangle.split.2x1") {
      row("One page", settings?.spread == StageSpreadMode.none, StageSettingsPatch(spread: StageSpreadMode.none))
      row("Two pages", settings?.spread == .odd, StageSettingsPatch(spread: .odd))
      Divider()
      row("Scroll", settings?.flow == .continuous, StageSettingsPatch(flow: .continuous))
      row("Turn pages", settings?.flow == .paged, StageSettingsPatch(flow: .paged))
    }
    .disabled(changes.busy)
    .task {
      let events = stage.events
      let initial = try? await stage.settings()
      guard !Task.isCancelled else { return }
      settings = initial
      for await event in events {
        guard !Task.isCancelled else { return }
        if case let .settingsChanged(change) = event { settings = change.settings }
      }
    }
  }

  private func row(_ title: String, _ isOn: Bool, _ patch: StageSettingsPatch) -> some View {
    Toggle(title, isOn: changes.choice(isOn) { try await stage.updateSettings(patch) })
  }
}
// snippet.end

// snippet.choice
@MainActor @Observable
final class MenuChanges {
  private(set) var busy = false
  private(set) var failure: String?

  func choice(_ isOn: Bool, pick: @escaping @MainActor () async throws -> Void) -> Binding<Bool> {
    Binding(get: { isOn }, set: { _ in
      guard !self.busy else { return }
      self.busy = true
      Task {
        defer { self.busy = false }
        self.failure = nil
        do { try await pick() }
        catch { self.failure = error.localizedDescription }
      }
    })
  }
}
// snippet.end
