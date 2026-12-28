// Replace the name, login, company and email address a document's scripts can read.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().identity(SyncIdentity(userId: "u_381", displayName: "Dana Smith"))
    .interaction().annotation().form(FormConfig())
    .actions(
      .forCurrentTimeZone(
        javascript: ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory()))))
try await viewer.start()
let document = try await viewer.open(data)
// snippet.show
let identity = ActionsScriptIdentity(name: "Reader", loginName: "", corporation: "", email: "")
try await viewer.actions(for: document).updateSettings(
  ActionsSettingsPatch(javascript: ActionsJavaScriptSettingsPatch(identity: identity)))
// snippet.hide
try await viewer.destroy()
