// Pass the selection shown when the user confirmed Delete.

import EmbedPDF

enum DeleteError: Error { case unavailable, stillPresent }

func deleteSelection(_ selected: [AnnotationInfo], in annotations: AnnotationCapability) async throws {
  let refs = selected.map(\.annotationRef)
  guard !refs.isEmpty, try await annotations.selection.refs() == refs else {
    throw DeleteError.unavailable
  }
  for ref in refs {
    guard case .objectNumber = ref, let info = try await annotations.get(ref), info.subtype != .widget,
      try await annotations.canDelete(ref)
    else { throw DeleteError.unavailable }
  }

  for ref in refs {
    try Task.checkCancellation()
    // An earlier parent may have taken this reply or group member with it.
    guard try await annotations.get(ref) != nil else { continue }
    try await annotations.delete(ref)
    guard try await annotations.get(ref) == nil else { throw DeleteError.stillPresent }
  }
}
