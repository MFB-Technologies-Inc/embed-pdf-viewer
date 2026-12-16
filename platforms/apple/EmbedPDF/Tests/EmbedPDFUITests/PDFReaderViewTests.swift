#if canImport(UIKit)
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import Observation
import SwiftUI
import Testing
import UIKit

@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct PDFReaderViewTests {
  /// Records the revision `page`'s image showed each time the text `form`
  /// holds for `item` changed. Read inside the change itself: a later read
  /// could find the new image already up after an early drop.
  @MainActor
  final class HeldTextChanges {
    let form: FormLayerModel
    let item: FormFillItem
    let page: PageRef
    let reader: StageReaderModel
    private(set) var presented: [UInt64] = []

    init(form: FormLayerModel, item: FormFillItem, page: PageRef, reader: StageReaderModel) {
      self.form = form
      self.item = item
      self.page = page
      self.reader = reader
      arm()
    }

    private func arm() {
      withObservationTracking {
        _ = form.committedText(for: item)
      } onChange: {
        // The model is main-actor bound, so its changes are too.
        MainActor.assumeIsolated {
          self.presented.append(self.reader.presentedRevision(for: self.page))
          self.arm()
        }
      }
    }
  }

  /// A committed text stays in its box until the page image shows the
  /// re-render, not only until the stage asks for it, so the old value
  /// never shows in between.
  @Test
  func aCommittedTextHoldsUntilTheStagePresentsTheNewImage() async throws {
    let model = PDFReaderModel(features: [.forms])
    await model.open(try pluginFixture("form_fields"))
    guard case let .ready(session) = model.phase else {
      Issue.record("the document did not open: \(model.phase)")
      return
    }
    let form = try #require(session.form)
    let reader = session.reader
    let page = try #require(session.pages.first).page
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    window.rootViewController = UIHostingController(rootView: PDFReaderView(model: model))
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    let field = try #require(
      try await session.viewer.form(for: session.document).fields().first { $0.name == "billing.name" })
    try #require(
      try await waitUntil { form.items(on: page).contains { $0.fieldRef == field.fieldRef } },
      "the field's box did not load")
    let name = try #require(form.items(on: page).first { $0.fieldRef == field.fieldRef })
    // An image of a later revision than the first says the page is drawn.
    try await reader.render.invalidate([page], scope: .annotations)
    try #require(
      try await waitUntil {
        reader.presentedRevision(for: page) > 0
          && reader.presentedRevision(for: page) == reader.renderRevision(for: page)
      }, "the page was not drawn")

    // The first revision the commit asks for; its image shows the new value.
    let target = reader.renderRevision(for: page) + 1
    let changes = HeldTextChanges(form: form, item: name, page: page, reader: reader)
    await form.commitText("WWWWWWWW", for: name)
    // Held once, let go once.
    try #require(try await waitUntil { changes.presented.count >= 2 }, "the text stayed held")
    let presented = changes.presented[1]
    #expect(presented >= target, "the text went at presented revision \(presented), before \(target)")
    // The text went because the page was drawn, not because it unloaded.
    #expect(!form.items(on: page).isEmpty)
    await model.close()
  }
}
#endif
