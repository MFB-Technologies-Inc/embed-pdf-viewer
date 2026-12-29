// Add a field tool of your own, pick it, and choose who its fields are for.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().history().form(FormConfig()))
try await viewer.start()
let first = try await viewer.open(data)
// snippet.show

// snippet.define
let settings = try await viewer.form(for: first)
try await settings.updateSettings(
  FormSettingsPatch(
    toolsJson: """
      [{"id": "form-iban", "extends": "form-text",
        "field": {"placeholder": "NL12 ABCD 0123 4567 89", "required": true},
        "clickCreate": {"width": 220, "height": 24}},
       {"id": "signer-date-signed", "field": {"format": {"kind": "date", "pattern": "dd/mm/yyyy"}}}]
      """))
// snippet.end

// snippet.use
let document = try await viewer.open(data)  // a document opened after the change has the tool
let form = try await viewer.form(for: document)
let interaction = try await viewer.interaction(for: document)

try await interaction.activateTool("form-iban")
print(try await form.isDesigning())  // true

try await interaction.activateTool(.formEdit)  // select, move and resize fields
try await interaction.activateTool(.pointer)  // back to filling in
// snippet.end

try await viewer.destroy()
