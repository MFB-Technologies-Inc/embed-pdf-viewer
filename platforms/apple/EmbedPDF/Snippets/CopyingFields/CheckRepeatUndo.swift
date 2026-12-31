import EmbedPDF

enum RepeatReadError: Error { case unavailable }

func remainingCopies(_ copies: [FormField], in form: FormCapability) async throws -> [FormField] {
  try await form.refresh()
  guard try await form.status() == .ready, let snapshot = try await form.snapshot() else {
    throw RepeatReadError.unavailable
  }
  try Task.checkCancellation()
  let refs = copies.map(\.fieldRef)
  return snapshot.fields.filter { refs.contains($0.fieldRef) }
}
