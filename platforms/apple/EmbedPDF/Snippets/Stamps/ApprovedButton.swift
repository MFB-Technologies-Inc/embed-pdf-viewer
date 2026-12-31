// A toolbar button for one stamp, found by its name, that shows as on while the stamp is armed.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ApprovedButton: View {
  let session: PDFReaderModel.Session
  @State private var stamp: StampAsset?
  @State private var isArmed = false

  var body: some View {
    Toggle(
      stamp?.label ?? "Approved",
      isOn: Binding(get: { isArmed }, set: { isOn in Task { await arm(isOn) } })
    )
    .toggleStyle(.button)
    .disabled(stamp == nil)
    .task { await follow() }
  }

  private func follow() async {
    guard let stamps = try? await session.viewer.stamps() else { return }
    let events = stamps.events
    // The name is the same in every language, the label isn't.
    stamp = (try? await stamps.assets())?.first { $0.name == "Approved" }
    let armed = try? await stamps.armedAsset(in: session.document)
    isArmed = armed != nil && armed?.id == stamp?.id
    for await event in events {
      switch event {
      case let .armChanged(document, asset) where document == session.document.id:
        isArmed = asset != nil && asset?.id == stamp?.id
      case .libraryChanged:
        stamp = (try? await stamps.assets())?.first { $0.name == "Approved" }
      default: break
      }
    }
  }

  private func arm(_ isOn: Bool) async {
    guard let stamp else { return }
    do {
      let stamps = try await session.viewer.stamps()
      if isOn {
        try await stamps.arm(stamp.id, in: session.document, targetWidth: 120)
      } else {
        try await stamps.disarm(in: session.document)
      }
    } catch {
      print("Couldn't arm \(stamp.label):", error)
    }
  }
}
