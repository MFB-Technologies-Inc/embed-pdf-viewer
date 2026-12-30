import CustomDump
@_spi(Testing) import EmbedPDF
import Foundation
import Testing

extension BaseSuite {
  /// Who asked for what a document's scripts do, on JavaScriptCore: the print
  /// and message scenarios of `crates/plugins/form/tests/script_origin.rs`.
  @Suite struct ScriptOriginTests {
    struct Shown {
      let viewer: PDFViewer
      let document: DocumentInfo
      let actions: ActionsCapability
      let form: FormCapability
      let ui: ToldUI?

      func field(_ name: String) async throws -> FormField {
        try #require(try await form.fields().first { $0.name == name })
      }
      func value(_ name: String) async throws -> FormValueInput? {
        try await form.value(of: try await field(name).fieldRef)
      }
      func fill(_ name: String, _ value: String) async throws {
        _ = try await form.setValue(.value(value: value), for: try await field(name).fieldRef)
      }
      func event(_ event: FormWidgetEvent, on name: String) async throws {
        let field = try await field(name)
        let widget = try #require(field.widgets.first?.annotationRef)
        try await form.notifyWidgetEvent(field.fieldRef, widget: widget, event: event)
      }
      func click(_ name: String) async throws {
        let widget = try #require(try await field(name).widgets.first?.annotationRef)
        _ = try await form.activate(widget)
      }
      /// What the app was told, in a fixed order.
      var told: [String] { (ui?.told.value ?? []).map(\.description).sorted() }
    }

    /// Opens `pdf` and shows it. `ui` is there before the stage shows a page,
    /// so the opening finds it.
    func show(_ pdf: OrderForm, ui: ToldUI? = nil, platform: Presenter? = nil, policy: ActionPolicyPatch? = nil)
      async throws -> Shown
    {
      let viewer = try PDFViewer(
        ViewerConfig(
          interaction: true, stage: StageConfig(), annotation: "",
          form: FormConfig(validation: .scripts),
          actions: .forCurrentTimeZone(
            policy: policy,
            javascript: ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory()))))
      try await viewer.start()
      if let platform { try viewer.setPlatform(platform) }
      let document = try await viewer.open(pdf.data())
      let actions = try await viewer.actions(for: document)
      let form = try await viewer.form(for: document)
      try await form.refresh()
      let events = actions.events
      if let ui { _ = try await actions.setUIHandler(ui) }
      try await viewer.stage(for: document).setViewportSize(Size(width: 600, height: 800))
      for await event in events {
        if case .openSequenceCompleted = event { break }
      }
      return Shown(viewer: viewer, document: document, actions: actions, form: form, ui: ui)
    }

    static let lifecycle = ["asked lifecycle user", "print lifecycle user"]
    static let user = ["asked user user", "print user user"]

    /// A calculation counts for whatever wrote the value it follows.
    @Test func aCalculationAfterTheDocumentsOwnScriptIsNotTheUsers() async throws {
      let change = OrderForm.script(OrderForm.changesQuantity)
      for (pdf, total) in [
        (OrderForm(page: change), "6"), (OrderForm(opens: change), "6"), (OrderForm(opens: OrderForm.reset), "8"),
      ] {
        let shown = try await show(pdf, ui: ToldUI())
        try await eventually("the calculation") { try await shown.value("total") == .value(value: total) }
        try await eventually("both requests") { shown.told.count >= 2 }
        expectNoDifference(shown.told, Self.lifecycle)
        try await shown.viewer.destroy()
      }
      let shown = try await show(OrderForm(), ui: ToldUI())
      try await shown.fill("quantity", "3")
      try await eventually("both requests") { shown.told.count >= 2 }
      expectNoDifference(shown.told, Self.user)
      try await shown.viewer.destroy()
    }

    @Test func aFormatCountsForWhoeverWroteTheValue() async throws {
      let format = "/F \(OrderForm.script("app.alert('asked');"))"
      let page = OrderForm.script(OrderForm.changesQuantity)
      let byPage = try await show(
        OrderForm(page: page, totalEvents: format, calculation: OrderForm.doubles), ui: ToldUI())
      try await eventually("the format") { !byPage.told.isEmpty }
      expectNoDifference(byPage.told, ["asked lifecycle user"])
      try await byPage.viewer.destroy()
      let byUser = try await show(OrderForm(totalEvents: format, calculation: OrderForm.doubles), ui: ToldUI())
      try await byUser.fill("quantity", "3")
      try await eventually("the format") { !byUser.told.isEmpty }
      expectNoDifference(byUser.told, ["asked user user"])
      try await byUser.viewer.destroy()
    }

