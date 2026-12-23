// Keep a person's drawn signature and typed initials, and put the signature in a field.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Unsigned.pdf"))
let strokes = [[Point(x: 0, y: 20), Point(x: 30, y: 0), Point(x: 60, y: 24), Point(x: 110, y: 4)]]
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().form(FormConfig()).stamp(StampConfig())
    .signature(SignatureConfig(mode: .finish)))
try await viewer.start()

// One library per person, of the kind the signature plugin looks for.
let stamps = try await viewer.stamps()
let library = try await stamps.createLibrary(
  "Ada Lovelace", options: StampCreateLibraryOptions(kind: "signatures"))
let signature = try await stamps.createAsset(
  StampAddAssetInput(
    libraryId: library, name: "signature", label: "Signature", kind: .signature,
    mark: .ink(strokes: strokes, color: "#1a237e", strokeWidth: 2)))
_ = try await stamps.createAsset(
  StampAddAssetInput(
    libraryId: library, name: "initials", label: "Initials", kind: .initials,
    mark: .text(text: "AL", fontFamily: "times-italic", color: nil, fontSize: nil)))

let document = try await viewer.open(data)
let signatures = try await viewer.signatures(for: document)
_ = try await signatures.refresh()

if let field = try await signatures.unsignedFields().first?.field {
  // In `.finish` mode the mark is drawn in, and nothing is sealed yet.
  print(try await signatures.place(.asset(assetId: signature), at: .field(field: field)))
}

// Or let the person tap where it goes.
try await stamps.arm(signature, in: document)

try await viewer.destroy()
