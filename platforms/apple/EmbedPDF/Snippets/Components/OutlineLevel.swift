import EmbedPDF
import Observation

enum LevelError: Error { case unavailable, noSibling, atRoot, treeChanged }

@MainActor
@Observable
final class OutlineEdits {
  let outline: OutlineCapability
  private(set) var operation: Task<Void, Never>?
  private(set) var result: Result<Void, Error>?

  init(outline: OutlineCapability) { self.outline = outline }

  func move(_ id: OutlineItemRef, indent: Bool) {
    guard operation == nil else { return }
    result = nil
    operation = Task {
      defer { self.operation = nil }
      do {
        try await changeLevel(id, indent: indent, in: outline)
        result = .success(())
      } catch {
        result = .failure(error)
      }
    }
  }
}

private func changeLevel(_ id: OutlineItemRef, indent: Bool, in outline: OutlineCapability) async throws {
  try await outline.ensureLoaded()
  guard try await outline.status() == .ready, try await !outline.isIncomplete(),
    try await outline.canEdit(), let item = try await outline.item(id)
  else { throw LevelError.unavailable }

  if indent {
    let siblings = try await outline.children(of: item.parent)
    guard let index = siblings.firstIndex(where: { $0.itemRef == id }), index > 0
    else { throw LevelError.noSibling }
    let previous = siblings[index - 1].itemRef
    try Task.checkCancellation()
    try await outline.move([id], to: previous, position: .end)
    guard try await outline.item(id)?.parent == previous else { throw LevelError.treeChanged }
    try Task.checkCancellation()
    try await outline.expand(previous)
    guard try await outline.isExpanded(previous) else { throw LevelError.treeChanged }
  } else {
    guard let parent = item.parent else { throw LevelError.atRoot }
    guard let row = try await outline.item(parent) else { throw LevelError.treeChanged }
    try Task.checkCancellation()
    try await outline.move([id], to: row.parent, position: .after(item: parent))
    let siblings = try await outline.children(of: row.parent)
    guard let index = siblings.firstIndex(where: { $0.itemRef == parent }),
      index + 1 < siblings.count, siblings[index + 1].itemRef == id
    else { throw LevelError.treeChanged }
  }
}
