import CustomDump
import EmbedPDF
import Foundation
import Testing

/// Poll for what another thread does, for up to ten seconds.
func eventually(
  _ what: String, sourceLocation: SourceLocation = #_sourceLocation,
  _ done: () async throws -> Bool
) async throws {
  let deadline = ContinuousClock.now + .seconds(10)
  while try await !done() {
    guard ContinuousClock.now < deadline else {
      Issue.record("\(what) never happened", sourceLocation: sourceLocation)
      return
    }
    try await Task.sleep(for: .milliseconds(5))
  }
}

final class Saver: ViewerFileSaver {
  typealias Body = @Sendable (ViewerFile, SaveFileContext) async throws -> SaveOutcome
  let files = LockIsolated<[(file: ViewerFile, context: SaveFileContext)]>([])
  private let body: Body
  init(_ body: @escaping Body = { _, _ in .saved }) { self.body = body }
  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    files.withValue { $0.append((file, context)) }
    return try await body(file, context)
  }
}

final class Opener: ViewerURIOpener {
  struct Opened: Equatable {
    var address: String
    var documentID: String?
  }
  let opened = LockIsolated<[Opened]>([])
  let fails: Bool
  init(fails: Bool = false) { self.fails = fails }
  func openURI(_ address: String, documentID: String?) async throws {
    opened.withValue { $0.append(Opened(address: address, documentID: documentID)) }
    if fails { throw PDFError(.permissionDenied, detail: "no browser") }
  }
}

final class Presenter: ViewerAlertPresenter {
  struct Shown: Equatable {
    var message: String
    var title: String?
    var documentID: String?
  }
  let shown = LockIsolated<[Shown]>([])
  func alert(_ message: String, title: String?, documentID: String?) async {
    shown.withValue { $0.append(Shown(message: message, title: title, documentID: documentID)) }
  }
}

final class Picker: ViewerFilePicker {
  let requests = LockIsolated<[PickFileRequest]>([])
  private let answer: @Sendable () throws -> ViewerFile?
  init(_ answer: @escaping @Sendable () throws -> ViewerFile?) { self.answer = answer }
  func pickFile(_ request: PickFileRequest) async throws -> ViewerFile? {
    requests.withValue { $0.append(request) }
    return try answer()
  }
}

extension BaseSuite {
  @Suite struct ViewerPlatformTests {
    static let target = "https://example.invalid/target"

    struct Rig {
      let viewer: PDFViewer
      let document: DocumentInfo
      let page: PageRef

      func followLink() async throws -> LinkActivation? {
        let link = try await viewer.link(for: document)
        try await link.ensureLoaded(page)
        return try await link.activate(at: Point(x: 100, y: 145), on: page)
      }
      func run(_ root: String) async throws -> ActionNodeStatus? {
        let tree = try PdfActionTree.decode(
          json: #"{"root":\#(root),"incomplete":false,"warningFlags":0,"warnings":[]}"#)
        return try await viewer.actions(for: document)
          .execute(tree, context: ActionsTests.user).nodes.first?.status
      }
      func stamps() async throws -> Int {
        try await viewer.annotations(for: document).list().filter { $0.subtype == .stamp }.count
      }
    }

    func rig(actions: ActionsConfig? = nil) async throws -> Rig {
      let viewer = try PDFViewer(
        ViewerConfig(
          metadata: true, interaction: true, link: true, annotation: "", outline: true, commands: true,
          standardCommands: [.document], actions: actions))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("features"))
      try await viewer.annotations(for: document).refresh()
      return Rig(viewer: viewer, document: document, page: try await viewer.pages(of: document)[0].page)
    }

    func code(_ body: () async throws -> some Any) async -> PDFError.Code? {
      do {
        _ = try await body()
        return nil
      } catch { return (error as? PDFError)?.code }
    }

    // MARK: Saving

    /// A document that has actions for before and after a save. The viewer
    /// runs the second only once the file counts as saved, where it also
    /// takes the document's unsaved mark away, and Swift can't read the mark.
    /// So these tests read those events: `["willSave"]` is a save that stored
    /// nothing and left the changes unsaved.
    struct SaveRig {
      let viewer: PDFViewer
      let document: DocumentInfo
      let commands: CommandsCapability
      let events: LockIsolated<[String]>