    /// The opening script's own print has no person behind it either, and is
    /// not a `nil` context.
    @Test func aSelfPrintingDocumentAsksWithTheLifecycleOrigin() async throws {
      let shown = try await show(
        OrderForm(opens: OrderForm.script("this.print();"), calculation: OrderForm.doubles), ui: ToldUI())
      try await eventually("the print") { !shown.told.isEmpty }
      expectNoDifference(shown.told, ["print lifecycle user"])
      try await shown.viewer.destroy()
    }

    /// The viewer's own way follows the `alert` row: a document that opens
    /// says nothing, the user's value gets its message once.
    @Test func onlyWhatTheUserStartedReachesThePresenter() async throws {
      let presenter = Presenter()
      let shown = try await show(
        OrderForm(opens: OrderForm.script(OrderForm.changesQuantity)), platform: presenter)
      try await eventually("the calculation") { try await shown.value("total") == .value(value: "6") }
      expectNoDifference(presenter.shown.value, [])
      try await shown.fill("quantity", "5")
      try await eventually("the message") { !presenter.shown.value.isEmpty }
      expectNoDifference(presenter.shown.value.map(\.message), ["asked"])
      try await shown.viewer.destroy()
    }

    @Test func aPointerThatPassesShowsTheMessageAndPrintsNothing() async throws {
      let presenter = Presenter()
      let shown = try await show(
        OrderForm(quantityEvents: "/E \(OrderForm.script(OrderForm.asks))", calculation: OrderForm.doubles),
        platform: presenter)
      try await shown.event(.cursorEnter, on: "quantity")
      try await eventually("the message") { !presenter.shown.value.isEmpty }
      expectNoDifference(presenter.shown.value.map(\.message), ["asked"])
      try await shown.viewer.destroy()

      let told = try await show(
        OrderForm(quantityEvents: "/E \(OrderForm.script(OrderForm.asks))", calculation: OrderForm.doubles),
        ui: ToldUI())
      try await told.event(.cursorEnter, on: "quantity")
      try await eventually("both requests") { told.told.count >= 2 }
      expectNoDifference(told.told, ["asked hover user", "print hover user"])
      try await told.viewer.destroy()
    }

    @Test func aClickWhoseScriptChangesAFieldIsTheUsers() async throws {
      let shown = try await show(
        OrderForm(quantity: "/A \(OrderForm.script(OrderForm.changesQuantity))"), ui: ToldUI())
      try await shown.click("quantity")
      try await eventually("both requests") { shown.told.count >= 2 }
      let total = try await shown.value("total")
      expectNoDifference(total, .value(value: "6"))
      expectNoDifference(shown.told, Self.user)
      try await shown.viewer.destroy()
    }

    /// The `alert` row stops the viewer's own way, and not an app's handler.
    @Test func aBlockedAlertReachesAHandlerAndNotThePresenter() async throws {
      let row = PartialActionPolicyRow(user: .block, hover: .block, lifecycle: .block)
      let presenter = Presenter()
      let shown = try await show(OrderForm(), platform: presenter, policy: ActionPolicyPatch(alert: row))
      try await shown.fill("quantity", "3")
      let total = try await shown.value("total")
      expectNoDifference(total, .value(value: "6"))
      let ui = ToldUI()
      _ = try await shown.actions.setUIHandler(ui)
      try await shown.fill("quantity", "4")
      try await eventually("both requests") { ui.told.value.count >= 2 }
      expectNoDifference(ui.told.value.map(\.description).sorted(), Self.user)
      expectNoDifference(presenter.shown.value, [])
      try await shown.viewer.destroy()
    }

    /// While someone reads the submits, one counts as taken.
    @Test func aSubmitArrivesInTheStreamAndCountsAsTaken() async throws {
      let shown = try await show(OrderForm(calculation: OrderForm.doubles))
      let tree = try PdfActionTree.decode(
        json: #"{"root":{"type":"submit-form","subtype":"SubmitForm","payload":{"url":"https://example.test/form","fields":null,"flags":{"raw":4,"exclude":false,"includeNoValueFields":false,"format":"html","method":"post","submitCoordinates":false,"includeAppendSaves":false,"includeAnnotations":false,"canonicalFormat":false,"exclNonUserAnnots":false,"exclFKey":false,"embedForm":false}},"next":[]},"incomplete":false,"warningFlags":0,"warnings":[]}"#)
      let nobody = try await shown.actions.execute(tree, context: ActionsTests.user)
      expectNoDifference(nobody.nodes.map(\.status), [.blocked])
      let submissions = shown.form.submissions
      let taken = try await shown.actions.execute(tree, context: ActionsTests.user)
      expectNoDifference(taken.nodes.map(\.status), [.executed])
      var iterator = submissions.makeAsyncIterator()
      let submission = await iterator.next()
      expectNoDifference(submission?.url, "https://example.test/form")
      expectNoDifference(submission?.entries.first { $0.name == "quantity" }?.value, .text(value: "1"))
      try await shown.viewer.close(shown.document)
      let end = await iterator.next()
      expectNoDifference(end, nil)
      try await shown.viewer.destroy()
    }
  }

