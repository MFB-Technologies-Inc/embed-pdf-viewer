// Show a calendar under the date field with the cursor, and a tag on each empty required field.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.overlay
struct FormReaderWithExtras: View {
  let data: Data
  @State private var reader = PDFReaderModel(features: [.all, .forms])
  /// The last box that took the cursor. A click in the calendar takes the cursor out of the box, and
  /// the calendar has to stay.
  @State private var openBox: AnnotationRef?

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
            widget == openBox, form.mode == .fill, !item.disabled
          {
            DayPicker(pattern: pattern, value: form.draft(for: item) ?? fieldText(item)) { day in
              openBox = nil
              guard let day else { return }
              Task { await form.commitText(formFieldText(for: day, pattern: pattern), for: item) }
            }
            .position(x: box.midX, y: box.maxY + 24)
          }
        }
      }
    }
    .task { await reader.open(data) }
    .onChange(of: focusedWidget) { if let focusedWidget { openBox = focusedWidget } }
  }

  private var focusedWidget: AnnotationRef? {
    if case let .ready(session) = reader.phase { session.form?.focusedWidget } else { nil }
  }

  private func fieldText(_ item: FormFillItem) -> String {
    if case let .text(value, _, _, _, _) = item.control { value } else { "" }
  }
}

struct DayPicker: View {
  /// Gets `nil` when the user closes the calendar without a date.
  let picked: (Date?) -> Void
  private let pattern: String
  private let value: String
  @State private var day: Date

  init(pattern: String, value: String, picked: @escaping (Date?) -> Void) {
    self.picked = picked
    self.pattern = pattern
    self.value = value
    // Starts on the date in the field, or today.
    _day = State(initialValue: formFieldFormatter(pattern: pattern).date(from: value) ?? .now)
  }

  var body: some View {
    HStack {
      DatePicker("Pick a date", selection: $day, displayedComponents: .date)
        .labelsHidden()
      // A button, since choosing the day already shown changes nothing.
      Button("Set") { picked(day) }
      Button("Close", systemImage: "xmark") { picked(nil) }
        .labelStyle(.iconOnly)
    }
    .padding(4)
    .background(.regularMaterial, in: .rect(cornerRadius: 8))
    .fixedSize()
    // Follows a date typed in the field while the calendar is open.
    .onChange(of: value) {
      if let typed = formFieldFormatter(pattern: pattern).date(from: value) { day = typed }
    }
  }
}
// snippet.end

// snippet.pattern
/// `date` as a field with this date or time pattern takes it.
func formFieldText(for date: Date, pattern: String) -> String {
  formFieldFormatter(pattern: pattern).string(from: date)
}

func formFieldFormatter(pattern: String) -> DateFormatter {
  let formatter = DateFormatter()
  formatter.locale = Locale(identifier: "en_US_POSIX")
  formatter.calendar = Calendar(identifier: .gregorian)
  // A field writes months `m` and minutes `M`, the other way round from `DateFormatter`.
  formatter.dateFormat = String(
    pattern.map { $0 == "m" ? "M" : $0 == "M" ? "m" : $0 }
  ).replacingOccurrences(of: "tt", with: "a")
  return formatter
}
// snippet.end
