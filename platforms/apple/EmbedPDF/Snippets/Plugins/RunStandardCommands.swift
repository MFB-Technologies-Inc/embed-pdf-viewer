// Install the standard commands, give them a clipboard and a folder, and run one.

import EmbedPDF
import Foundation

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

// Called on the viewer's kernel thread, so each method returns at once.
final class AppCommandsPlatform: StandardCommandsPlatform {
  let folder: URL
  init(folder: URL) { self.folder = folder }

  func saveFile(bytes: Data, fileName: String, contentType: String) {
    let file = folder.appending(path: fileName)
    Task.detached {
      // The name is the document's own, so never write over a file that's already there.
      do { try bytes.write(to: file, options: .withoutOverwriting) } catch { print("Not saved:", error) }
    }
  }

  func copyText(text: String, completion: StandardCommandCompletion) {
    Task { @MainActor in
      #if canImport(UIKit)
      UIPasteboard.general.string = text
      #else
      NSPasteboard.general.clearContents()
      NSPasteboard.general.setString(text, forType: .string)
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
      NSPasteboard.general.setData(png, forType: .png)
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
viewer.setCommandsPlatform(AppCommandsPlatform(folder: .documentsDirectory))
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")

let commands = try await viewer.commands()
for command in try await commands.commands(document: document) where command.visible {
  print(command.id, command.label, command.shortcuts, command.enabled)
}

try await viewer.selection(for: document).selectAll()
if try await commands.execute("selection:copy", document: document) == .executed {
  print("Copied")
}

try await viewer.destroy()
