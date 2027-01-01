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
    _ = model.status
  } onChange: {
    Task { @MainActor in
      // An automatic search after an edit can fail without setting model.error.
      if model.status == .error {
        print("Search failed. The results may be incomplete.")
      } else {
        print("\(model.hitCount) hits")
      }
      observe()
    }
  }
}
observe()

model.text = "invoice"
await model.searchSubmitted()
await model.nextButtonTapped()

// These SearchModel methods report failures in error. A successful hit step doesn't clear it.
if let error = model.error {
  print(error.code)
}

updates.cancel()
try await viewer.destroy()
