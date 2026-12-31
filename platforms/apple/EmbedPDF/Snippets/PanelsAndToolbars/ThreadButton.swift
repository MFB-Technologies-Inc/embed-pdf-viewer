import EmbedPDF
import SwiftUI

struct ThreadButton: View {
  let shell: ShellCapability
  let threadID: String
  @State private var request: String?
  @State private var failed = false

  var body: some View {
    VStack {
      Button("Toggle comments") { request = threadID }
        .disabled(request != nil)
      if failed { Text("Check the comments panel.") }
    }
    .task(id: request) {
      guard let request, !Task.isCancelled else { return }
      defer { self.request = nil }
      do {
        try await shell.toggle("comments", exclusive: "side", props: ["threadID": request])
        failed = false
      } catch {
        if !Task.isCancelled { failed = true }
      }
    }
  }
}
