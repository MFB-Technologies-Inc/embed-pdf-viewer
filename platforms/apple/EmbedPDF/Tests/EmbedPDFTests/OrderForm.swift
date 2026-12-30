import EmbedPDF
import Foundation

/// The order form of upstream's `script-origin.integration.test.ts` as a real
/// PDF: three pages, a quantity and a total calculated from it on the first,
/// a note on the third. Every script is JavaScript.
struct OrderForm {
  static let doubles = "event.value = Number(this.getField('quantity').value) * 2;"
  static let asks = "app.alert('asked'); this.print();"
  static let changesQuantity = "this.getField('quantity').value = '3';"

  var startUp: String?
  /// The catalog's `/OpenAction`, a dictionary.
  var opens: String?
  /// The first page's `/O` action.
  var page: String?
  /// More entries of a field's dictionary, such as `/A`, and of its `/AA`.
  var quantity = ""
  var quantityEvents = ""
  var totalEvents = ""
  var calculation = doubles + asks

  static func script(_ source: String) -> String {
    let hex = source.utf8.map { String(format: "%02x", $0) }.joined()
    return "<< /Type /Action /S /JavaScript /JS <\(hex)> >>"
  }
  static let reset = "<< /Type /Action /S /ResetForm >>"

  func data() -> Data {
    let font = "/DA (/Helv 12 Tf 0 g)"
    func field(_ name: String, y: Int, page: Int, value: String, default: String, events: String, more: String = "")
      -> String
    {
      "<< /Type /Annot /Subtype /Widget /FT /Tx /T (\(name)) /V (\(value)) /DV (\(`default`)) \(font) /F 4 "
        + "/Rect [100 \(y) 200 \(y + 24)] /P \(page) 0 R /AA << \(events) >> \(more) >>"
    }
    var catalog = "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R"
    if let opens { catalog += " /OpenAction \(opens)" }
    if let startUp { catalog += " /Names << /JavaScript << /Names [(a) \(Self.script(startUp))] >> >>" }
    catalog += " >>"
    let first = page.map { " /AA << /O \($0) >>" } ?? ""
    let objects = [
      catalog,
      "<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R] /Count 3 /MediaBox [0 0 612 792] >>",
      "<< /Fields [7 0 R 8 0 R 9 0 R] /CO [8 0 R] \(font) /DR << /Font << /Helv 10 0 R >> >> >>",
      "<< /Type /Page /Parent 2 0 R /Resources << >> /Annots [7 0 R 8 0 R]\(first) >>",
      "<< /Type /Page /Parent 2 0 R /Resources << >> >>",
      "<< /Type /Page /Parent 2 0 R /Resources << >> /Annots [9 0 R] >>",
      field("quantity", y: 700, page: 4, value: "1", default: "4", events: quantityEvents, more: quantity),
      field(
        "total", y: 660, page: 4, value: "1", default: "1",
        events: "/C \(Self.script(calculation)) \(totalEvents)"),
      field("note", y: 700, page: 6, value: "", default: "", events: ""),
      "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ]
    var pdf = Data("%PDF-1.7\n".utf8)
    var offsets: [Int] = []
    for (index, object) in objects.enumerated() {
      offsets.append(pdf.count)
      pdf.append(Data("\(index + 1) 0 obj\n\(object)\nendobj\n".utf8))
    }
    let xref = pdf.count
    let rows = offsets.map { String(format: "%010d 00000 n \n", $0) }.joined()
    pdf.append(
      Data(
        "xref\n0 \(objects.count + 1)\n0000000000 65535 f \n\(rows)trailer\n<< /Size \(objects.count + 1) /Root 1 0 R >>\nstartxref\n\(xref)\n%%EOF\n"
          .utf8))
    return pdf
  }
}

/// An app that shows messages and prints itself, and notes for whom.
final class ToldUI: ActionUiHandler {
  struct Told: Hashable, CustomStringConvertible {
    var what: String
    var origin: ActionOrigin?
    var phase: ScriptPhase?
    var description: String { "\(what) \(origin.map { "\($0)" } ?? "-") \(phase.map { "\($0)" } ?? "-")" }
  }
  let told = LockIsolated<[Told]>([])
  func openUri(uri: String, options: ActionUriOptions) {}
  func print(context: ActionUiContext?) {
    told.withValue { $0.append(Told(what: "print", origin: context?.origin, phase: context?.phase)) }
  }
  func alert(message: String, options: ActionAlertOptions) {
    told.withValue { $0.append(Told(what: message, origin: options.origin, phase: options.phase)) }
  }
  func gotoPage(page: Double, context: ActionUiContext) {}
}
