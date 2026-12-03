#if os(macOS)
import AppKit
@_spi(Testing) import EmbedPDFUI
import SwiftUI
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct ScrollWheelRoutingTests {
  @Test func aPixelWheelKeepsItsDeltas() throws {
    let event = try wheel(.pixel, dy: -30, dx: 5)
    let sample = wheelSample(of: event)
    #expect(sample == WheelSample(
      dx: event.scrollingDeltaX, dy: event.scrollingDeltaY, timeMs: event.timestamp * 1000))
    #expect(sample.dy < 0)
  }

  @Test func aLineWheelScalesByFortyPointsALine() throws {
    let event = try wheel(.line, dy: -1)
    #expect(!event.hasPreciseScrollingDeltas)
    let expected = Double(event.scrollingDeltaY) * 40
    #expect(wheelSample(of: event).dy == expected)
  }

  @Test func aWheelOutsideTheReaderIsNotClaimed() async throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let event = WindowWheelEvent(
      try wheel(.pixel, dy: -30), window: window, at: NSPoint(x: 300, y: 300))
    view.onWheel = { _ in
      Issue.record("A wheel outside the reader reached its handler.")
      return true
    }
    #expect(view.route(event) === event)
    await Task.yield()
  }

  @Test func aWheelOverTheClippedPartOfTheReaderIsNotClaimed() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let clip = NSClipView(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
    window.contentView?.addSubview(clip)
    view.removeFromSuperview()
    clip.documentView = view
    let source = try wheel(.pixel, dy: -30)
    let clipped = WindowWheelEvent(source, window: window, at: NSPoint(x: 150, y: 50))
    let visible = WindowWheelEvent(source, window: window)

    #expect(view.route(clipped) === clipped)
    #expect(view.route(visible) == nil)
    clip.isHidden = true
    #expect(view.route(visible) === visible)
  }

  @Test func anOverlappingScrollViewInFrontKeepsItsWheel() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let sidebar = NSScrollView(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
    sidebar.documentView = NSView(frame: NSRect(x: 0, y: 0, width: 100, height: 300))
    window.contentView?.addSubview(sidebar, positioned: .above, relativeTo: view)
    let source = try wheel(.pixel, dy: -30)
    let covered = WindowWheelEvent(source, window: window)
    let uncovered = WindowWheelEvent(source, window: window, at: NSPoint(x: 150, y: 50))

    #expect(view.route(covered) === covered)
    #expect(view.route(uncovered) == nil)
  }

  @Test func anOverlappingScrollViewBehindTheReaderDoesNotTakeItsWheel() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let sidebar = NSScrollView(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
    sidebar.documentView = NSView(frame: NSRect(x: 0, y: 0, width: 100, height: 300))
    window.contentView?.addSubview(sidebar, positioned: .below, relativeTo: view)
    let event = WindowWheelEvent(try wheel(.pixel, dy: -30), window: window)

    #expect(view.route(event) == nil)
  }

  @Test func aSwiftUIBackgroundRoutingViewClaimsTheReaderWheel() throws {
    let (window, _) = hostedView()
    defer { window.contentView = nil }
    let view = ScrollWheelRoutingView()
    let host = NSHostingView(rootView: Color.white.background(RoutingBackground(view: view)))
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    let event = WindowWheelEvent(try wheel(.pixel, dy: -30), window: window)

    #expect(view.window === window)
    #expect(view.route(event) == nil)
    #expect(view.hitTest(NSPoint(x: 50, y: 50)) == nil)
  }

  @Test func aPassiveNativePageOverlayLeavesTheWheelToTheReader() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let overlay = NSView(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
    window.contentView?.addSubview(overlay, positioned: .above, relativeTo: view)
    let event = WindowWheelEvent(try wheel(.pixel, dy: -30), window: window)

    #expect(view.route(event) == nil)
  }

  @Test(arguments: [false, true])
  func theFrontReaderOwnsTheWheelWhereReadersOverlap(withPassiveOverlay: Bool) throws {
    let (window, back) = hostedView()
    defer { window.contentView = nil }
    let front = ScrollWheelRoutingView(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
    window.contentView?.addSubview(front, positioned: .above, relativeTo: back)
    if withPassiveOverlay {
      let overlay = NSView(frame: front.frame)
      window.contentView?.addSubview(overlay, positioned: .above, relativeTo: front)
    }
    let event = WindowWheelEvent(try wheel(.pixel, dy: -30), window: window)

    #expect(back.route(event) === event)
    #expect(front.route(event) == nil)
  }

  @Test func momentumStartedInTheReaderStaysWithTheReader() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let source = try wheel(.pixel, dy: -30)
    let outside = NSPoint(x: 300, y: 50)

    #expect(view.route(WindowWheelEvent(source, window: window, momentum: .began)) == nil)
    #expect(view.route(WindowWheelEvent(
      source, window: window, at: outside, momentum: .changed)) == nil)
    #expect(view.route(WindowWheelEvent(
      source, window: window, at: outside, momentum: .ended)) == nil)
    let next = WindowWheelEvent(source, window: window, at: outside)
    #expect(view.route(next) === next)
  }

  @Test func momentumStartedOutsideTheReaderStaysOutsideTheReader() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let source = try wheel(.pixel, dy: -30)
    let start = WindowWheelEvent(
      source, window: window, at: NSPoint(x: 300, y: 50), momentum: .began)
    let change = WindowWheelEvent(source, window: window, momentum: .changed)
    let end = WindowWheelEvent(source, window: window, momentum: .ended)

    #expect(view.route(start) === start)
    #expect(view.route(change) === change)
    #expect(view.route(end) === end)
    #expect(view.route(WindowWheelEvent(source, window: window)) == nil)
  }

  @Test func hidingTheReaderReleasesItsMomentum() throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let parent = try #require(window.contentView)
    let source = try wheel(.pixel, dy: -30)
    let change = WindowWheelEvent(source, window: window, momentum: .changed)

    #expect(view.route(WindowWheelEvent(source, window: window, momentum: .began)) == nil)
    parent.isHidden = true
    #expect(view.route(change) === change)
    parent.isHidden = false
    #expect(view.route(change) === change)
  }

  @Test func aRefusedWheelGoesToTheNextResponder() async throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let event = WindowWheelEvent(try wheel(.pixel, dy: -30), window: window)
    let (forwarded, continuation) = AsyncStream<Bool>.makeStream()
    let recorder = WheelResponder { continuation.yield($0 === event) }
    view.nextResponder = recorder
    view.onWheel = { _ in false }

    #expect(view.route(event) == nil)
    let forwardedOriginal = await firstValue(of: forwarded, within: .seconds(2))
    #expect(forwardedOriginal == true)
  }

  @Test func aTakenWheelStopsHere() async throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let event = WindowWheelEvent(try wheel(.pixel, dy: -30), window: window)
    let recorder = WheelResponder { _ in Issue.record("A consumed wheel reached the next responder.") }
    let (handled, continuation) = AsyncStream<Bool>.makeStream()
    view.nextResponder = recorder
    view.onWheel = { _ in
      continuation.yield(true)
      return true
    }

    #expect(view.route(event) == nil)
    let wasHandled = await firstValue(of: handled, within: .seconds(2))
    #expect(wasHandled == true)
  }

  @Test func wheelsArriveInOrder() async throws {
    let (window, view) = hostedView()
    defer { window.contentView = nil }
    let events = try [8, 16, 24].map { time in
      WindowWheelEvent(try wheel(.pixel, dy: -30, timeMs: time), window: window)
    }
    let expected = events.map { $0.timestamp * 1000 }
    let (handled, continuation) = AsyncStream<[Double]>.makeStream()
    var times: [Double] = []
    view.onWheel = { sample in
      if sample.timeMs == expected[0] { try? await Task.sleep(for: .milliseconds(10)) }
      times.append(sample.timeMs)
      if times.count == events.count { continuation.yield(times) }
      return true
    }

    for event in events {
      #expect(view.route(event) == nil)
    }
    let actual = await firstValue(of: handled, within: .seconds(2))
    #expect(actual == expected)
  }

  private func wheel(
    _ units: CGScrollEventUnit, dy: Int32, dx: Int32 = 0, timeMs: UInt64 = 8
  ) throws -> NSEvent {
    let event = try #require(CGEvent(
      scrollWheelEvent2Source: nil, units: units, wheelCount: 2,
      wheel1: dy, wheel2: dx, wheel3: 0))
    event.timestamp = timeMs * 1_000_000
    return try #require(NSEvent(cgEvent: event))
  }

  private func hostedView() -> (NSWindow, ScrollWheelRoutingView) {
    _ = NSApplication.shared
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 400, height: 400),
      styleMask: .borderless, backing: .buffered, defer: false)
    let view = ScrollWheelRoutingView(frame: NSRect(x: 0, y: 0, width: 200, height: 200))
    window.contentView?.addSubview(view)
    return (window, view)
  }
}