  /// Upstream's prelude tests on JavaScriptCore, which nothing else runs: the
  /// Rust tests have no JavaScript engine.
  @Suite struct AcroJSPreludeTests {
    /// Runs `source` as `__acrojsRun` does and gives its output.
    func run(_ source: String, _ input: String) throws -> [String: Any] {
      let engine = try JavaScriptCoreEngineFactory().create()
      defer { engine.dispose() }
      let prelude = try Fixture.text("prelude", ext: "js")
      let literal = String(decoding: try JSONEncoder().encode(source), as: UTF8.self)
      _ = engine.evaluate(program: prelude + "\n;'loaded'", timeLimitMs: 5000)
      let answer = engine.evaluate(
        program: "JSON.stringify(__acrojsRun(\(literal), \(input)))", timeLimitMs: 5000)
      guard case let .value(json) = answer else {
        Issue.record("\(answer)")
        return [:]
      }
      return try #require(try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any])
    }

    func input(fields: String = "[]", more: String) -> String {
      #"""
      {"document": {"id": "doc-1", "fileName": "demo.pdf", "pageCount": 2, "pageNumber": 0},
       "identity": {"name": "", "loginName": "", "corporation": "", "email": ""},
       "environment": {"nowMs": 1784073600000, "utcOffsetMinutes": 0, "randomSeed": 7},
       "fields": \#(fields), "event": {"kind": "widget-activate"}\#(more)}
      """#
    }

    /// `packages/core/acrojs/test/annots.test.ts:118`.
    @Test func getAnnotsTakesItsArgumentsInOrderOrAsOneObject() throws {
      func annotation(_ name: String, _ number: Int, page: Int) -> String {
        #"""
        {"ref": {"kind": "objectNumber", "page": {"kind": "objectNumber", "pageObjectNumber": 3}, "objectNumber": \#(number)},
         "name": "\#(name)", "subtype": "square", "page": \#(page), "rect": [10, 10, 110, 60], "contents": "",
         "author": "Alex", "subject": "demo", "strokeColor": ["RGB", 0, 1, 0], "fillColor": ["T"], "opacity": 1,
         "width": 1, "borderStyle": "S", "dash": [], "hidden": false, "print": true, "readOnly": false,
         "locked": false, "noView": false, "toggleNoView": false, "opaqueBody": false}
        """#
      }
      let output = try run(
        """
        var names = function (annots) {
          return (annots || []).map(function (annot) { return annot.name; }).join();
        };
        var name = function (annot) { return annot ? annot.name : 'none'; };
        event.value = [
          names(this.getAnnots(1)),
          names(this.getAnnots({nPage: 1})),
          names(this.getAnnots()),
          names(this.getAnnots([0, 1])),
          name(this.getAnnot(1, 'there')),
          name(this.getAnnot({nPage: 1, cName: 'there'})),
          name(this.getAnnot(0, 'there')),
          name(this.getAnnot(undefined, 'there')),
          name(this.getAnnot([0, 1], 'there')),
        ];
        """,
        input(
          more:
            #", "annots": [\#(annotation("here", 21, page: 0)), \#(annotation("there", 22, page: 1))], "annotPages": [0, 1], "annotsCoverDocument": true"#
        ))
      #expect(output["error"] == nil)
      expectNoDifference(
        (output["event"] as? [String: Any])?["value"] as? [String],
        ["there", "there", "here,there", "", "there", "there", "none", "none", "none"])
      let messages = (output["diagnostics"] as? [[String: Any]] ?? []).compactMap { $0["message"] as? String }
      let expected = ["page 0,1", "getAnnot: it needs the number of a page", "page 0,1"]
      try #require(messages.count == expected.count)
      for (message, part) in zip(messages, expected) { #expect(message.contains(part), "\(message)") }
    }

    /// `packages/core/acrojs/test/prelude.test.ts:131`.
    @Test func aFieldsPageIsANumberOrOneForEachWidget() throws {
      func field(_ name: String, _ more: String) -> String {
        #"""
        {"ref": {"kind": "fqn", "name": "\#(name)"}, "name": "\#(name)", "kind": "text", "value": "", "defaultValue": "",
         "display": "visible", "readOnly": false, "required": false\#(more)}
        """#
      }
      let fields = [
        field("one", #", "pages": [3]"#), field("two", #", "pages": [0, 2]"#), field("none", #", "pages": []"#),
        field("unknown", ""),
      ].joined(separator: ",")
      let output = try run(
        """
        var page = function (name) { return JSON.stringify(this.getField(name).page); };
        event.value = [page('one'), page('two'), page('none'), String(page('unknown'))].join(' ');
        """,
        input(fields: "[\(fields)]", more: ""))
      #expect(output["error"] == nil)
      expectNoDifference((output["event"] as? [String: Any])?["value"] as? String, "3 [0,2] -1 undefined")
    }
  }
}
