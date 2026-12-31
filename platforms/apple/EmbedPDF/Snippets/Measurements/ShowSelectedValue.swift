// Show the value of the selected measurement, and keep it right while people edit.

import EmbedPDF
import SwiftUI

struct SelectedMeasurement: View {
  let annotations: AnnotationCapability
  let measurement: MeasurementCapability
  @State private var readout: MeasurementReadout?

  var body: some View {
    VStack(alignment: .leading) {
      if let readout {
        Text(readout.label).font(.headline)
        if let perimeter = readout.perimeter { Text("Perimeter: \(perimeter)") }
      } else {
        Text("Select a measurement")
      }
    }
    .task {
      let events = annotations.events
      await read()
      for await event in events {
        switch event {
        case .selectionChanged, .updated, .resynced: await read()
        default: break
        }
      }
    }
    .task {
      for await event in measurement.events {
        if case .scaleChanged = event { await read() }
      }
    }
  }

  private func read() async {
    readout = nil
    guard let selected = try? await annotations.selected(), selected.count == 1,
      case let .value(value)? = try? await measurement.readout(selected[0]), !Task.isCancelled
    else { return }
    readout = value
  }
}
