// Change the layout and rendering budget, then restore the starting settings.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().render(RenderConfig())
  .stage(StageConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let stage = try await viewer.stage(for: document)

try await stage.updateSettings(
  StageSettingsPatch(flow: .paged, spread: .even, zoom: .mode(mode: .fitPage)))
let changed = try await stage.settings()
print(changed.flow, changed.spread)

let render = try await viewer.render(for: document)
try await render.updateSettings(RenderSettingsPatch(
  fullPage: RenderFullPageOptions(maxWidth: 2048),
  tiles: .on(options: RenderTilesOptions(size: 256))))
let budget = try await render.settings()
print(budget.fullPage, budget.tiles)

try await render.resetSettings()
try await stage.resetSettings()
print(try await stage.settings().flow)
try await viewer.destroy()
