import EmbedPDF
import SwiftUI

/// Change activity on a tap or pointer movement. Keep the bar while a menu
/// is open, a field is being edited or the keyboard is in the bar.
struct ReadingBar<Controls: View>: View {
  let stage: StageCapability
  let activity: Int
  let keepVisible: Bool
  @ViewBuilder let controls: Controls
  @Environment(\.accessibilityVoiceOverEnabled) private var voiceOver
  @State private var movement = 0
  @State private var hidden = false

  var body: some View {
    controls
      .opacity(hidden && !keepVisible && !voiceOver ? 0 : 1)
      .task {
        var placing = true
        for await event in stage.events {
          guard case .cameraChanged = event else { continue }
          if placing { placing = false } else { movement += 1 }
        }
      }
      .task(id: [activity, movement, keepVisible || voiceOver ? 1 : 0]) {
        hidden = false
        guard !keepVisible, !voiceOver else { return }
        do { try await Task.sleep(for: .seconds(2)) } catch { return }
        if !Task.isCancelled { hidden = true }
      }
  }
}
