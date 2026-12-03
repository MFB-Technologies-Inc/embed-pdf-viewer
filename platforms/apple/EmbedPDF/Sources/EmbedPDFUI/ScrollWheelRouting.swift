#if os(macOS)
import AppKit
import SwiftUI

@_spi(Testing) public struct WheelSample: Equatable {
  public var dx: Double
  public var dy: Double
  public var timeMs: Double

  public init(dx: Double, dy: Double, timeMs: Double) {
    self.dx = dx
    self.dy = dy
    self.timeMs = timeMs
  }

  fileprivate static let pointsPerLine: Double = 40
}

@_spi(Testing) public func wheelSample(of event: NSEvent) -> WheelSample {
  let scale = event.hasPreciseScrollingDeltas ? 1 : WheelSample.pointsPerLine
  return WheelSample(
    dx: event.scrollingDeltaX * scale,
    dy: event.scrollingDeltaY * scale,
    timeMs: event.timestamp * 1000)
}

@_spi(Testing) public final class ScrollWheelRoutingView: NSView {
  public var onWheel: @MainActor (WheelSample) async -> Bool = { _ in true }

  private var monitor: Any?
  private var lastWheel: Task<Void, Never>?
  private var ownsMomentum = false

  public override func hitTest(_ point: NSPoint) -> NSView? { nil }

  public override func viewDidHide() {
    super.viewDidHide()
    ownsMomentum = false
  }

  public override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    ownsMomentum = false
    if window == nil {
      if let monitor { NSEvent.removeMonitor(monitor) }
      monitor = nil
    } else if monitor == nil {
      monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] event in
        guard let self else { return event }
        return self.route(event)
      }
    }
  }

  public func claims(_ event: NSEvent) -> Bool {
    guard let window, event.window === window else { return false }
    return bounds.intersection(visibleRect).contains(convert(event.locationInWindow, from: nil))
  }

  public func route(_ event: NSEvent) -> NSEvent? {
    guard let window, event.window === window else { return event }
    let momentum = event.momentumPhase
    if momentum.isEmpty {
      guard claims(event) else { return event }
    } else {
      // AppKit sends momentum to its starting view while the cursor can move.
      if momentum.contains(.began) { ownsMomentum = claims(event) }
      let claim = ownsMomentum
      if !momentum.intersection([.ended, .cancelled]).isEmpty { ownsMomentum = false }
      guard claim else { return event }
    }
    let sample = wheelSample(of: event)
    let previous = lastWheel
    let onWheel = self.onWheel
    lastWheel = Task { [weak self] in
      await previous?.value
      if await !onWheel(sample) {
        self?.nextResponder?.scrollWheel(with: event)
      }
    }
    return nil
  }
}

struct ScrollWheelRouting: NSViewRepresentable {
  let onWheel: @MainActor (WheelSample) async -> Bool

  func makeNSView(context: Context) -> ScrollWheelRoutingView {
    let view = ScrollWheelRoutingView()
    view.onWheel = onWheel
    return view
  }

  func updateNSView(_ view: ScrollWheelRoutingView, context: Context) {
    view.onWheel = onWheel
  }
}
#endif
