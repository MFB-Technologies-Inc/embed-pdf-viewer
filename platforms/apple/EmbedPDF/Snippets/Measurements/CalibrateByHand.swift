// Let the user draw a line of known length, ask what it measures, and set the page's scale.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct CalibrateButton: View {
  let session: PDFReaderModel.Session
  @State private var request: MeasurementCalibrationRequest?
  @State private var isAsking = false
  @State private var length = 1.0
  @State private var unit = "m"

  var body: some View {
    Button("Set scale") { Task { await start() } }
      .task(id: session.document.id) { await follow() }
      .alert("How long is this line?", isPresented: $isAsking) {
        TextField("Length", value: $length, format: .number)
        TextField("Unit", text: $unit)
        Button("Set scale") { Task { await calibrate() } }
        Button("Cancel", role: .cancel) { Task { await dismiss() } }
      }
  }

  private func start() async {
    do {
      try await session.viewer.measurement(for: session.document).startCalibration()
    } catch {
      print("Can't calibrate:", error)
    }
  }

  private func follow() async {
    guard let measurement = try? await session.viewer.measurement(for: session.document) else { return }
    for await event in measurement.events {
      if case let .calibrationRequested(drawn) = event {
        request = drawn
        isAsking = true
      }
    }
  }

  private func calibrate() async {
    guard let request else { return }
    do {
      let measurement = try await session.viewer.measurement(for: session.document)
      try await measurement.calibrate(
        MeasurementCalibrateInput(
          page: request.page, from: request.from, to: request.to, value: length, unit: unit),
        options: MeasurementCalibrateOptions(applyTo: .page(page: request.page)))
    } catch {
      print("The scale wasn't set:", error)
    }
  }

  private func dismiss() async {
    try? await session.viewer.measurement(for: session.document).dismissCalibration()
  }
}
