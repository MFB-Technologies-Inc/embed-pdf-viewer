// Give a page a quarter-inch scale that reads in feet and inches.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().measurement(MeasurementConfig()))
try await viewer.start()
let document = try await viewer.open(data)
guard let page = try await viewer.pages(of: document).first?.page else {
  throw CocoaError(.fileReadCorruptFile)
}
let measurement = try await viewer.measurement(for: document)
// snippet.show

let quarterInch = PdfMeasurement(
  subtype: "rectilinear",
  ratio: "1/4 in = 1 ft",
  // A quarter inch is 18 points on the page, so each point is 1/18 of a foot.
  x: [PdfNumberFormat(unit: "ft", conversion: 1.0 / 18)],
  // Whole feet first, then what's left in inches, to the nearest sixteenth.
  distance: [
    PdfNumberFormat(unit: "ft", conversion: 1),
    PdfNumberFormat(unit: "in", conversion: 12, fraction: .fraction, precision: 16),
  ],
  area: [PdfNumberFormat(unit: "ft²", conversion: 1, precision: 100)])
enum ScaleProblem: Error { case checkMeasurements }
let reports = try await measurement.setScale(.page(page: page), measure: quarterInch)
guard case let .recalibrated(report)? = reports.first,
  report.error == nil, report.skipped.isEmpty, report.failed.isEmpty
else { throw ScaleProblem.checkMeasurements }
try Task.checkCancellation()

let reading = try await measurement.measureDistance(
  on: page, from: Point(x: 0, y: 0), to: Point(x: 100, y: 0))
switch reading {
case let .value(readout): print(readout.label)
case let .unavailable(reason): print("No value:", reason)
}
// snippet.hide
try await viewer.destroy()
