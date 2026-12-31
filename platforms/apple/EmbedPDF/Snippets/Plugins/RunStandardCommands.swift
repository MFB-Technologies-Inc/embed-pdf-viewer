// Install the standard commands, give them a clipboard and a folder, and run one.

import EmbedPDF
import Foundation

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Stores what the commands save. What it throws, the command throws.
struct FolderSaver: ViewerFileSaver {
  let folder: URL

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    // The name comes from the document, so keep its last part only, and never write over a file.
    let name = URL(fileURLWithPath: file.name).lastPathComponent
    try file.bytes.write(to: folder.appending(path: name), options: .withoutOverwriting)
    return .saved
  }
}

/// The clipboard. Called on the viewer's kernel thread, so each method returns at once.
final class Clipboard: StandardCommandsPlatform {
  // Never called, because of `savesFiles: false` below.
  func saveFile(bytes: Data, fileName: String, contentType: String) throws {
    throw HostError.Failed(detail: "This only copies")
  }

  func copyText(text: String, completion: StandardCommandCompletion) {
    Task { @MainActor in
      #if canImport(UIKit)
      UIPasteboard.general.string = text
      #else
      NSPasteboard.general.clearContents()
      guard NSPasteboard.general.setString(text, forType: .string) else {
        completion.fail(PDFError(.operationFailed, detail: "Check the clipboard"))
        return
      }
      #endif
      completion.finish()
    }
  }

  func copyImage(png: Data, completion: StandardCommandCompletion) {
    Task { @MainActor in
      #if canImport(UIKit)
      UIPasteboard.general.setData(png, forPasteboardType: "public.png")
      #else
      NSPasteboard.general.clearContents()
      guard NSPasteboard.general.setData(png, forType: .png) else {
        completion.fail(PDFError(.operationFailed, detail: "Check the clipboard"))
        return
      }
      #endif
      completion.finish()
    }
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().selection().history()
    .commands().standardCommands([.selection, .history, .document]))
try viewer.setPlatform(FolderSaver(folder: .documentsDirectory))
viewer.setCommandsPlatform(Clipboard(), savesFiles: false)
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
guard document.status == .ready else {
  throw PDFError(.notReady, detail: "Open an unlocked PDF for this example")
}

let commands = try await viewer.commands()
for command in try await commands.commands(document: document) where command.visible {
  print(command.id, command.label, command.shortcuts, command.enabled)
}

try await viewer.selection(for: document).selectAll()
switch try await commands.execute("selection:copy", document: document) {
case .executed: print("Copy command ran")
case let .rejected(reason): print("Copy unavailable:", reason)
}

try await viewer.destroy()
