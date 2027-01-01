// Let the user draw a line of known length, ask what it measures, and set the page's scale.

import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI

@MainActor @Observable
final class Calibration {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  var operation: Task<Void, Never>?
  var message = ""
  var lengthText = ""
  var unit = "m"

  init(model: PDFReaderModel, session: PDFReaderModel.Session) {
    self.model = model
    self.session = session
  }

  var current: Bool {
    guard case let .ready(now) = model.phase else { return false }
    return now.reader === session.reader
  }
}

struct CalibrateButton: View {
  @Bindable var work: Calibration
  private var session: PDFReaderModel.Session { work.session }
  @State private var request: MeasurementCalibrationRequest?
  @State private var isAsking = false

  var body: some View {
    Button("Set scale") {
      run { measurement in
        let pending = try await measurement.calibrationRequest()
        guard work.current else { throw CancellationError() }
        if let pending {
          request = pending
          isAsking = true
          return
        }
        try await measurement.startCalibration()
        work.message = "Draw a line of known length."
      }
    }
      .disabled(work.operation != nil || !work.current)
      .onDisappear { isAsking = false }
      .task(id: ObjectIdentifier(session.reader)) {
        while let previous = work.operation {
          await previous.value
          guard !Task.isCancelled else { return }
        }
        guard !Task.isCancelled, work.current else { return }
        await follow()
      }
      .alert("How long is this line?", isPresented: $isAsking, presenting: request) { drawn in
        TextField("Length", text: $work.lengthText)
          .disabled(work.operation != nil)
        TextField("Unit", text: $work.unit)
          .disabled(work.operation != nil)
        Button("Set scale") {
          let enteredLength = work.lengthText
          let enteredUnit = work.unit
          run {
            try await calibrate(
              drawn, lengthText: enteredLength, unit: enteredUnit, with: $0)
          }
        }
        .disabled(validLength(work.lengthText) == nil || work.operation != nil || !work.current)
        Button("Cancel", role: .cancel) {
          run { measurement in
            guard try await measurement.calibrationRequest() == drawn else { return }
            guard work.current else { throw CancellationError() }
            try await measurement.dismissCalibration()
            clearInput()
            work.message = "Calibration dismissed."
          }
        }
      }
    if !work.message.isEmpty { Text(work.message) }
  }

  private func clearInput() {
    work.lengthText = ""
    work.unit = "m"
  }

  private func run(
    _ action: @escaping @MainActor (MeasurementCapability) async throws -> Void
  ) {
    guard work.current, work.operation == nil else { return }
    work.message = ""
    work.operation = Task { @MainActor in
      defer { work.operation = nil }
      do {
        guard work.current else { throw CancellationError() }
        let measurement = try await session.viewer.measurement(for: session.document)
        guard work.current else { throw CancellationError() }
        try await action(measurement)
      } catch {
        guard !Task.isCancelled else { return }
        work.message = "Check the scale: \(error.localizedDescription)"
        if let measurement = try? await session.viewer.measurement(for: session.document) {
          try? await showRequest(from: measurement)
        }
      }
    }
  }

  private func showRequest(from measurement: MeasurementCapability) async throws {
    let pending = try await measurement.calibrationRequest()
    try Task.checkCancellation()
    guard work.current else { return }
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
      if !Task.isCancelled { work.message = error.localizedDescription }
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
      work.message = "Choose a supported unit."
      try await showRequest(from: measurement)
      return
    }

    guard try await measurement.calibrationRequest() == request else { return }
    guard work.current else { throw CancellationError() }
    let reports = try await measurement.calibrate(
      MeasurementCalibrateInput(
        page: request.page, from: request.from, to: request.to,
        value: length, unit: unit),
      options: MeasurementCalibrateOptions(
        applyTo: .page(page: request.page)))
    try Task.checkCancellation()
    guard case let .recalibrated(report)? = reports.first else {
      work.message = "Check the page scale and existing labels: \(reports)"
      return
    }
    let unchanged = work.lengthText == lengthText && work.unit == unit
    if unchanged { clearInput() }

    guard report.error == nil, report.skipped.isEmpty, report.failed.isEmpty else {
      work.message = "Check the page scale and existing labels: \(reports)"
      return
    }
    work.message = unchanged
      ? "Scale set."
      : "Scale set. Your later input hasn't been applied."
  }
}
