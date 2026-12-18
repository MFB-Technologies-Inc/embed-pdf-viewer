import CustomDump
import EmbedPDF
import Testing

extension BaseSuite {
  /// What create, update and delete record in the undo history, and
  /// `history: false` keeping a change out of it.
  @Suite
  struct AnnotationWriteHistoryTests {
    static let square = SquareAnnotationDraft(box: Rect(x: 72, y: 72, width: 100, height: 50))
    static let moved = SquareAnnotationPatch(box: Rect(x: 200, y: 200, width: 100, height: 50))

    func opened() async throws -> (PDFViewer, AnnotationCapability, HistoryCapability, PageRef) {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", history: true))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      let annotations = try await viewer.annotations(for: document)
      try await annotations.refresh()
      let page = try await viewer.pages(of: document)[0].page
      return (viewer, annotations, try await viewer.history(for: document), page)
    }

    /// Undoes or redoes, and answers the `.undone` event's `skipped`.
    func step(_ history: HistoryCapability, redo: Bool = false) async throws -> UInt64? {
      let stream = history.events
      let undone = Task { () -> UInt64? in
        for await event in stream {
          if case .undone(_, _, let skipped) = event { return skipped }
        }
        return nil
      }
      if redo { try await history.redo() } else { try await history.undo() }
      return await undone.value
    }

    @Test
    func changesWithHistoryOffLeaveNothingToUndo() async throws {
      let (viewer, annotations, history, page) = try await opened()
      let made = try await annotations.create(Self.square, on: page, history: false)
      try await annotations.update(made, SquareAnnotationPatch(contents: "From the server"), history: false)
      let contents = try await annotations.get(made)?.contents
      expectNoDifference(contents, "From the server")
      try await annotations.delete(made, history: false)
      #expect(try await annotations.get(made) == nil)
      #expect(try await !history.canUndo())
      #expect(try await !history.canRedo())
      try await viewer.destroy()
    }

    @Test
    func theJSONFormsTakeHistoryOffToo() async throws {
      let (viewer, annotations, history, page) = try await opened()
      let made = try await annotations.create(
        #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#, on: page, history: false)
      try await annotations.update(made, #"{"contents":"From the server"}"#, history: false)
      #expect(try await !history.canUndo())
      try await viewer.destroy()
    }

    @Test
    func changesRecordAnUndoStepByDefault() async throws {
      let (viewer, annotations, history, page) = try await opened()
      let made = try await annotations.create(Self.square, on: page)
      let created = try await history.undoLabel()?.key
      expectNoDifference(created, "annotation.create")
      try await annotations.update(made, Self.moved)
      let updated = try await history.undoLabel()?.key
      expectNoDifference(updated, "annotation.update")
      try await annotations.delete(made)
      let deleted = try await history.undoLabel()?.key
      expectNoDifference(deleted, "annotation.delete")
      try await viewer.destroy()
    }

    @Test
    func anUndoAfterAnUnrecordedDeleteOfItsAnnotationBringsNothingBack() async throws {
      let (viewer, annotations, history, page) = try await opened()
      let loaded = try await annotations.create(Self.square, on: page, history: false)
      try await annotations.update(loaded, Self.moved)
      try await annotations.delete(loaded, history: false)
      #expect(try await history.canUndo())
      let skipped = try await step(history)
      expectNoDifference(skipped, 1)
      #expect(try await annotations.get(loaded) == nil)
      #expect(try await !history.canUndo())
      #expect(try await !history.canRedo())
      try await viewer.destroy()
    }

    @Test
    func anUnrecordedChangeKeepsTheRedoStack() async throws {
      let (viewer, annotations, history, page) = try await opened()
      let mine = try await annotations.create(Self.square, on: page)
      let undone = try await step(history)
      expectNoDifference(undone, 0)
      let theirs = try await annotations.create(Self.square, on: page, history: false)
      #expect(try await history.canRedo())
      let redone = try await step(history, redo: true)
      expectNoDifference(redone, 0)
      #expect(try await annotations.get(mine) != nil)
      #expect(try await annotations.get(theirs) != nil)
      try await viewer.destroy()
    }
  }
}
