import SwiftUI

@available(iOS 18, macOS 15, *)
struct FindField: View {
  @Binding var query: String
  let request: Int
  @FocusState private var focused: Bool
  @State private var selection: TextSelection?

  var body: some View {
    TextField("Find", text: $query, selection: $selection)
      .focused($focused)
      .onChange(of: request, initial: true) {
        guard request > 0 else { return }
        focused = true
        selection = TextSelection(range: query.startIndex..<query.endIndex)
      }
  }
}
