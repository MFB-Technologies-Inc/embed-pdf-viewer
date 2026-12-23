// Mark a name and an area, check the marks, apply them and save a file without the content.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Tests/EmbedPDFTests/Fixtures/report.pdf"))
let name = "Andreas"
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().selection().search(SearchConfig())
    .redaction(RedactionConfig(fill: "#000000", overlayText: RedactionOverlayText(color: "#ffffff"))))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let redaction = try await viewer.redaction(for: document)

let found = try await redaction.markMatches(SearchQuery(text: name, wholeWord: true))
let area = try await redaction.markArea(Rect(x: 72, y: 600, width: 200, height: 40), on: page)
try await redaction.updateLabel(area.annotationRef, RedactionLabelPatch(overlayText: "REDACTED"))
print("Marks:", try await redaction.pendingCount(), "of which found by search:", found.count)

// Load every page's annotations before the estimate, which counts only loaded ones.
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()
let collateral = try await redaction.estimateCollateral()
print("Annotations it takes along:", collateral.count)

// A signed document refuses this save. Find out while everything is still there.
_ = try await viewer.save(document, mode: .rewrite)

// This can't be undone. Ask the user first.
// Deleted by hand, since the apply leaves the text of one with a reply in the file.
for ref in collateral.refs { try await annotations.delete(ref) }
let result = try await redaction.applyAll()
print("Pages changed:", result.results.filter { $0.status == .applied }.count)

// `.rewrite`, never the default `.incremental`: that one still holds what you removed.
let clean = try await viewer.save(document, mode: .rewrite)
print("Clean file:", clean.count, "bytes")

try await viewer.destroy()
