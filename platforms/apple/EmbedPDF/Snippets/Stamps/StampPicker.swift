// List stamps with previews. Tap a stamp to arm it, then tap an empty spot on the page.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.perform
@MainActor @Observable
final class StampActions {
  private let viewer: PDFViewer

  init(viewer: PDFViewer) {
    self.viewer = viewer
  }

  private(set) var paused = false
  private(set) var revision = 0
  private var pending: Task<Void, Never>?
  var busy: Bool { paused || pending != nil }

  func perform(
    _ asset: StampAsset, in session: PDFReaderModel.Session, revision expected: Int,
    arm: Bool, width: Double? = nil
  ) {
    guard session.viewer === viewer, !busy,
      expected == revision, asset.kind == .stamp
    else { return }
    pending = Task {
      defer {
        revision += 1
        pending = nil
      }
      do {
        let stamps = try await session.viewer.stamps()
        guard try await stamps.asset(asset.id) == asset else { return }
        if arm {
          try await stamps.arm(asset.id, in: session.document, targetWidth: width)
        } else if try await stamps.armedAsset(in: session.document)?.id == asset.id {
          try await stamps.disarm(in: session.document)
        }
        let current = try await stamps.armedAsset(in: session.document)
        if (current?.id == asset.id) != arm { print("Check the armed stamp") }
      } catch {
        print("Couldn't change the armed stamp:", error)
      }
    }
  }
}
// snippet.end

// snippet.change
extension StampActions {
  enum ChangeError: Error { case busy, stillArmed, unexpectedLibrary }

  func changeLibrary(
    documents: [DocumentInfo], viewer: PDFViewer,
    change: @MainActor (StampCapability) async throws -> Void
  ) async throws {
    guard viewer === self.viewer else {
      throw ChangeError.unexpectedLibrary
    }
    guard !paused else { throw ChangeError.busy }
    paused = true
    defer {
      revision += 1
      paused = false
    }
    await pending?.value
    try Task.checkCancellation()
    let stamps = try await viewer.stamps()
    for document in documents {
      try Task.checkCancellation()
      try await stamps.disarm(in: document)
      let drafts = try await viewer.annotations(for: document).drafts
      guard try await !drafts.hasArmedStamp() else { throw ChangeError.stillArmed }
    }
    try Task.checkCancellation()
    try await change(stamps)
  }
}
// snippet.end

// snippet.replace
extension StampActions {
  func replaceBundle(
    _ id: String, with bytes: Data, in viewer: PDFViewer, documents: [DocumentInfo]
  ) async throws {
    try await changeLibrary(documents: documents, viewer: viewer) { stamps in
      try await stamps.deleteLibrary(id)
      guard try await stamps.library(id) == nil else { throw ChangeError.unexpectedLibrary }
      let actual = try await stamps.importLibrary(bytes, options: StampImportOptions(id: id))
      guard actual == id else { throw ChangeError.unexpectedLibrary }
    }
  }
}
// snippet.end

struct StampPickerView: View {
  let actions: StampActions
  let session: PDFReaderModel.Session
  @State private var assets: [StampAsset] = []
  @State private var previews: [String: CGImage] = [:]
  @State private var armed: String?

  var body: some View {
    // snippet.picker
    let revision = actions.revision
    return ScrollView(.horizontal) {
      HStack {
        ForEach(assets, id: \.id) { asset in
          Button {
            guard loaded == revision else { return }
            actions.perform(asset, in: session, revision: revision, arm: armed != asset.id)
          } label: {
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
    .disabled(actions.busy || loaded != revision)
    .task(id: revision) { await follow(revision) }
    .onDisappear { loaded = nil }
    // snippet.end
  }

  @State private var loaded: Int?

  private func follow(_ revision: Int) async {
    loaded = nil
    assets = []
    previews.removeAll()
    armed = nil
    guard let stamps = try? await session.viewer.stamps(), !Task.isCancelled else { return }
    let events = stamps.events
    await load(from: stamps, revision: revision)
    for await event in events {
      guard !Task.isCancelled else { return }
      switch event {
      case let .armChanged(document, asset) where document == session.document.id: armed = asset?.id
      case .libraryChanged: await load(from: stamps, revision: revision)
      default: break
      }
    }
  }

  private func load(from stamps: StampCapability, revision: Int) async {
    loaded = nil
    assets = []
    previews.removeAll()
    let current = (try? await stamps.assets(StampAssetFilter(kind: .stamp))) ?? []
    let active = try? await stamps.armedAsset(in: session.document)?.id
    guard !Task.isCancelled else { return }
    assets = current
    armed = active
    loaded = revision
    for asset in current {
      guard !Task.isCancelled else { return }
      let image = try? await stamps.assetPreview(asset.id)?.image
      guard !Task.isCancelled else { return }
      previews[asset.id] = image
    }
  }
}
