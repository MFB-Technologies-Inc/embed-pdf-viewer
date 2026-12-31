// Design a form: place fields, see whose each one is, change its settings, and preview the result.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.paint
/// Draws what design mode leaves out on one page: each box's tint, its edge and its placeholder.
struct DesignedFields: View {
  let retry: UUID
  let page: StageVisiblePage
  let session: PDFReaderModel.Session
  @State private var problem: String?
  @State private var boxes: [AnnotationInfo] = []

  var body: some View {
    ZStack(alignment: .topLeading) {
      Color.clear
      if let problem { Text(problem).foregroundStyle(.red) }
      if let info = session.pageInfo(for: page) {
        let scale = page.localRect(Rect(x: 0, y: 0, width: 1, height: 1), info: info).width
        ForEach(boxes) { box in
          DesignedField(
            box: box, place: page.localRect(box.rect, info: info), scale: scale,
            pageTurn: page.transform.rotation)
        }
      }
    }
    // A picture: every click has to reach the tool under it.
    .allowsHitTesting(false)
    .accessibilityHidden(true)
    .task(id: retry) { await follow() }
  }

  private func follow() async {
    do {
      let form = try await session.viewer.form(for: session.document)
      let annotations = try await session.viewer.annotations(for: session.document)
      // Moving a box sends no form event. Subscribe before the initial read.
      let changes = annotations.drafts.overlayChanges
      await reload(form, annotations)
      for await _ in changes {
        guard !Task.isCancelled else { return }
        await reload(form, annotations)
      }
    } catch {
      guard !Task.isCancelled else { return }
      boxes = []
      problem = error.localizedDescription
    }
  }

  private func reload(_ form: FormCapability, _ annotations: AnnotationCapability) async {
    do {
      try await read(form, annotations)
      try Task.checkCancellation()
      problem = nil
    } catch {
      guard !Task.isCancelled else { return }
      boxes = []
      problem = error.localizedDescription
    }
  }

  private func read(_ form: FormCapability, _ annotations: AnnotationCapability) async throws {
    guard try await form.status() == .ready else {
      throw PDFError(.operationFailed, detail: "The form isn't ready. Retry the read.")
    }
    guard try await form.isDesigning() else {
      try Task.checkCancellation()
      boxes = []
      return
    }
    let fields = try await form.fields(FormFilter(page: page.page))
    var found: [AnnotationInfo] = []
    for widget in fields.flatMap(\.widgets) where widget.page == page.page {
      guard let ref = widget.annotationRef else { continue }
      // `list(_:)` leaves form boxes out, so ask for each one.
      try Task.checkCancellation()
      if let box = try await annotations.get(ref) { found.append(box) }
    }
    try Task.checkCancellation()
    boxes = found
  }
}

private struct DesignedField: View {
  /// The members of the box's JSON that say how its text runs.
  private struct Look: Decodable {
    var rotation: Double?
    var fontSize: Double?
    var textAlign: String?
  }

  let box: AnnotationInfo
  /// Where the box stands in the overlay.
  let place: CGRect
  /// View points per page point.
  let scale: CGFloat
  let pageTurn: Double

  var body: some View {
    let look = (try? JSONDecoder().decode(Look.self, from: Data(box.fieldsJSON.utf8))) ?? Look()
    let turn = (look.rotation ?? 0) + pageTurn
    let lies = turn.truncatingRemainder(dividingBy: 180) != 0
    let width = lies ? place.height : place.width
    let height = lies ? place.width : place.height
    ZStack(alignment: alignment(box.placeholder?.align ?? look.textAlign)) {
      if let accent = box.accent {
        let color = color(accent.color) ?? .accentColor
        Rectangle().fill(color.opacity(accent.strength)).strokeBorder(color, lineWidth: 1)
      } else if let outline = box.outline {
        Rectangle().strokeBorder(outline.color.flatMap(color) ?? .accentColor.opacity(0.55), lineWidth: 1)
      }
      if let placeholder = box.placeholder {
        Text(placeholder.text)
          .font(.system(size: min((look.fontSize ?? 12) * scale, height * 0.7)))
          .foregroundStyle(color(placeholder.color) ?? .secondary)
          .lineLimit(1)
          .padding(.horizontal, 2 * scale)
      }
    }
    .frame(width: width, height: height)
    .rotationEffect(.degrees(turn))
    .position(x: place.midX, y: place.midY)
  }

