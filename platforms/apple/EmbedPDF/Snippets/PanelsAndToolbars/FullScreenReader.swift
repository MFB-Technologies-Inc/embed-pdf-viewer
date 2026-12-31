// Fill the screen with the pages, and leave a way back.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct FullScreenReader: View {
  let url: URL
  // Without `.search` there's no bar at the top to end up under the notch.
  @State private var model = PDFReaderModel(features: [.selection, .links])
  @State private var isFullScreen = false

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .ignoresSafeArea(edges: isFullScreen ? .all : [])
        .toolbar {
          Button("Full screen", systemImage: "arrow.up.left.and.arrow.down.right") { isFullScreen = true }
        }
        #if os(iOS)
          .toolbar(isFullScreen ? .hidden : .visible, for: .navigationBar)
          .statusBarHidden(isFullScreen)
        #else
          .toolbar(isFullScreen ? .hidden : .visible, for: .windowToolbar)
        #endif
        .overlay(alignment: .topTrailing) {
          if isFullScreen {
            Button("Leave full screen", systemImage: "xmark.circle.fill") { isFullScreen = false }
              .labelStyle(.iconOnly)
              .font(.title)
              .keyboardShortcut(.cancelAction)
              .padding()
          }
        }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}
