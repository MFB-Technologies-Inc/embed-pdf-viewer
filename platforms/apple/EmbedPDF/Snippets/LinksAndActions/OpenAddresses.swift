// Decide what an address from a PDF does: a screen of your app, a question, or nothing.

import EmbedPDF
import Foundation

enum AddressAction: Equatable {
  /// A page of your own site, to show inside the app.
  case showInApp(path: String)
  case askToOpen(URL)
  case ignore
}

func action(for address: String) -> AddressAction {
  var address = address.trimmingCharacters(in: .whitespacesAndNewlines)
  // `/help` or `page2.html` is relative to where the PDF came from, so only these two get a scheme.
  if address.hasPrefix("//") { address = "https:" + address }
  if address.lowercased().hasPrefix("www.") { address = "https://" + address }

  guard let url = URL(string: address), let scheme = url.scheme?.lowercased() else { return .ignore }
  switch scheme {
  case "http", "https":
    if scheme == "https", url.host()?.lowercased() == "app.example.com", url.path() == "/help" {
      return .showInApp(path: "/help")
    }
    return .askToOpen(url)
  case "mailto", "tel": return .askToOpen(url)
  default: return .ignore
  }
}
// snippet.hide
for address in [
  "https://app.example.com/help", "https://app.example.com/orders/7", "www.example.com", "//example.com/a", "/help", "page2.html",
  "javascript:alert(1)", "mailto:a@example.com", "https://app.example.com.evil.test/",
] { print(address, action(for: address)) }