      /// The save events so far, once `count` have come.
      func saves(_ count: Int) async throws -> [String] {
        try await eventually("\(count) save events") { events.value.count >= count }
        return events.value
      }
      func change(_ title: String) async throws {
        _ = try await viewer.metadata(for: document).update(MetadataPatch(title: title))
      }
      func download() async throws {
        _ = try await commands.execute("document:download", document: document)
      }
    }

    static let stored = ["willSave", "didSave"]
    static let notStored = ["willSave"]

    func saveRig() async throws -> SaveRig {
      let viewer = try PDFViewer(
        ViewerConfig(
          metadata: true, commands: true, standardCommands: [.document],
          actions: ActionsConfig(openSequence: .off)))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("document_actions"))
      let seen = LockIsolated<[String]>([])
      let actions = try await viewer.actions(for: document)
      let stream = actions.events
      Task {
        for await event in stream {
          guard case let .executed(event) = event else { continue }
          // The event doesn't name itself, but each script does.
          for name in ["willSave", "didSave"] where event.tree.json().contains("var \(name)") {
            seen.withValue { $0.append(name) }
          }
        }
      }
      let rig = SaveRig(
        viewer: viewer, document: document, commands: try await viewer.commands(), events: seen)
      try await rig.change("One")
      return rig
    }

    @Test func aStoredFileIsTheDocumentAndCountsAsSaved() async throws {
      let rig = try await saveRig()
      let saver = Saver()
      try rig.viewer.setPlatform(saver)
      let outcome = try await rig.viewer.saveDocument(rig.document)
      expectNoDifference(outcome, .saved)
      let events = try await rig.saves(2)
      expectNoDifference(events, Self.stored)
      let saved = try #require(saver.files.value.first)
      expectNoDifference(saved.file.name, "document.pdf")
      expectNoDifference(saved.file.contentType, "application/pdf")
      expectNoDifference(saved.context, SaveFileContext(documentId: rig.document.id, kind: .document))
      let again = try await rig.viewer.open(saved.file.bytes)
      let metadata = try await rig.viewer.metadata(for: again)
      try await metadata.ensureLoaded()
      let title = try await metadata.snapshot()?.title
      expectNoDifference(title, "One")
      try await rig.viewer.destroy()
    }

    @Test func aCancelledSaveStoresNothingAndTheNextOneRuns() async throws {
      let rig = try await saveRig()
      try rig.viewer.setPlatform(Saver { _, _ in .cancelled })
      let outcome = try await rig.viewer.saveDocument(rig.document)
      expectNoDifference(outcome, .cancelled)
      // The command doesn't fail either, as upstream's doesn't.
      try await rig.download()
      try rig.viewer.setPlatform(Saver())
      let next = try await rig.viewer.saveDocument(rig.document)
      expectNoDifference(next, .saved)
      let events = try await rig.saves(4)
      expectNoDifference(events, Self.notStored + Self.notStored + Self.stored)
      try await rig.viewer.destroy()
    }

