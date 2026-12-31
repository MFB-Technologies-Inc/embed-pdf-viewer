// Register interaction, annotation, form, stamp and signature on this viewer.
import EmbedPDF

func makeMarks(_ strokes: [[Point]], in viewer: PDFViewer) async throws -> (String, String) {
  // One library per person, of the kind the signature plugin looks for.
  let stamps = try await viewer.stamps()
  let library = try await stamps.createLibrary(
    "Ada Lovelace", options: StampCreateLibraryOptions(kind: "signatures"))
  let signature = try await stamps.createAsset(
    StampAddAssetInput(
      libraryId: library, name: "signature", label: "Signature", kind: .signature,
      mark: .ink(strokes: strokes, color: "#1a237e", strokeWidth: 2)))
  let initials = try await stamps.createAsset(
    StampAddAssetInput(
      libraryId: library, name: "initials", label: "Initials", kind: .initials,
      mark: .text(text: "AL", fontFamily: "times-italic", color: nil, fontSize: nil)))
  return (signature, initials)
}
