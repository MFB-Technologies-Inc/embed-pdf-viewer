// Turn a date from a PDF into a `Date`.

import Foundation

/// `timeZone` stands in for the offset when the PDF gives none.
func date(fromPDF text: String, assuming timeZone: TimeZone = .current) -> Date? {
  if let date = try? Date(text, strategy: .iso8601) { return date }
  let withoutOffset = Date.ISO8601FormatStyle(timeZone: timeZone)
    .year().month().day().dateSeparator(.dash)
    .time(includingFractionalSeconds: false).timeSeparator(.colon)
  return try? Date(text, strategy: withoutOffset)
}
// snippet.hide
for text in ["2026-01-04T09:00:00+01:00", "2026-01-04T09:00:00Z", "2026-01-04T09:00:00", "junk"] {
  print(text, date(fromPDF: text, assuming: TimeZone(secondsFromGMT: 7200)!) as Any)
}