    @Test func whatTheAppThrowsIsWhatTheSaveThrowsAndNothingCountsAsSaved() async throws {
      let rig = try await saveRig()
      try rig.viewer.setPlatform(Saver { _, _ in throw PDFError(.permissionDenied, detail: "read-only folder") })
      await #expect {
        try await rig.viewer.saveDocument(rig.document)
      } throws: {
        ($0 as? PDFError)?.code == .permissionDenied && ($0 as? PDFError)?.detail == "read-only folder"
      }
      try rig.viewer.setPlatform(Saver { _, _ in throw HostError.Failed(detail: "the disk is full") })
      await #expect {
        try await rig.viewer.saveDocument(rig.document)
      } throws: {
        ($0 as? PDFError)?.code == .operationFailed && ($0 as? PDFError)?.detail == "the disk is full"
      }
      try rig.viewer.setPlatform(Saver())
      _ = try await rig.viewer.saveDocument(rig.document)
      let events = try await rig.saves(4)
      expectNoDifference(events, Self.notStored + Self.notStored + Self.stored)
      try await rig.viewer.destroy()
    }

    /// Only the returned `.cancelled` is the user's. An app's own time limit or
    /// cancelled task ends in an error that reads like one, and still fails.
    @Test func aCancellationTheAppThrowsFailsTheSave() async throws {
      let rig = try await saveRig()
      let bodies: [(String, Saver.Body)] = [
        ("operation cancelled", { _, _ in throw CancellationError() }),
        ("stopped", { _, _ in throw PDFError(.operationCancelled, detail: "stopped") }),
        // Rust reads an engine's own code for an abort as a cancel, and the
        // name under a code it doesn't know.
        ("gone", { _, _ in throw PDFError("Aborted", detail: "gone", name: "EngineError") }),
        ("no space", { _, _ in throw PDFError("quota-exceeded", detail: "no space", name: "AbortError") }),
        ("full", { _, _ in throw PDFError("quota-exceeded", detail: "full", name: "QuotaError") }),
        ("the time is up", { _, _ in throw PDFError(.operationFailed, detail: "the time is up") }),
        (
          "operation cancelled",
          { _, _ in
            // A time limit, as an app writes one.
            try await withThrowingTaskGroup(of: SaveOutcome.self) { group in
              group.addTask {
                try await Task.sleep(for: .seconds(60))
                return .saved
              }
              group.addTask {
                try await Task.sleep(for: .milliseconds(5))
                throw CancellationError()
              }
              defer { group.cancelAll() }
              return try await group.next() ?? .cancelled
            }
          }
        ),
        (
          "operation cancelled",
          { _, _ in
            let upload = Task { try await Task.sleep(for: .seconds(60)) }
            upload.cancel()
            try await upload.value
            return .saved
          }
        ),
      ]
      for (detail, body) in bodies {
        try rig.viewer.setPlatform(Saver(body))
        await #expect("\(detail)") {
          try await rig.viewer.saveDocument(rig.document)
        } throws: {
          ($0 as? PDFError)?.code == .operationFailed && ($0 as? PDFError)?.detail == detail
        }
        let command = await code { try await rig.download() }
        expectNoDifference(command, .operationFailed)
      }
      try rig.viewer.setPlatform(Saver())
      _ = try await rig.viewer.saveDocument(rig.document)
      let events = try await rig.saves(18)
      expectNoDifference(events, Array(repeating: "willSave", count: 16) + Self.stored)
      try await rig.viewer.destroy()
    }

    /// Once the app has the file, only its answer ends the save.
    @Test func cancellingTheTaskOnceTheAppHasTheFileChangesNothing() async throws {
      let rig = try await saveRig()
      let (go, going) = AsyncStream<Void>.makeStream()
      let saver = Saver { _, _ in
        for await _ in go {}
        return .saved
      }
      try rig.viewer.setPlatform(saver)
      let task = Task { try await rig.viewer.saveDocument(rig.document) }
      try await eventually("the file") { !saver.files.value.isEmpty }
      task.cancel()
      going.finish()
      let outcome = try await task.value
      expectNoDifference(outcome, .saved)
      let events = try await rig.saves(2)
      expectNoDifference(events, Self.stored)
      try await rig.viewer.destroy()
    }

    @Test func aSaveCanAskTheViewerForTheDocument() async throws {
      let rig = try await saveRig()
      let read = LockIsolated(0)
      try rig.viewer.setPlatform(
        Saver { [weak viewer = rig.viewer, document = rig.document] _, _ in
          let bytes = try await viewer?.save(document)
          read.withValue { $0 = bytes?.count ?? 0 }
          return .saved
        })
      let outcome = try await rig.viewer.saveDocument(rig.document)
      expectNoDifference(outcome, .saved)
      #expect(read.value > 0)
      try await rig.viewer.destroy()
    }

    @Test func withNobodyToSaveTheCallAndTheCommandAreUnsupportedAndNothingIsSaved() async throws {
      let rig = try await saveRig()
      for platform in [nil, Opener() as any ViewerPlatform] {
        try rig.viewer.setPlatform(platform)
        let ofCall = await code { try await rig.viewer.saveDocument(rig.document) }
        let ofCommand = await code { try await rig.download() }
        expectNoDifference([ofCall, ofCommand], [.unsupported, .unsupported])
      }
      // Only the save that somebody does comes to an event.
      try rig.viewer.setPlatform(Saver())
      _ = try await rig.viewer.saveDocument(rig.document)
      let events = try await rig.saves(2)
      expectNoDifference(events, Self.stored)
      try await rig.viewer.destroy()
    }

    /// A commands platform that says nothing about files still saves them, and
    /// one that is there for the clipboard alone leaves them to the saver.
    @Test func aCommandsPlatformThatSavesNoFilesLeavesThemToTheSaver() async throws {
      let rig = try await saveRig()
      let (old, saver) = (OldPlatform(), Saver())
      try rig.viewer.setPlatform(saver)
      rig.viewer.setCommandsPlatform(old)
      try await rig.download()
      expectNoDifference([old.saves.value, saver.files.value.count], [1, 0])
      rig.viewer.setCommandsPlatform(old, savesFiles: false)
      try await rig.download()
      expectNoDifference([old.saves.value, saver.files.value.count], [1, 1])
      let events = try await rig.saves(4)
      expectNoDifference(events, Self.stored + Self.stored)
      try await rig.viewer.destroy()
    }

    @Test func aCommandsPlatformThatThrowsFailsTheCommandAndNothingCountsAsSaved() async throws {
      let rig = try await saveRig()
      rig.viewer.setCommandsPlatform(OldPlatform(fails: true))
      let error = await code { try await rig.download() }
      expectNoDifference(error, .operationFailed)
      rig.viewer.setCommandsPlatform(OldPlatform())
      try await rig.download()
      let events = try await rig.saves(3)
      expectNoDifference(events, Self.notStored + Self.stored)
      try await rig.viewer.destroy()
    }

    @Test func saveDocumentCancelsWhenTheTaskIsCancelled() async throws {
      let rig = try await saveRig()
      let saver = Saver()
      try rig.viewer.setPlatform(saver)
      await expectCancelledBeforeItStarts { try await rig.viewer.saveDocument(rig.document) }
      #expect(saver.files.value.isEmpty)
      try await rig.viewer.destroy()
    }

    // MARK: Addresses

    /// Whoever listens, exactly one side opens the address: with an opener,
    /// neither the answer nor the event is the `.uri` an app opens itself.
    @Test func aLinkIsOpenedOnceByTheOpenerOrByTheApp() async throws {
      let rig = try await rig()
      let link = try await rig.viewer.link(for: rig.document)
      var events = link.events.makeAsyncIterator()
      func heard() async -> LinkActivation? {
        while let event = await events.next() {
          if case let .activated(event) = event { return event.activation }
        }
        return nil
      }
      let without = try await rig.followLink()
      expectNoDifference(without, .uri(uri: Self.target))
      let heardWithout = await heard()
      expectNoDifference(heardWithout, .uri(uri: Self.target))

      let opener = Opener()
      try rig.viewer.setPlatform(opener)
      let with = try await rig.followLink()
      expectNoDifference(with, .openedUri(address: Self.target))
      let heardWith = await heard()
      expectNoDifference(heardWith, .openedUri(address: Self.target))
      try await eventually("the address") { !opener.opened.value.isEmpty }
      try await rig.viewer.destroy()
      expectNoDifference(opener.opened.value, [.init(address: Self.target, documentID: rig.document.id)])
    }

    @Test func anActionsAddressArrivesWholeAndAFailureIsReported() async throws {
      let rig = try await rig(actions: ActionsConfig(openSequence: .off))
      let opener = Opener(fails: true)
      try rig.viewer.setPlatform(opener)
      var errors = rig.viewer.observeReportedErrors().makeAsyncIterator()
      let status = try await rig.run(#"{"type":"uri","subtype":"URI","uri":"www.a.test","isMap":false,"next":[]}"#)
      expectNoDifference(status, .executed)
      let refused = try await rig.run(#"{"type":"uri","subtype":"URI","uri":"a.test/x","isMap":false,"next":[]}"#)
      expectNoDifference(refused, .blocked)
      let reported = await errors.next()
      expectNoDifference(reported?.detail, "openUri failed")
      expectNoDifference(opener.opened.value.map(\.address), ["https://www.a.test"])
      try await rig.viewer.destroy()
    }

    /// An app with an ``ActionUiHandler`` from before, and nothing new set.
    @Test func anExistingActionHandlerStillGetsEveryAddress() async throws {
      let rig = try await rig(actions: ActionsConfig(openSequence: .off))
      let ui = RecordingUI()
      let registration = try await rig.viewer.actions(for: rig.document).setUIHandler(ui)
      let followed = try await rig.followLink()
      expectNoDifference(followed, .dispatched)
      try await eventually("the address") { !ui.opened.isEmpty }
      expectNoDifference(ui.opened, [Self.target])
      registration.unregister()
      try await rig.viewer.destroy()
    }

    /// One that says it opens no address leaves them to the opener.
    @Test func aHandlerThatOnlyPrintsLeavesTheAddressesToTheOpener() async throws {
      let rig = try await rig(actions: ActionsConfig(openSequence: .off))
      let (ui, opener) = (RecordingUI(), Opener())
      try rig.viewer.setPlatform(opener)
      _ = try await rig.viewer.actions(for: rig.document)
        .setUIHandler(ui, support: ActionUiSupport(alert: false, gotoPage: false, openUri: false))
      _ = try await rig.followLink()
      try await eventually("the address") { !opener.opened.value.isEmpty }
      let printed = try await rig.run(#"{"type":"named","subtype":"Named","name":"Print","next":[]}"#)
      expectNoDifference(printed, .executed)
      expectNoDifference(ui.opened, [])
      // The document's own Print action comes without a context.
      expectNoDifference(ui.prints.map { $0 == nil }, [true])
      try await rig.viewer.destroy()
    }

    // MARK: Files

    @Test func aPickedFileIsPlacedAndNoneIsNot() async throws {
      let rig = try await rig()
      let png = ViewerFile(name: "tiny.png", contentType: "image/png", bytes: try AnnotationTests().tinyPng())
      let interaction = try await rig.viewer.interaction(for: rig.document)
      let drafts = try await rig.viewer.annotations(for: rig.document).drafts
      let none = Picker { nil }
      try rig.viewer.setPlatform(none)
      try await interaction.activateTool(.stamp)
      #expect(try await drafts.requestStamp(at: Point(x: 40, y: 60), on: rig.page))
      try await eventually("the first request") { !none.requests.value.isEmpty }
      let before = try await rig.stamps()
      expectNoDifference(before, 0)

      let picker = Picker { png }
      try rig.viewer.setPlatform(picker)
      #expect(try await drafts.requestStamp(at: Point(x: 40, y: 60), on: rig.page))
      try await eventually("the stamp") { try await rig.stamps() == 1 }
      let request = try #require(picker.requests.value.first)
      expectNoDifference(request.kind, .stamp)
      expectNoDifference(request.documentId, rig.document.id)
      expectNoDifference(request.tool, PickFileTool(id: "stamp", page: rig.page, point: Point(x: 40, y: 60)))
      try await rig.viewer.destroy()
    }

    // MARK: Messages

    @Test func aScriptsMessageIsShown() async throws {
      let rig = try await rig(
        actions: ActionsConfig(
          openSequence: .off,
          javascript: ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory())))
      let presenter = Presenter()
      try rig.viewer.setPlatform(presenter)
      let status = try await rig.run(
        #"{"type":"javascript","subtype":"JavaScript","script":"app.alert('Hello', 0, 0, 'Form')","next":[]}"#)
      expectNoDifference(status, .executed)
      try await eventually("the message") { !presenter.shown.value.isEmpty }
      expectNoDifference(
        presenter.shown.value, [.init(message: "Hello", title: "Form", documentID: rig.document.id)])
      try await rig.viewer.destroy()
    }

    // MARK: The platform itself

    @Test func aPlatformThatDoesNothingIsRefusedAndTheOneBeforeStays() async throws {
      struct Empty: EmbedPDF.ViewerPlatform {}
      let rig = try await rig()
      try rig.viewer.setPlatform(Opener())
      #expect { try rig.viewer.setPlatform(Empty()) } throws: { ($0 as? PDFError)?.code == .invalidInput }
      let followed = try await rig.followLink()
      expectNoDifference(followed, .openedUri(address: Self.target))
      try await rig.viewer.destroy()
    }

    /// The viewer holds the platform, and lets it go when it's destroyed or
    /// when it gets another.
    @Test func thePlatformIsReleasedAfterDestroyAndWhenItIsReplaced() async throws {
      let rig = try await rig()
      weak var first: Saver?
      weak var second: Saver?
      do {
        let one = Saver()
        first = one
        try rig.viewer.setPlatform(one)
      }
      #expect(first != nil)
      do {
        let two = Saver()
        second = two
        try rig.viewer.setPlatform(two)
      }
      _ = try await rig.viewer.saveDocument(rig.document)
      try await eventually("the first platform's end") { first == nil }
      #expect(second != nil)
      try await rig.viewer.destroy()
      try await eventually("the second platform's end") { second == nil }
    }
  }
}

final class OldPlatform: StandardCommandsPlatform {
  let saves = LockIsolated(0)
  let fails: Bool
  init(fails: Bool = false) { self.fails = fails }
  func saveFile(bytes: Data, fileName: String, contentType: String) throws {
    if fails { throw HostError.Failed(detail: "the disk is full") }
    saves.withValue { $0 += 1 }
  }
  func copyText(text: String, completion: StandardCommandCompletion) { completion.finish() }
  func copyImage(png: Data, completion: StandardCommandCompletion) { completion.finish() }
}
