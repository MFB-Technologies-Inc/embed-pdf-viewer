// Show a calendar under the date field with the cursor, and a tag on each empty required field.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.overlay
struct FormReaderWithExtras: View {
  let data: Data
  @State private var reader = PDFReaderModel(features: [.all, .forms])

  var body: some View {
    PDFReaderView(model: reader) { page, session in
      if let form = session.form, let info = session.pageInfo(for: page) {
        ForEach(form.items(on: page.page), id: \.annotObjectNumber) { item in
          let box = page.localRect(item.bounds, info: info)
          if item.required, item.empty, item.yours {
            Text("Required")
              .font(.caption2).padding(.horizontal, 4)
              .background(.yellow, in: .capsule)
              .position(x: box.maxX, y: box.minY)
              .allowsHitTesting(false)
          }
          if case let .date(pattern)? = item.format, let widget = item.annotationRef,
            widget == form.focusedWidget
          {
            DayPicker { day in
              Task { await form.commitText(formFieldText(for: day, pattern: pattern), for: item) }
            }
            .position(x: box.midX, y: box.maxY + 24)
          }
        }
      }
    }
    .task { await reader.open(data) }
  }
}

struct DayPicker: View {
  let picked: (Date) -> Void
  @State private var day = Date.now

  var body: some View {
    DatePicker("Pick a date", selection: $day, displayedComponents: .date)
      .labelsHidden()
      .padding(4)
      .background(.regularMaterial, in: .rect(cornerRadius: 8))
      .fixedSize()
      .onChange(of: day) { picked(day) }
  }
}
// snippet.end

// snippet.pattern
/// `date` as a field with this date or time pattern takes it.
func formFieldText(for date: Date, pattern: String) -> String {
  let formatter = DateFormatter()
  formatter.locale = Locale(identifier: "en_US_POSIX")
  formatter.calendar = Calendar(identifier: .gregorian)
  // A field writes months `m` and minutes `M`, the other way round from `DateFormatter`.
  formatter.dateFormat = String(
    pattern.map { $0 == "m" ? "M" : $0 == "M" ? "m" : $0 }
  ).replacingOccurrences(of: "tt", with: "a")
  return formatter.string(from: date)
}
// snippet.end
