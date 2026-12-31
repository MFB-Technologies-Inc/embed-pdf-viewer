// A toolbar button for one stamp, found by its id, that shows as on while the stamp is armed.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ApprovedButton: View {
  let session: PDFReaderModel.Session
  let revision: Int
  let busy: Bool
  let perform: (StampAsset, Bool, Double) -> Void
  @State private var loaded: Int?
  @State private var stamp: StampAsset?
  @State private var isArmed = false

  var body: some View {
    // snippet.button
    let asset = stamp
    return Toggle(
      asset?.label ?? "Approved",
      isOn: Binding(get: { isArmed }, set: { isOn in
        guard loaded == revision, let asset else { return }
        perform(asset, isOn, 120)
      })
    )
    .toggleStyle(.button)
    .disabled(busy || loaded != revision || asset == nil)
    .task(id: revision) { await follow() }
    .onDisappear { loaded = nil }
    // snippet.end
  }

  private func follow() async {
    loaded = nil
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
    loaded = nil
    stamp = nil
    isArmed = false
    let asset = try? await stamps.asset("house-stamps:Approved")
    let armed = try? await stamps.armedAsset(in: session.document)
    guard !Task.isCancelled else { return }
    guard asset?.kind == .stamp else { return }
    loaded = revision
    stamp = asset
    isArmed = armed != nil && armed?.id == asset?.id
  }
}
