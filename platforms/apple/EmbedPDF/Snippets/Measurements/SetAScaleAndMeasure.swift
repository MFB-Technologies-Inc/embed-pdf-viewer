// Set a 1:100 scale, read a length before drawing it, then create a distance and an area.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().measurement(MeasurementConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let measurement = try await viewer.measurement(for: document)

try await measurement.setPreset(.page(page: page), presetId: "metric-100")

let start = Point(x: 72, y: 72)
let end = Point(x: 216, y: 72)
switch try await measurement.measureDistance(on: page, from: start, to: end) {
case let .value(readout): print("Would be:", readout.label)
case let .unavailable(reason): print("No value:", reason)
}

try await measurement.createMeasurement(
  CreateMeasurementInput(kind: .distance, page: page, points: [start, end]))
try await measurement.createMeasurement(
  CreateMeasurementInput(
    kind: .area, page: page,
    points: [
      Point(x: 72, y: 300), Point(x: 216, y: 300), Point(x: 216, y: 400), Point(x: 72, y: 400),
    ]))

let annotations = try await viewer.annotations(for: document)
for info in try await annotations.list() {
  if case let .value(readout) = try await measurement.readout(info) {
    print(readout.kind, readout.label, readout.perimeter ?? "")
  }
}

try await viewer.destroy()
