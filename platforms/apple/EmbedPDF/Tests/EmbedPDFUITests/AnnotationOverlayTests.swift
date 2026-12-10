import CoreGraphics
import EmbedPDF
@_spi(Testing) import EmbedPDFUI
import SwiftUI
import Testing

@MainActor
@Suite
struct AnnotationOverlayTests {
  let paint = AnnotationScenePaint(
    fill: nil, stroke: "#ef4444", width: 2, opacity: 1, dash: [], blend: nil, lineCap: nil,
    join: nil, evenOdd: false, hairline: false)

  func expectRect(_ rect: CGRect?, _ expected: CGRect, sourceLocation: SourceLocation = #_sourceLocation) {
    guard let rect else {
      Issue.record("no path", sourceLocation: sourceLocation)
      return
    }
    for (a, b) in [(rect.minX, expected.minX), (rect.minY, expected.minY), (rect.maxX, expected.maxX), (rect.maxY, expected.maxY)] {
      #expect(abs(a - b) < 0.001, "\(rect) is not \(expected)", sourceLocation: sourceLocation)
    }
  }

  @Test
  func aPathNodeBecomesItsSegments() {
    let node = AnnotationSceneNode.path(
      segments: [
        .moveTo(to: Point(x: 0, y: 0)),
        .quadTo(control: Point(x: 10, y: 20), to: Point(x: 20, y: 0)),
        .cubicTo(control1: Point(x: 30, y: -10), control2: Point(x: 40, y: 10), to: Point(x: 50, y: 0)),
        .close,
      ],
      paint: paint, clip: nil)
    // The quadratic peaks at y 10 halfway along. The cubic dips and rises by
    // 5√3/3 at t = (3 ∓ √3) / 6. The bounds hold the curves, not their
    // control points.
    let dip = 5 * 3.0.squareRoot() / 3
    expectRect(
      AnnotationOverlay.path(for: node)?.boundingRect,
      CGRect(x: 0, y: -dip, width: 50, height: 10 + dip))
  }

  @Test
  func anEllipseNodeIsAnEllipseInItsRect() {
    let node = AnnotationSceneNode.ellipse(
      rect: Rect(x: 10, y: 20, width: 30, height: 40), paint: paint, clip: nil)
    let path = AnnotationOverlay.path(for: node)
    #expect(path == Path(ellipseIn: CGRect(x: 10, y: 20, width: 30, height: 40)))
  }

  @Test
  func aLineAndAPolyAreTheirPoints() {
    let line = AnnotationSceneNode.line(
      a: Point(x: 5, y: 6), b: Point(x: 25, y: 46), paint: paint, clip: nil)
    expectRect(AnnotationOverlay.path(for: line)?.boundingRect, CGRect(x: 5, y: 6, width: 20, height: 40))
    let poly = AnnotationSceneNode.poly(
      points: [Point(x: 0, y: 10), Point(x: 30, y: 0), Point(x: 15, y: 40)], closed: true,
      paint: paint, clip: nil)
    expectRect(AnnotationOverlay.path(for: poly)?.boundingRect, CGRect(x: 0, y: 0, width: 30, height: 40))
  }

  @Test
  func textHasNoPath() {
    let text = AnnotationSceneNode.text(
      at: Point(x: 0, y: 0), text: "A", fontSize: 12, fontFamily: nil, rotation: 0, paint: paint,
      clip: nil)
    #expect(AnnotationOverlay.path(for: text) == nil)
  }
}
