// Design a form: place fields, see whose each one is, change its settings, and switch to filling in.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.paint
/// Draws what design mode leaves out on one page: each box's tint, its edge and its placeholder.
struct DesignedFields: View {
  let page: StageVisiblePage
  let session: PDFReaderModel.Session
  @State private var boxes: [AnnotationInfo] = []

  var body: some View {
    ZStack(alignment: .topLeading) {
      Color.clear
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
    .task(id: page.page) { await follow() }
  }

  private func follow() async {
    guard let form = try? await session.viewer.form(for: session.document),
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    // Moving a box sends no form event. This comes after every change to a box, a group or the tool.
    let changes = annotations.drafts.overlayChanges
    boxes = await read(form, annotations)
    for await _ in changes { boxes = await read(form, annotations) }
  }

  private func read(_ form: FormCapability, _ annotations: AnnotationCapability) async -> [AnnotationInfo] {
    // Outside design mode the annotation plugin doesn't have the boxes.
    guard (try? await form.isDesigning()) == true,
      let fields = try? await form.fields(FormFilter(page: page.page))
    else { return [] }
    var found: [AnnotationInfo] = []
    for widget in fields.flatMap(\.widgets) where widget.page == page.page {
      guard let ref = widget.annotationRef else { continue }
      // `list(_:)` leaves form boxes out, so ask for each one.
      if let box = try? await annotations.get(ref) { found.append(box) }
    }
    return found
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
struct FormDesigner<Settings: View>: View {
  let data: Data
  /// Your settings panel for one field.
  @ViewBuilder let settings: (FormCapability, FormFieldRef) -> Settings
  @State private var model = PDFReaderModel(features: [.all, .forms])
  @State private var form: FormCapability?
  @State private var canDesign = false
  @State private var selection: [AnnotationInfo] = []
  @State private var selectedField: FormField?

  var body: some View {
    HStack(spacing: 0) {
      VStack(alignment: .leading, spacing: 8) {
        if let tools = session?.tools {
          Toggle(
            "Design",
            isOn: Binding(
              get: { isDesigning },
              set: { on in Task { await design(on, with: tools) } })
          )
          .disabled(!canDesign)
          if isDesigning {
            ToolPicker(model: tools, tools: palette) { Label(title($0), systemImage: "plus.rectangle") }
          }
        }
        // Captured, so that the outlines are drawn again when the selection changes.
        PDFReaderView(model: model) { [selection] page, session in
          DesignedFields(page: page, session: session)
          if let info = session.pageInfo(for: page) {
            SelectedBoxes(
              places: selection.filter { $0.page == page.page }.map { page.localRect($0.rect, info: info) },
              // Several fields move together, but only one at a time resizes.
              showsHandles: selection.count == 1 && selection[0].canUpdate)
          }
        }
      }
      if isDesigning, let form, let selectedField {
        settings(form, selectedField.fieldRef).frame(width: 280)
      }
    }
    .task { await model.open(data) }
    .task(id: session?.document.id) { await follow() }
  }

  private var palette: [ToolID] {
    [.formEdit, .formText, .formCheckbox, .formRadio, .formCombobox, .formListbox, .formButton, .formSignature]
  }

  private func title(_ tool: ToolID) -> String {
    tool.rawValue.replacingOccurrences(of: "form-", with: "").capitalized
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  private func design(_ on: Bool, with tools: ToolModel) async {
    // Writes the text in an open editor before the fields stop taking input.
    if on { await session?.form?.commitDrafts() }
    await tools.activate(on ? .formEdit : .pointer)
  }

  /// `false` too under a design tool when this user may not design the form.
  private var isDesigning: Bool { session?.form?.mode == .design }

  private func follow() async {
    (form, canDesign, selection, selectedField) = (nil, false, [], nil)
    guard let session, let form = try? await session.viewer.form(for: session.document),
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    self.form = form
    canDesign = (try? await form.canDesign()) ?? false
    for await _ in annotations.drafts.overlayChanges {
      selection = (try? await annotations.selected()) ?? []
      // `nil` when boxes of several fields are selected.
      selectedField = try? await form.selectedField()
    }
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
