import EmbedPDF
import Testing

extension BaseSuite {
  /// What an annotation import records in the undo history.
  @Suite
  struct AnnotationImportHistoryTests {
    static let square =
      #"{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}, "contents": "Loaded"}"#

    /// A bundle exported from one document, and a second document with
    /// history on to import it into.
    func opened() async throws -> (PDFViewer, String, AnnotationCapability, HistoryCapability) {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", history: true))
      try await viewer.start()
      let source = try await viewer.open(Fixture.data("report"))
      let sourceAnnotations = try await viewer.annotations(for: source)
      try await sourceAnnotations.refresh()
      _ = try await sourceAnnotations.create(Self.square, on: try await viewer.pages(of: source)[0].page)
      let bundle = try await sourceAnnotations.export()
      let target = try await viewer.open(Fixture.data("report"))
      let annotations = try await viewer.annotations(for: target)
      try await annotations.refresh()
      return (viewer, bundle, annotations, try await viewer.history(for: target))
    }

    @Test
    func anImportRecordsAnUndoStep() async throws {
      let (viewer, bundle, annotations, history) = try await opened()
      #expect(try await !history.canUndo())
      let result = try await annotations.import(bundle, optionsJSON: #"{"pages":"by-position"}"#)
      #expect(!result.annotationInfos.isEmpty)
      #expect(try await history.canUndo())
      try await viewer.destroy()
    }

    @Test
    func anImportWithHistoryOffLeavesNothingToUndo() async throws {
      let (viewer, bundle, annotations, history) = try await opened()
      let result = try await annotations.import(
        bundle, optionsJSON: #"{"pages":"by-position","history":false}"#)
      #expect(!result.annotationInfos.isEmpty)
      #expect(try await !history.canUndo())
      try await viewer.destroy()
    }
  }
}
