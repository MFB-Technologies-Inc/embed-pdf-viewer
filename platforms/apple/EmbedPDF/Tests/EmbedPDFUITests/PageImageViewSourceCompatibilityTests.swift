import EmbedPDF
import EmbedPDFUI
import SwiftUI
import Testing

/// `PageImageView`'s initializers from before `onPhase` still exist with
/// their own signatures, so code that names them keeps compiling.
@MainActor
@Suite
struct PageImageViewSourceCompatibilityTests {
  /// A function reference to the initializer without `onPhase` compiles,
  /// and so do calls that leave the new parameter out.
  @Test
  func theInitializerWithoutOnPhaseStillCompiles() {
    let make: (RenderCapability, PageRef, Double, Bool, UInt64, (@MainActor (UInt64) -> Void)?) -> PageImageView =
      PageImageView.init(render:page:scale:isOnScreen:revision:onPresented:)
    let render: RenderCapability? = nil
    if let render {
      let page = PageRef(pageObjectNumber: 1)
      _ = make(render, page, 1, true, 0, nil)
      _ = PageImageView(render: render, page: page, scale: 1)
      _ = PageImageView(render: render, page: page, scale: 1, isOnScreen: false, revision: 2, onPresented: { _ in })
      _ = PageImageView(render: render, page: page, scale: 1, onPhase: { _ in })
      _ = PageImageView(render: render, page: page, scale: 1, onPresented: { _ in }, onPhase: nil)
    }
  }
}
