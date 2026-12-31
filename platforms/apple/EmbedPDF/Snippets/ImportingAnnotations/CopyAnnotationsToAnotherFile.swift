// Export one file's annotations, and import them into another by page position.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let draft = try await viewer.open(data)
let final = try await viewer.open(data)
let page = try await viewer.pages(of: draft)[0].page
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#
_ = try await viewer.annotations(for: draft).create(square, on: page)
// snippet.show
struct Dropped: Decodable {
  var reason: String
  // Set when only this field was left out and the annotation itself arrived.
  var field: String?
}

let source = try await viewer.annotations(for: draft)
try await source.drafts.finishInkDraft()
let bundle = try await source.export()

let target = try await viewer.annotations(for: final)
let result = try await target.import(bundle, optionsJSON: #"{"pages": "by-position"}"#)
print("\(result.annotationInfos.count) imported")
for drop in try JSONDecoder().decode([Dropped].self, from: Data(result.droppedJson.utf8)) {
  print("left out \(drop.field ?? "an annotation"): \(drop.reason)")
}
// snippet.hide
print(try await target.import(bundle).droppedJson)
try await viewer.destroy()
