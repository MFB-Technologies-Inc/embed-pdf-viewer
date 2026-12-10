import CustomDump
import EmbedPDF
import EmbedPDFModels
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct PresentedRevisionTests {
  /// An invalidation moves the render revision at once, but the page image
  /// still shows the old render until a new one lands: the presented
  /// revision waits for the image to record it.
  @Test
  func thePresentedRevisionMovesOnlyWhenThePageImageRecordsIt() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let pages = try await viewer.pages(of: document)
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let page = pages[0].page
    expectNoDifference(model.presentedRevision(for: page), 0)
    try await expectObserved({ model.renderRevision(for: page) }, equals: 1) {
      try await model.render.invalidate([page], scope: .annotations)
    }
    expectNoDifference(model.presentedRevision(for: page), 0)
    try await expectObserved({ model.presentedRevision(for: page) }, equals: 1) {
      model.pagePresented(page, revision: 1)
    }
    // A render for an older revision that lands late moves nothing back.
    model.pagePresented(page, revision: 0)
    expectNoDifference(model.presentedRevision(for: page), 1)
    expectNoDifference(model.presentedRevision(for: pages[1].page), 0)
    try await viewer.destroy()
  }
}
