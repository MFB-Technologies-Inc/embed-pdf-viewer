// Turn a pixel of a rendered page into a page point, and a rect on the page into pixels.

import CoreGraphics
import EmbedPDF

/// The point on the page under a pixel, measured from the picture's top left.
func pagePoint(at pixel: CGPoint, in picture: RenderedPage, of info: PageInfo) -> CGPoint {
  let scale = CGFloat(picture.width) / info.geometry.displayCGSize.width
  return info.geometry.toPage(CGPoint(x: pixel.x / scale, y: pixel.y / scale))
}

/// The pixels a rect on the page covers, such as an annotation's `rect`.
func pixels(of rect: Rect, in picture: RenderedPage, of info: PageInfo) -> CGRect {
  let scale = CGFloat(picture.width) / info.geometry.displayCGSize.width
  return info.geometry.toDisplay(CGRect(rect)).applying(CGAffineTransform(scaleX: scale, y: scale))
}
