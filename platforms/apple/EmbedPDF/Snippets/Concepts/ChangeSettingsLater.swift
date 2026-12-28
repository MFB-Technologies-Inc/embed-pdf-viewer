// Show facing pages in a calm, paged layout, then go back to the starting settings.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().stage(StageConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let stage = try await viewer.stage(for: document)

try await stage.updateSettings(
  StageSettingsPatch(flow: .paged, spread: .even, zoom: .mode(mode: .fitPage)))
let changed = try await stage.settings()
print(changed.flow, changed.spread)

try await stage.resetSettings()
print(try await stage.settings().flow)
try await viewer.destroy()
