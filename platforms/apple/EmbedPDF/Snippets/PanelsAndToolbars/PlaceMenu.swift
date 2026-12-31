import CoreGraphics

// Both rectangles are in the reader overlay's coordinates. Use the measured menu size.
func menuCenter(over selection: CGRect, size: CGSize, inside bounds: CGRect) -> CGPoint? {
  let visible = bounds.intersection(selection)
  guard !visible.isEmpty, size.width <= bounds.width, size.height <= bounds.height else {
    return nil
  }
  let left = min(max(visible.midX - size.width / 2, bounds.minX), bounds.maxX - size.width)
  let above = visible.minY - 8 - size.height
  let top = above >= bounds.minY ? above : min(visible.maxY + 8, bounds.maxY - size.height)
  let frame = CGRect(origin: CGPoint(x: left, y: top), size: size)
  guard !frame.intersects(visible) else { return nil }
  return CGPoint(x: frame.midX, y: frame.midY)
}
