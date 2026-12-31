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
      .alert("How long is this line?", isPresented: $isAsking, presenting: request) { drawn in
        TextField("Length", value: $length, format: .number)
        TextField("Unit", text: $unit)
        Button("Set scale") { Task { await calibrate(drawn) } }
        Button("Cancel", role: .cancel) { Task { await dismiss(drawn) } }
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
    do {
      let measurement = try await session.viewer.measurement(for: session.document)
      let events = measurement.events
      request = try await measurement.calibrationRequest()
      isAsking = request != nil
      for await event in events {
        switch event {
        case let .calibrationRequested(drawn):
          request = drawn
          isAsking = true
        case .calibrationDismissed, .calibrationCompleted:
          request = try await measurement.calibrationRequest()
          isAsking = request != nil
        default: break
        }
      }
    } catch {
      print("Can't follow calibration:", error)
    }
  }

  private func calibrate(_ request: MeasurementCalibrationRequest) async {
    do {
      let measurement = try await session.viewer.measurement(for: session.document)
      guard try await measurement.calibrationRequest() == request else { return }
      try Task.checkCancellation()
      let reports = try await measurement.calibrate(
        MeasurementCalibrateInput(
          page: request.page, from: request.from, to: request.to, value: length, unit: unit),
        options: MeasurementCalibrateOptions(applyTo: .page(page: request.page)))
      guard case let .recalibrated(report)? = reports.first,
        report.error == nil, report.skipped.isEmpty, report.failed.isEmpty
      else {
        print("Check the page scale and existing labels:", reports)
        return
      }
    } catch {
      print("Check the scale:", error)
      if !Task.isCancelled, let pending = try? await session.viewer.measurement(for: session.document)
        .calibrationRequest(), pending == request {
        isAsking = true
      }
    }
  }

  private func dismiss(_ request: MeasurementCalibrationRequest) async {
    do {
      let measurement = try await session.viewer.measurement(for: session.document)
      if try await measurement.calibrationRequest() == request {
        try Task.checkCancellation()
        try await measurement.dismissCalibration()
      }
    } catch {
      print("Can't dismiss calibration:", error)
    }
  }
}
