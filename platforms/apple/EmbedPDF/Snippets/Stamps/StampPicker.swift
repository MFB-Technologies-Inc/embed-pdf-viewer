// List every stamp with its preview. A tap arms it, and the next tap on a page places it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct StampPickerView: View {
  let session: PDFReaderModel.Session
  @State private var assets: [StampAsset] = []
  @State private var previews: [String: CGImage] = [:]
  @State private var armed: String?

  var body: some View {
    ScrollView(.horizontal) {
      HStack {
        ForEach(assets, id: \.id) { asset in
          Button { Task { await arm(asset) } } label: {
            if let preview = previews[asset.id] {
              Image(decorative: preview, scale: 1).resizable().scaledToFit().frame(width: 96, height: 40)
            } else {
              Text(asset.label)
            }
          }
          .accessibilityLabel(asset.label)
          .buttonStyle(.bordered)
          .tint(armed == asset.id ? .accentColor : .secondary)
        }
      }
    }
    .task { await follow() }
  }

  private func follow() async {
    guard let stamps = try? await session.viewer.stamps() else { return }
    let events = stamps.events
    await load(from: stamps)
    for await event in events {
      switch event {
      case let .armChanged(document, asset) where document == session.document.id: armed = asset?.id
      case .libraryChanged: await load(from: stamps)
      default: break
      }
    }
  }

  private func load(from stamps: StampCapability) async {
    assets = (try? await stamps.assets(StampAssetFilter(kind: .stamp))) ?? []
    armed = try? await stamps.armedAsset(in: session.document)?.id
    for asset in assets where previews[asset.id] == nil {
      previews[asset.id] = try? await stamps.assetPreview(asset.id)?.image
    }
  }

  private func arm(_ asset: StampAsset) async {
    do {
      let stamps = try await session.viewer.stamps()
      if armed == asset.id {
        try await stamps.disarm(in: session.document)
      } else {
        try await stamps.arm(asset.id, in: session.document)
      }
    } catch {
      print("Couldn't arm \(asset.label):", error)
    }
  }
}
