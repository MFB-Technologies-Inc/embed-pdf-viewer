import SwiftUI

struct AdaptiveBar<Pages: View, Bar: View>: View {
  @ViewBuilder let pages: () -> Pages
  @ViewBuilder let bar: () -> Bar

  var body: some View {
    GeometryReader { window in
      let edge: VerticalEdge = window.size.width < 600 ? .bottom : .top
      pages().safeAreaInset(edge: edge, spacing: 0) {
        bar().frame(maxWidth: .infinity).background(.bar)
      }
    }
  }
}
