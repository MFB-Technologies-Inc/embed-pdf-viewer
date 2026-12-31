// Let the user draw a line of known length, ask what it measures, and set the page's scale.

import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI

struct CalibrateButton: View {
  let session: PDFReaderModel.Session
  @State private var operation: Task<Void, Never>?
  @State private var request: MeasurementCalibrationRequest?
  @State private var isAsking = false
  @State private var lengthText = ""
  @State private var unit = "m"

  var body: some View {
    Button("Set scale") {
      run { measurement in
        let pending = try await measurement.calibrationRequest()
        try Task.checkCancellation()
        if let pending {
          request = pending
          isAsking = true
          return
        }
        try await measurement.startCalibration()
      }
    }
      .disabled(operation != nil)
      .onDisappear { reset() }
      .onChange(of: session.document.id) { reset() }
      .task(id: session.document.id) { await follow() }
      .alert("How long is this line?", isPresented: $isAsking, presenting: request) { drawn in
        TextField("Length", text: $lengthText)
        TextField("Unit", text: $unit)
        Button("Set scale") {
          let enteredLength = lengthText
          let enteredUnit = unit
          run {
            try await calibrate(
              drawn, lengthText: enteredLength, unit: enteredUnit, with: $0)
          }
        }
        .disabled(validLength(lengthText) == nil || operation != nil)
        Button("Cancel", role: .cancel) {
          run { measurement in
            guard try await measurement.calibrationRequest() == drawn else { return }
            try Task.checkCancellation()
            try await measurement.dismissCalibration()
          }
        }
      }
  }

  private func reset() {
    operation?.cancel()
    operation = nil
    isAsking = false
    request = nil
    lengthText = ""
    unit = "m"
  }

  private func run(
    _ action: @escaping @MainActor (MeasurementCapability) async throws -> Void
  ) {
    guard operation == nil else { return }
    operation = Task { @MainActor in
      defer { if !Task.isCancelled { operation = nil } }
      do {
        try Task.checkCancellation()
        let measurement = try await session.viewer.measurement(for: session.document)
        try Task.checkCancellation()
        try await action(measurement)
      } catch {
        guard !Task.isCancelled else { return }
        print("Check the scale:", error)
        if let measurement = try? await session.viewer.measurement(for: session.document) {
          try? await showRequest(from: measurement)
        }
      }
    }
  }

  private func showRequest(from measurement: MeasurementCapability) async throws {
    let pending = try await measurement.calibrationRequest()
    try Task.checkCancellation()
    request = pending
    isAsking = pending != nil
  }

  private func follow() async {
    do {
      let measurement = try await session.viewer.measurement(for: session.document)
      let events = measurement.events
      try await showRequest(from: measurement)
      for await event in events {
        switch event {
        case .calibrationRequested, .calibrationDismissed, .calibrationCompleted:
          try await showRequest(from: measurement)
        default: break
        }
      }
    } catch {
      if !Task.isCancelled { print("Can't follow calibration:", error) }
    }
  }

  private func validLength(_ text: String) -> Double? {
    guard let value = text.wholeMatch(of: FloatingPointFormatStyle<Double>.number)?.output,
      value.isFinite, value > 0
    else { return nil }
    return value
  }

  private func calibrate(
    _ request: MeasurementCalibrationRequest,
    lengthText: String,
    unit: String,
    with measurement: MeasurementCapability
  ) async throws {
    guard let length = validLength(lengthText) else {
      try await showRequest(from: measurement)
      return
    }

    let availableUnits = try await measurement.units()
    try Task.checkCancellation()
    guard availableUnits.contains(unit) else {
      try await showRequest(from: measurement)
      return
    }

    guard try await measurement.calibrationRequest() == request else { return }
    try Task.checkCancellation()
    let reports = try await measurement.calibrate(
      MeasurementCalibrateInput(
        page: request.page, from: request.from, to: request.to,
        value: length, unit: unit),
      options: MeasurementCalibrateOptions(
        applyTo: .page(page: request.page)))
    try Task.checkCancellation()
    guard case let .recalibrated(report)? = reports.first,
      report.error == nil, report.skipped.isEmpty, report.failed.isEmpty
    else {
      print("Check the page scale and existing labels:", reports)
      return
    }
  }
}
