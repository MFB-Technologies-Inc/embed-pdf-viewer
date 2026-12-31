// A toolbar button for one stamp, found by its id, that shows as on while the stamp is armed.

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
    .task(id: session.document.id) { await follow() }
  }

  private func follow() async {
    stamp = nil
    isArmed = false
    guard let stamps = try? await session.viewer.stamps(), !Task.isCancelled else { return }
    let events = stamps.events
    await load(from: stamps)
    for await event in events {
      guard !Task.isCancelled else { return }
      switch event {
      case let .armChanged(document, asset) where document == session.document.id:
        isArmed = asset != nil && asset?.id == stamp?.id
      case .libraryChanged: await load(from: stamps)
      default: break
      }
    }
  }

  private func load(from stamps: StampCapability) async {
    stamp = nil
    isArmed = false
    let asset = try? await stamps.asset("house-stamps:Approved")
    let armed = try? await stamps.armedAsset(in: session.document)
    guard !Task.isCancelled else { return }
    stamp = asset
    isArmed = armed != nil && armed?.id == asset?.id
  }

  private func arm(_ isOn: Bool) async {
    guard let stamp else { return }
    do {
      let stamps = try await session.viewer.stamps()
      guard try await stamps.asset(stamp.id) == stamp else { return }
      if isOn {
        try await stamps.arm(stamp.id, in: session.document, targetWidth: 120)
      } else if try await stamps.armedAsset(in: session.document)?.id == stamp.id {
        try await stamps.disarm(in: session.document)
      }
    } catch {
      print("Couldn't arm \(stamp.label):", error)
    }
  }
}
