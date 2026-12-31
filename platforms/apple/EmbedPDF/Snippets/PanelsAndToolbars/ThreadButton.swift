import EmbedPDF
import SwiftUI

struct ThreadButton: View {
  let shell: ShellCapability
  let threadID: String
  @State private var running = false
  @State private var failed = false

  var body: some View {
    VStack {
      Button("Toggle comments") {
        guard !running else { return }
        running = true
        Task {
          defer { running = false }
          do {
            try await shell.toggle("comments", exclusive: "side", props: ["threadID": threadID])
            failed = false
          } catch {
            failed = true
          }
        }
      }
      .disabled(running)
      if failed { Text("Check the comments panel.") }
    }
  }
}
