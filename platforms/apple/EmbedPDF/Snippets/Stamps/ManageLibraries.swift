// Rename, copy, move and delete stamps and the libraries they're in.

// snippet.hide
import EmbedPDF

let viewer = try PDFViewer(ViewerConfigBuilder().stamp(StampConfig()))
try await viewer.start()
let stamps = try await viewer.stamps()
let library = try await stamps.createLibrary("Marks")
let archive = try await stamps.createLibrary("Archive")
let tick = try await stamps.createAsset(
  StampAddAssetInput(
    libraryId: library, label: "Tick",
    mark: .text(text: "OK", fontFamily: "helvetica", color: "#15803d", fontSize: 24)))
// snippet.show
try await stamps.updateLibrary(library, StampLibraryPatch(name: "Review marks"))
try await stamps.updateAsset(tick, StampAssetPatch(label: "Checked"))

let copy = try await stamps.duplicateAsset(tick, label: "Checked twice")

// Use disposable libraries here. A move doesn't confirm a save.
let moved = try await stamps.moveAsset(tick, to: archive)

try await stamps.deleteAsset(copy)
try await stamps.deleteLibrary(archive)  // and `moved` with it
// snippet.hide
print(moved != tick, try await stamps.assets().count)  // true 0
try await viewer.destroy()