private struct RoutingBackground: NSViewRepresentable {
  let view: ScrollWheelRoutingView

  func makeNSView(context: Context) -> ScrollWheelRoutingView { view }

  func updateNSView(_ view: ScrollWheelRoutingView, context: Context) {}
}

private final class WindowWheelEvent: NSEvent {
  private let source: NSEvent
  private let host: NSWindow
  private let point: NSPoint
  private let momentum: NSEvent.Phase

  // NSEvent(cgEvent:) supplies the wheel data but has no AppKit window.
  init(
    _ source: NSEvent, window: NSWindow, at point: NSPoint = NSPoint(x: 50, y: 50),
    momentum: NSEvent.Phase = []
  ) {
    self.source = source
    self.host = window
    self.point = point
    self.momentum = momentum
    super.init()
  }

  required init?(coder: NSCoder) { nil }

  override var window: NSWindow? { host }
  override var locationInWindow: NSPoint { point }
  override var scrollingDeltaX: CGFloat { source.scrollingDeltaX }
  override var scrollingDeltaY: CGFloat { source.scrollingDeltaY }
  override var hasPreciseScrollingDeltas: Bool { source.hasPreciseScrollingDeltas }
  override var timestamp: TimeInterval { source.timestamp }
  override var momentumPhase: NSEvent.Phase { momentum }
}

private final class WheelResponder: NSResponder {
  let received: (NSEvent) -> Void

  init(_ received: @escaping (NSEvent) -> Void) {
    self.received = received
    super.init()
  }

  required init?(coder: NSCoder) { nil }

  override func scrollWheel(with event: NSEvent) { received(event) }
}
#endif
