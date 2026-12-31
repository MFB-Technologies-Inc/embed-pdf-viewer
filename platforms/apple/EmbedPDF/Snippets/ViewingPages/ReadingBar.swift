import EmbedPDF
import EmbedPDFUI
import SwiftUI

/// Change activity on a tap or pointer movement. Keep the bar while a menu
/// is open, a field is being edited or the keyboard is in the bar.
struct ReadingBar<Controls: View>: View {
  let session: PDFReaderModel.Session
  let activity: Int
  let keepVisible: Bool
  @ViewBuilder let controls: Controls

  var body: some View {
    TimedBar(stage: session.reader.stage, activity: activity, keepVisible: keepVisible, controls: controls)
      .id(ObjectIdentifier(session.reader))
  }
}

private struct TimedBar<Controls: View>: View {
  let stage: StageCapability
  let activity: Int
  let keepVisible: Bool
  let controls: Controls
  @Environment(\.accessibilityVoiceOverEnabled) private var voiceOver
  @State private var movement = 0
  @State private var hidden = false

  var body: some View {
    let visible = !hidden || keepVisible || voiceOver

    controls
      .opacity(visible ? 1 : 0)
      .allowsHitTesting(visible)
      .accessibilityHidden(!visible)
      .task {
        for await event in stage.events {
          guard !Task.isCancelled else { return }
          if case .cameraChanged = event {
            movement += 1
          }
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
