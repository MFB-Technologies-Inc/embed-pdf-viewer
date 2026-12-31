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
guard let page = try await viewer.pages(of: document).first?.page else {
  throw CocoaError(.fileReadCorruptFile)
}
let measurement = try await viewer.measurement(for: document)

enum ScaleProblem: Error { case checkMeasurements }
let reports = try await measurement.setPreset(.page(page: page), presetId: "metric-100")
guard case let .recalibrated(report)? = reports.first,
  report.error == nil, report.skipped.isEmpty, report.failed.isEmpty
else { throw ScaleProblem.checkMeasurements }
try Task.checkCancellation()

let start = Point(x: 72, y: 72)
let end = Point(x: 216, y: 72)
switch try await measurement.measureDistance(on: page, from: start, to: end) {
case let .value(readout): print("Would be:", readout.label)
case let .unavailable(reason):
  print("No value:", reason)
  throw ScaleProblem.checkMeasurements
}

let corners = [
  Point(x: 72, y: 300), Point(x: 216, y: 300), Point(x: 216, y: 400), Point(x: 72, y: 400),
]
guard case .value = try await measurement.measureArea(on: page, vertices: corners) else {
  throw ScaleProblem.checkMeasurements
}
try Task.checkCancellation()
let distance = try await measurement.createMeasurement(
  CreateMeasurementInput(kind: .distance, page: page, points: [start, end]))
try Task.checkCancellation()
let area = try await measurement.createMeasurement(
  CreateMeasurementInput(kind: .area, page: page, points: corners))

for reference in [distance, area] {
  switch try await measurement.readout(annotationJSON: reference) {
  case let .value(readout): print(readout.kind, readout.label, readout.perimeter ?? "")
  case let .unavailable(reason): print("No value:", reason)
  }
}

let annotations = try await viewer.annotations(for: document)
for info in try await annotations.list() {
  if case let .value(readout) = try await measurement.readout(info) {
    print(info.annotationRef, readout.label)
  }
}

try await viewer.destroy()
