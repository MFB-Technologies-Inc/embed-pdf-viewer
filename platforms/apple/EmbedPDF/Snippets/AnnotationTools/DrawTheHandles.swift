// Draw the handles of one selected box where the plugin takes the drag.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

/// Put this in the reader's `pageOverlay` for the one selected annotation.
struct SelectionHandles: View {
  let annotation: AnnotationInfo
  let page: StageVisiblePage
  let info: PageInfo

  var body: some View {
    if annotation.canUpdate, let turned = turnedBox {
      Canvas { context, _ in draw(turned.box, turned.degrees, turned.turns, in: context) }
        // A drag has to reach the plugin, which does the hit testing.
        .allowsHitTesting(false)
    }
  }

  /// The box before its turn. Lines and polygons have a handle on each point instead, and ink has none.
  /// A redaction mark over an area has the handles too: add it if your app redacts.
  private var turnedBox: (box: Rect, degrees: Double, turns: Bool)? {
    switch annotation.details {
    case let .square(shape), let .circle(shape): (shape.box, shape.rotation ?? 0, true)
    case let .stamp(stamp): (stamp.box, stamp.rotation ?? 0, true)
    case let .freeText(text): (text.box, text.rotation ?? 0, text.calloutLine == nil)
    case .link: (annotation.rect, 0, false)
    default: nil
    }
  }

  private func draw(_ box: Rect, _ degrees: Double, _ turns: Bool, in context: GraphicsContext) {
    // The defaults of `chrome.handles.size` and `chrome.rotationHandle.offset`, in points on screen.
    let size = 8.0
    let knobOffset = 32.0
    let toLocal = page.pageToLocal(info: info)
    let scale = hypot(toLocal.a, toLocal.b)
    guard scale > 0 else { return }

    let center = CGPoint(x: box.x + box.width / 2, y: box.y + box.height / 2)
    let turn = CGAffineTransform(translationX: center.x, y: center.y)
      .rotated(by: degrees * .pi / 180).translatedBy(x: -center.x, y: -center.y)
    // Under six handles wide or high, the corners stand half a handle outside and the sides go.
    let isSmall = min(box.width, box.height) * scale < 6 * size
    let out = isSmall ? size / 2 / scale : 0
    let frame = CGRect(box).insetBy(dx: -out, dy: -out)

    for x in [frame.minX, frame.midX, frame.maxX] {
      for y in [frame.minY, frame.midY, frame.maxY] {
        let isMiddle = x == frame.midX || y == frame.midY
        if isMiddle && (isSmall || (x == frame.midX && y == frame.midY)) { continue }
        let at = CGPoint(x: x, y: y).applying(turn).applying(toLocal)
        let square = Path(CGRect(x: at.x - size / 2, y: at.y - size / 2, width: size, height: size))
        context.fill(square, with: .color(.white))
        context.stroke(square, with: .color(.accentColor))
      }
    }

    guard turns else { return }
    // Above the box, or below it where that would leave the page.
    let above = CGPoint(x: center.x, y: box.y - knobOffset / scale).applying(turn)
    let below = CGPoint(x: center.x, y: box.y + box.height + knobOffset / scale).applying(turn)
    let onPage = CGRect(x: 0, y: 0, width: info.width, height: info.height)
    let knob = (onPage.contains(above) || !onPage.contains(below) ? above : below).applying(toLocal)
    let circle = Path(ellipseIn: CGRect(x: knob.x - 5, y: knob.y - 5, width: 10, height: 10))
    context.fill(circle, with: .color(.accentColor))
  }
}
