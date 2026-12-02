// Drive a SearchModel from plain code and observe it with Observation, no SwiftUI.

import EmbedPDF
import EmbedPDFModels
import Observation

// snippet.hide
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()
let document = try await viewer.open(data)

// Models live on the main actor. A UIKit or AppKit controller owns one for its view's lifetime.
let model = SearchModel(search: try await viewer.search(for: document))
let updates = Task { await model.task() }

@MainActor func observe() {
  withObservationTracking {
    _ = model.hitCount
  } onChange: {
    Task { @MainActor in
      print("\(model.hitCount) hits")
      observe()
    }
  }
}
observe()

model.text = "invoice"
await model.searchSubmitted()
await model.nextButtonTapped()

// Model actions don't throw. A failure lands in error until the next good search or clear.
if let error = model.error {
  print(error.detail)
}

updates.cancel()
try await viewer.destroy()
