// Turn the cursor's name into an NSCursor, with a picture of your own for the pen.

#if os(macOS)
  import AppKit
  import EmbedPDF

  @MainActor
  struct ReaderCursors {
    /// The hot spot is the pixel that points: the tip of the pen, at the bottom left.
    let pen = NSCursor(
      image: NSImage(systemSymbolName: "pencil", accessibilityDescription: nil) ?? NSImage(),
      hotSpot: NSPoint(x: 1, y: 14))

    /// Call it from a task of the view that sends the pointer samples.
    func follow(_ interaction: InteractionCapability) async throws {
      let events = interaction.events
      try await interaction.setToolCursor(.ink, cursors: ["crosshair": "pen"])
      let initial = try await interaction.cursor()
      try Task.checkCancellation()
      cursor(named: initial).set()
      for await event in events {
        try Task.checkCancellation()
        if case let .cursorChanged(event) = event { cursor(named: event.cursor).set() }
      }
    }

    func cursor(named name: String) -> NSCursor {
      switch name {
      case "pen": pen
      case "crosshair": .crosshair
      case "text": .iBeam
      case "pointer": .pointingHand
      case "move", "grab": .openHand
      case "copy": .dragCopy
      case "ns-resize": .resizeUpDown
      case "ew-resize": .resizeLeftRight
      case "nwse-resize", "nesw-resize": .crosshair  // AppKit has diagonal arrows from macOS 15.
      default: .arrow
      }
    }
  }
#endif