  /// Reads `#rrggbb` only. A setting or a group can hold any other CSS color, such as `rgb(31 42 68 / 0.55)`.
  private func color(_ css: String) -> Color? { AnnotationColor(hex: css).map { Color(cgColor: $0.cgColor) } }

  private func alignment(_ align: String?) -> Alignment {
    switch align {
    case "center": .center
    case "right": .trailing
    default: .leading
    }
  }
}
// snippet.end

// snippet.designer
private func requireReadableForm(_ form: FormCapability) async throws {
  guard try await form.canRead() else {
    throw PDFError(.permissionDenied, detail: "You can't read this form.")
  }
  if try await form.status() != .ready {
    try Task.checkCancellation()
    try await form.refresh()
  }
  try Task.checkCancellation()
  guard try await form.status() == .ready else {
    throw PDFError(.operationFailed, detail: "Couldn't read the form. Try again.")
  }
}

struct ToolRequest: Identifiable {
  let id = UUID()
  let value: ToolID
}

struct FormDesigner<Settings: View>: View {
  let model: PDFReaderModel
  @Binding var requested: ToolRequest?
  @ViewBuilder let settings: (FormCapability, FormFieldRef) -> Settings

  var body: some View {
    if case let .ready(session) = model.phase {
      DesignScreen(model: model, session: session, requested: $requested, settings: settings)
        .id(ObjectIdentifier(session.reader))
    }
  }
}

private struct DesignScreen<Settings: View>: View {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  @Binding var requested: ToolRequest?
  let settings: (FormCapability, FormFieldRef) -> Settings
  @State private var retry = UUID()
  @State private var readError: String?
  @State private var problem: String?
  @State private var form: FormCapability?
  @State private var canDesign = false
  @State private var selection: [AnnotationInfo] = []
  @State private var selectedField: FormField?

  var body: some View {
    HStack(spacing: 0) {
      VStack(alignment: .leading, spacing: 8) {
        if let readError { Text(readError).foregroundStyle(.red) }
        Button("Retry selection and overlays") { retry = UUID() }
        if let problem { Text(problem).foregroundStyle(.red) }
        if let error = session.form?.error { Text(error.detail).foregroundStyle(.red) }
        if let tools = session.tools {
          Toggle("Design instead of preview", isOn: Binding(
            get: { isDesigning },
            set: { request($0 ? .formEdit : .pointer) }))
            .disabled(!canDesign && !isDesigning)
          if isDesigning {
            HStack {
              ForEach(palette, id: \.self) { tool in
                Button(title(tool)) { request(tool) }
                  .disabled(tools.isDisabled(tool))
              }
            }
            .task(id: ObjectIdentifier(tools)) { await tools.task() }
          }
        }
        // Captured, so that the outlines are drawn again when the selection changes.
        PDFReaderView(model: model) { [selection, retry] page, session in
          if form != nil {
            DesignedFields(retry: retry, page: page, session: session)
              .id(page.page)
              .id(ObjectIdentifier(session.reader))
          }
          if let info = session.pageInfo(for: page) {
            SelectedBoxes(
              places: selection.filter { $0.page == page.page }.map { page.localRect($0.rect, info: info) },
              // Several fields move together, but only one at a time resizes.
              showsHandles: selection.count == 1 && selection[0].canUpdate)
          }
        }
        .disabled(!isDesigning || requested != nil)
        .allowsHitTesting(isDesigning && requested == nil)
      }
      if isDesigning, let form, let selectedField {
        settings(form, selectedField.fieldRef).frame(width: 280)
      }
    }
    .disabled(requested != nil)
    .allowsHitTesting(requested == nil)
    .task(id: retry) {
      do { try await follow() }
      catch { failedRead(error) }
    }
    .task(id: requested?.id) { [request = requested] in
      guard let request else { return }
      defer {
        if requested?.id == request.id { requested = nil }
      }
      do {
        try Task.checkCancellation()
        problem = nil
        try await activate(request.value)
      } catch {
        if !Task.isCancelled { problem = error.localizedDescription }
      }
    }
  }

