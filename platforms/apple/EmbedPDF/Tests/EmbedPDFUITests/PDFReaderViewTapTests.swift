#if os(macOS)
import AppKit
import CustomDump
import EmbedPDF
@_spi(Testing) import EmbedPDFModels
import EmbedPDFUI
import SwiftUI
import Testing

/// Mouse clicks on a `PDFReaderView` in a window.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct PDFReaderViewTapTests {
  struct Shown {
    let form: FormCapability
    let box: FormFillItem
    let model: PDFReaderModel
    /// The middle of the checkbox, in the window's coordinates.
    let point: NSPoint
    let session: PDFReaderModel.Session
    let window: NSWindow
  }

  /// `form_fields.pdf` in a `PDFReaderView`, with the checkbox `subscribe`
  /// loaded and `tool` active in the reader and in the form layer.
  func shown(tool: ToolID, mode: FormLayerMode) async throws -> Shown {
    _ = NSApplication.shared
    let model = PDFReaderModel(features: [.forms, .tools])
    await model.open(try pluginFixture("form_fields"))
    guard case let .ready(session) = model.phase else {
      throw PDFError(.operationFailed, detail: "the document did not open: \(model.phase)")
    }
    let size = CGSize(width: 390, height: 844)
    let window = NSWindow(
      contentRect: NSRect(origin: .zero, size: size), styleMask: [.titled], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = ClickableHost(rootView: PDFReaderView(model: model))
    window.makeKeyAndOrderFront(nil)
    window.contentView?.layoutSubtreeIfNeeded()
    let layer = try #require(session.form)
    let form = try await session.viewer.form(for: session.document)
    let field = try #require(try await form.fields().first { $0.name == "subscribe" })
    let info = try #require(session.pages.first)
    try await session.viewer.interaction(for: session.document).activateTool(tool)
    try #require(
      try await waitUntil {
        session.reader.activeToolID == tool && layer.mode == mode
          && session.reader.visiblePages.contains { $0.page == info.page }
          && layer.items(on: info.page).contains { $0.fieldRef == field.fieldRef }
      }, "the form or the tool did not load")
    let page = try #require(session.reader.visiblePages.first { $0.page == info.page })
    let box = try #require(layer.items(on: info.page).first { $0.fieldRef == field.fieldRef })
    let center = FormLayer.placement(of: box, on: page, info: info).center
    return Shown(
      form: form, box: box, model: model,
      point: NSPoint(x: page.screenX + center.x, y: size.height - page.screenY - center.y),
      session: session, window: window)
  }

  func close(_ shown: Shown) async {
    shown.window.orderOut(nil)
    shown.window.contentView = nil
    shown.window.close()
    await shown.model.close()
  }

  func send(_ type: NSEvent.EventType, at point: NSPoint, to window: NSWindow) throws {
    window.sendEvent(
      try #require(
        NSEvent.mouseEvent(
          with: type, location: point, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
          windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1,
          pressure: type == .leftMouseUp ? 0 : 1)))
  }

  /// A click on the checkbox.
  func click(_ shown: Shown) throws {
    try send(.leftMouseDown, at: shown.point, to: shown.window)
    try send(.leftMouseUp, at: shown.point, to: shown.window)
  }

  /// A field takes a click under each tool that fills forms, the default
  /// one or not, and the click is the field's alone.
  @Test(arguments: [ToolID.pointer, .pan, .formFill])
  func aClickFillsAFieldUnderAToolThatFillsForms(tool: ToolID) async throws {
    let shown = try await shown(tool: tool, mode: .fill)
    var phases: [PointerPhase] = []
    shown.session.reader.pointerSampleDispatched = { phases.append($0.phase) }
    let layer = try #require(shown.session.form)
    #expect(try await shown.form.value(of: shown.box.fieldRef) == .checked(checked: true))
    try click(shown)
    let info = try #require(shown.session.pages.first)
    let unchecked = try await waitUntil(within: .seconds(10)) {
      layer.items(on: info.page).contains {
        guard $0.fieldRef == shown.box.fieldRef, case .toggle(_, false, _, _) = $0.control else { return false }
        return true
      }
    }
    #expect(unchecked, "the checkbox took no click")
    await shown.session.reader.pointerCallsFinished()
    expectNoDifference(phases, [])
    await close(shown)
  }

  /// Under a tool that works over the fields, the click goes to the tool, as
  /// one down and one up.
  @Test(arguments: [ToolID.zoom, .ink])
  func aClickOnAFieldGoesToAToolThatDoesNotFillForms(tool: ToolID) async throws {
    let shown = try await shown(tool: tool, mode: .show)
    var phases: [PointerPhase] = []
    shown.session.reader.pointerSampleDispatched = { phases.append($0.phase) }
    try click(shown)
    #expect(try await waitUntil(within: .seconds(10)) { phases.contains(.up) }, "the tool got no click")
    #expect(try await shown.form.value(of: shown.box.fieldRef) == .checked(checked: true))
    await shown.session.reader.pointerCallsFinished()
    expectNoDifference(phases, [.down, .up])
    await close(shown)
  }
}

/// A host that takes a click in a window that isn't key, as a test's window
/// is not: without this SwiftUI's gestures see none.
private final class ClickableHost<Content: View>: NSHostingView<Content> {
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}
#endif
