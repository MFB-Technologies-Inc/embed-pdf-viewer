// Take control characters and direction marks out of an attached file's name.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// A file's name for your list, without the characters that can disguise it.
func displayName(of file: AttachedFile) -> String {
  let kept = file.name.unicodeScalars.filter {
    $0.properties.generalCategory != .control && !$0.properties.isBidiControl
  }
  let name = String(String.UnicodeScalarView(kept)).trimmingCharacters(in: .whitespaces)
  let label = name.isEmpty ? "attachment" : name
  return "\u{2068}\(label)\u{2069}"
}

// snippet.hide
let viewer = try PDFViewer(ViewerConfigBuilder().attachment())
try await viewer.start()
let document = try await viewer.open(try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1])))
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
let attachments = try await viewer.attachments(for: document)
try await attachments.ensureLoaded()
guard try await attachments.status() == .ready else { throw PDFError(.notReady, detail: "Files unavailable") }
_ = try await attachments.add([AttachmentFileSource(data: Data(), name: "invoice\u{202E}fdp.exe")])
for file in try await attachments.files() { print(displayName(of: file)) }
try await viewer.destroy()