  private func failedRead(_ error: Error) {
    guard !Task.isCancelled else { return }
    selection = []
    selectedField = nil
    form = nil
    canDesign = false
    readError = error.localizedDescription
  }

  private func request(_ tool: ToolID) {
    guard requested == nil else { return }
    requested = ToolRequest(value: tool)
  }

  private var palette: [ToolID] {
    [.formEdit, .formText, .formCheckbox, .formRadio, .formCombobox, .formListbox, .formButton, .formSignature]
  }

  private func title(_ tool: ToolID) -> String {
    tool.rawValue.replacingOccurrences(of: "form-", with: "").capitalized
  }

  private var isDesigning: Bool { form != nil && session.form?.mode == .design }

  private func activate(_ tool: ToolID) async throws {
    guard let tools = session.tools, let layer = session.form, let form else {
      throw PDFError(.notFound, detail: "Enable tools and forms on the reader.")
    }
    if tool != .pointer, !isDesigning {
      let pages = try await session.viewer.pages(of: session.document)
      try Task.checkCancellation()
      await layer.commitDrafts()
      try Task.checkCancellation()
      for page in pages {
        if layer.items(on: page.page).contains(where: { layer.draft(for: $0) != nil }) {
          throw PDFError(.invalidInput, detail: "Correct the unfinished fields before designing.")
        }
      }
      if let error = layer.error { throw error }
      if let refusal = layer.lastRejection {
        throw PDFError(.invalidInput, detail: "Check the value of \(refusal.field.name).")
      }
    }
    try Task.checkCancellation()
    await tools.activate(tool)
    try Task.checkCancellation()
    if let error = tools.error { throw error }
    guard tools.activeToolID == tool, try await form.isDesigning() == (tool != .pointer) else {
      throw PDFError(.operationFailed, detail: "The requested tool or mode isn't active.")
    }
  }

  private func follow() async throws {
    let form = try await session.viewer.form(for: session.document)
    let annotations = try await session.viewer.annotations(for: session.document)
    let changes = annotations.drafts.overlayChanges
    try await requireReadableForm(form)
    await reload(form, annotations)
    for await _ in changes {
      guard !Task.isCancelled else { return }
      await reload(form, annotations)
    }
  }

  private func reload(_ form: FormCapability, _ annotations: AnnotationCapability) async {
    do {
      try await readSelection(form, annotations)
      try Task.checkCancellation()
      readError = nil
    } catch { failedRead(error) }
  }

  private func readSelection(_ form: FormCapability, _ annotations: AnnotationCapability) async throws {
    guard try await form.status() == .ready else {
      throw PDFError(.operationFailed, detail: "The form isn't ready. Retry the read.")
    }
    let allowed = try await form.canDesign()
    let boxes = try await annotations.selected()
    let field = try await form.selectedField()
    try Task.checkCancellation()
    self.form = form
    canDesign = allowed
    selection = boxes
    selectedField = field
  }
}

/// The outline of each selected box, and the handles a drag resizes a single one by.
private struct SelectedBoxes: View {
  let places: [CGRect]
  let showsHandles: Bool

  var body: some View {
    Canvas { context, _ in
      for place in places {
        context.stroke(Path(place), with: .style(.tint), lineWidth: 1)
        guard showsHandles else { continue }
        // The plugin's own layout: a box with a side under 48 points has corner handles only, just outside it.
        let isSmall = min(place.width, place.height) < 48
        let frame = isSmall ? place.insetBy(dx: -4, dy: -4) : place
        for x in [frame.minX, frame.midX, frame.maxX] {
          for y in [frame.minY, frame.midY, frame.maxY] {
            let isCorner = x != frame.midX && y != frame.midY
            let isMiddle = x == frame.midX && y == frame.midY
            guard isCorner || !(isSmall || isMiddle) else { continue }
            let handle = Path(CGRect(x: x - 4, y: y - 4, width: 8, height: 8))
            context.fill(handle, with: .color(.white))
            context.stroke(handle, with: .style(.tint), lineWidth: 1)
          }
        }
      }
    }
    .allowsHitTesting(false)
  }
}
// snippet.end
