import CoreGraphics
import EmbedPDF
import EmbedPDFModels
import SwiftUI

/// The form fields of one page a stage shows: the viewer's highlighting over
/// each widget, and a control that takes the user's input.
///
/// The page image already paints every field; the layer draws each widget's
/// `FormFieldChrome` over it (its tint, its edge and its placeholder) and
/// lays a control over the box that writes through `model`. A text field
/// shows an editor once tapped and commits its text on Return, on Done or
/// when it loses the cursor. The editor tells the form when it gains and
/// loses the cursor, so the keyboard toolbar's Previous and Next move it
/// from there; the model lends the form the boxes it moves it into. The
/// committed text stays drawn in the box, opaque, until `drawnRevision` moves
/// to an image asked for after the commit started, or, when the model was made
/// without the page's revisions, to any other image. If the page's new image
/// fails to render, the text stays in the box until a later image shows or the
/// page unloads, also after an undo. A checkbox, a radio, a button and a
/// signature or image box press on a tap; a dropdown opens a menu of its
/// options and a list box a popover. A disabled box takes a tap as a press and
/// opens no editor, menu or popover.
/// Each box takes a tap over at least `minimumHitSize` points each way,
/// short of its neighbours and of the page's edge
/// (`hitOutsets(of:within:minimum:)`).
///
/// While the model's mode is `.show` the layer draws its chrome and takes
/// no touches; in `.design` it draws nothing, since the annotation layer
/// draws the widgets then. With `passesTouches` it takes no touches in any
/// mode, so a gesture under it gets them.
///
/// The layer fills its frame and maps the whole frame onto the page as the
/// stage shows it, so size it to the page and place it over the page's
/// image. It loads the page's widgets while it shows, and unloads them when
/// it goes away, committing any text typed into them. It does not run
/// `model`: run ``FormLayerModel/start()`` once for the document, so the
/// layer follows the form's mode, settings and cursor.
///
/// The layer observes a `FormLayerModel`. Return it from a
/// `StageReaderView`'s page overlay:
///
/// @Snippet(path: "EmbedPDF/Snippets/Reference/ReaderComponents", slice: "forms")
public struct FormLayer: View {
  let drawnRevision: UInt64
  let info: PageInfo
  let model: FormLayerModel
  let passesTouches: Bool
  let visiblePage: StageVisiblePage
  /// The text box whose editor shows.
  @State
  private var editing: WidgetID?
  @FocusState
  private var focus: WidgetID?
  /// The list box whose popover shows.
  @State
  private var listing: WidgetID?

  /// Creates the layer of a page a stage shows.
  ///
  /// - Parameters:
  ///   - model: The document's form layer.
  ///   - visiblePage: The page as the stage reports it.
  ///   - info: The same page's `PageInfo`, for its unrotated size.
  ///   - drawnRevision: The revision of the page image the stage presented,
  ///     not of the one it asked for, from
  ///     `StageReaderModel.presentedRevision(for:)`. A change says the page
  ///     shows a new image; a text committed while that image was being drawn
  ///     may not be in it.
  ///   - passesTouches: Whether every touch passes through to what is under
  ///     the layer.
  public init(
    drawnRevision: UInt64, info: PageInfo, model: FormLayerModel, passesTouches: Bool,
    visiblePage: StageVisiblePage
  ) {
    self.model = model
    self.visiblePage = visiblePage
    self.info = info
    self.drawnRevision = drawnRevision
    self.passesTouches = passesTouches
  }

  public var body: some View {
    let page = visiblePage.page
    let mode = model.mode
    let items = mode == .design ? [] : model.items(on: page)
    let settings = model.settings
    let textColor = SearchHighlightOverlay.cssColor(settings.color)?.color ?? .black
    let boxes = zip(items, Self.tapAreas(of: items, on: visiblePage, info: info)).map { item, area in
      (item: item, outset: area.outset, placement: area.placement)
    }
    ZStack(alignment: .topLeading) {
      ForEach(boxes, id: \.item.widgetID) { box in
        let chrome: FormFieldChrome = Self.chrome(of: box.item, settings: settings, placement: box.placement)
        FormBox(
          chrome: chrome, hitOutset: box.outset, item: box.item, model: model, placement: box.placement,
          takesInput: mode == .fill, textColor: textColor, editing: $editing, listing: $listing, focus: $focus)
      }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .allowsHitTesting(Self.takesTouches(mode: mode, passesTouches: passesTouches))
    .task(id: page) { await model.load(page) }
    .onChange(of: page) { old, _ in
      editing = nil
      focus = nil
      listing = nil
      model.unload(old)
    }
    // The model holds every draft, so unloading the page commits the text
    // of an editor that is still open.
    .onDisappear { model.unload(page) }
    .onChange(of: drawnRevision) { model.pageRendered(page) }
    .onChange(of: focus) { old, new in
      if let old, old != new { commit(old) }
      if new == nil, editing == old { editing = nil }
      tellCursorMoved(from: old, to: new)
    }
    .onChange(of: model.focusedWidget) { old, widget in follow(widget, from: old) }
    #if os(iOS)
    .toolbar {
      if focus != nil {
        ToolbarItemGroup(placement: .keyboard) {
          Button("Previous") { Task { await model.focusNext(backward: true) } }
          Button("Next") { Task { await model.focusNext(backward: false) } }
          Spacer()
          Button("Done") { focus = nil }
        }
      }
    }
    #endif
  }

  /// Writes the draft of the text box `id`, if it has one, in any mode: a
  /// tool picked mid-edit turns the mode to `.show` and closes the editor,
  /// and the text typed before still lands.
  private func commit(_ id: WidgetID) {
    guard let item = model.items(on: visiblePage.page).first(where: { $0.widgetID == id }) else { return }
    // The commit clears the draft before it writes, so a second commit of
    // the same box, from Return and the lost cursor, finds none.
    model.draftEnded(for: item)
  }

  /// Tells the form the cursor left the editor `old` and went into `new`,
  /// so its next move starts from where the cursor is. No task here: the
  /// model keeps the moves in order, and an unload right after knows of them.
  private func tellCursorMoved(from old: WidgetID?, to new: WidgetID?) {
    guard old != new else { return }
    let items = model.items(on: visiblePage.page)
    let left = old.flatMap { id in items.first { $0.widgetID == id } }
    let entered = new.flatMap { id in items.first { $0.widgetID == id } }
    model.cursorMoved(from: left, to: entered)
  }

  /// Opens the editor of the text box the form put the cursor in, when it
  /// is on this page, and closes this page's editor otherwise. When no box
  /// has the cursor, only the editor of `old`, the box that had it, closes: a
  /// tap opens the next box's editor before the form moves the cursor there.
  /// An editor whose box is gone or takes no input closes too, or it would
  /// open by itself once the box is back.
  private func follow(_ widget: AnnotationRef?, from old: AnnotationRef?) {
    let items = model.items(on: visiblePage.page)
    func item(_ widget: AnnotationRef?) -> FormFillItem? {
      widget.flatMap { widget in items.first { $0.annotationRef == widget } }
    }
    func takesText(_ item: FormFillItem) -> Bool {
      guard case .text = item.control else { return false }
      return !item.disabled && model.mode == .fill
    }
    if let item = item(widget), takesText(item) {
      editing = item.widgetID
      focus = item.widgetID
    } else if let editing, widget != nil || editing == item(old)?.widgetID
      || !items.contains(where: { $0.widgetID == editing && takesText($0) })
    {
      focus = nil
      self.editing = nil
    }
  }

  /// Where a widget's box sits in the layer.
  package struct Placement: Equatable {
    /// The box's clockwise turn in degrees: the widget's own and the page's.
    package var angle: Double
    /// The middle of the box, from the layer's top left.
    package var center: CGPoint
    /// View points per page point.
    package var scale: CGFloat
    /// The box before its turn: the widget's `frame` in view points.
    package var size: CGSize

    package init(angle: Double, center: CGPoint, scale: CGFloat, size: CGSize) {
      self.angle = angle
      self.center = center
      self.scale = scale
      self.size = size
    }

    /// The layer's upright rectangle around the turned box.
    var uprightBounds: CGRect {
      let (across, along) = turn
      let width = size.width * across + size.height * along
      let height = size.width * along + size.height * across
      return CGRect(x: center.x - width / 2, y: center.y - height / 2, width: width, height: height)
    }

    /// How far the upright rectangle grows per point the unturned box grows
    /// on every side: 1 at a quarter turn, up to √2 at an eighth.
    var growth: CGFloat { turn.cos + turn.sin }

    /// The magnitudes of the turn's cosine and sine.
    private var turn: (cos: CGFloat, sin: CGFloat) {
      let radians = angle * .pi / 180
      return (abs(cos(radians)), abs(sin(radians)))
    }
  }

  /// The smallest tap area a box gets, in view points: the 44-point minimum
  /// of Apple's Human Interface Guidelines. A box any smaller can lose the
  /// tap to the reader under it: in the demo, a 13-point checkbox never got
  /// a tap at its centre, while the same box with a 17-point tap area did.
  package static let minimumHitSize: CGFloat = 44

  /// How far each box's tap area reaches past its unturned sides, `width`
  /// past the left and right and `height` past the top and bottom, so the
  /// area is at least `minimum` each way. A box never reaches more than half the gap
  /// to its nearest neighbour, so two tap areas never overlap: two radios
  /// 6 points apart reach 3 points each.
  ///
  /// Boxes that touch or overlap get no outset: a tap at the middle of a
  /// 12.8-point box still lands (`testTapAbuttingCheckboxesAtTheFittedZoom`).
  /// The area also stops at the page's edge, so it never reaches over the
  /// next page. `frame` is the page's size in view points, with its origin
  /// at the layer's top left; the layer passes its visible page's
  /// `transform.viewWidth` by `transform.viewHeight`, the turned page's sides
  /// on a rotated page. A box that touches the edge or reaches past it gets
  /// no outset.
  ///
  /// Performance: every pair of boxes is measured, each time the layer is
  /// laid out; a page with hundreds of widgets would want a grid instead.
  package static func hitOutsets(
    of placements: [Placement], within frame: CGSize, minimum: CGFloat = minimumHitSize
  ) -> [CGSize] {
    let bounds = placements.map(\.uprightBounds)
    return placements.indices.map { index in
      let placement = placements[index]
      // To the nearest page edge; zero when the box touches it or reaches past.
      let edge = min(
        bounds[index].minX, bounds[index].minY, frame.width - bounds[index].maxX, frame.height - bounds[index].maxY)
      var room = max(0, edge) / placement.growth
      for other in bounds.indices where other != index {
        // The gap along the axis that separates the two; zero when they touch
        // or overlap.
        let dx = max(bounds[other].minX - bounds[index].maxX, bounds[index].minX - bounds[other].maxX)
        let dy = max(bounds[other].minY - bounds[index].maxY, bounds[index].minY - bounds[other].maxY)
        room = min(room, max(0, max(dx, dy)) / 2 / placement.growth)
      }
      return CGSize(
        width: min(room, max(0, (minimum - placement.size.width) / 2)),
        height: min(room, max(0, (minimum - placement.size.height) / 2)))
    }
  }

  /// Whether the layer takes touches at all.
  private static func takesTouches(mode: FormLayerMode, passesTouches: Bool) -> Bool {
    mode == .fill && !passesTouches
  }

  /// Where each of `items` sits on `visiblePage` and how far its tap area
  /// reaches past it.
  private static func tapAreas(of items: [FormFillItem], on visiblePage: StageVisiblePage, info: PageInfo)
    -> [(placement: Placement, outset: CGSize)]
  {
    let placements = items.map { placement(of: $0, on: visiblePage, info: info) }
    // The page's size as the stage shows it, not the layer's measured size:
    // the boxes are placed by the same transform, and no layout pass has to
    // measure it first.
    let frame = CGSize(width: visiblePage.transform.viewWidth, height: visiblePage.transform.viewHeight)
    return Array(zip(placements, hitOutsets(of: placements, within: frame)))
  }

  /// Whether the layer over `visiblePage` takes a tap at `point`. An app that
  /// lays the layer over its own ``StageReaderView`` answers the view's
  /// `overlayTakesTap` with it, so the page under a box doesn't take the tap
  /// too.
  ///
  /// The answer follows `model` at the time of the call: true in a box's tap
  /// area while the model's mode is `.fill`, and false everywhere on a page
  /// the model hasn't loaded. A disabled box takes its tap too. While a box's
  /// editor is open, the band around it still belongs to the layer: a tap
  /// there reaches neither the editor nor the stage.
  ///
  /// Performance: measures every pair of boxes on the page, once per tap.
  ///
  /// - Parameters:
  ///   - point: The tap in the page's frame, from its top left, as
  ///     `overlayTakesTap` gets it.
  ///   - visiblePage: The page the layer covers.
  ///   - info: That page's info, as given to the layer.
  ///   - model: The layer's model.
  ///   - passesTouches: The value the layer was given. When true the layer
  ///     takes no tap.
  public static func takesTap(
    at point: CGPoint, on visiblePage: StageVisiblePage, info: PageInfo, model: FormLayerModel,
    passesTouches: Bool
  ) -> Bool {
    guard takesTouches(mode: model.mode, passesTouches: passesTouches) else { return false }
    return tapAreas(of: model.items(on: visiblePage.page), on: visiblePage, info: info).contains { area in
      let (placement, outset) = area
      // The point turned back about the box's middle, where the box is upright.
      let radians = placement.angle * .pi / 180
      let dx = point.x - placement.center.x
      let dy = point.y - placement.center.y
      let across = dx * cos(radians) + dy * sin(radians)
      let along = dy * cos(radians) - dx * sin(radians)
      return abs(across) <= placement.size.width / 2 + outset.width
        && abs(along) <= placement.size.height / 2 + outset.height
    }
  }

  /// `item`'s chrome at `placement`, capped by the unturned box's height.
  package static func chrome(of item: FormFillItem, settings: FormFieldSettings, placement: Placement)
    -> FormFieldChrome
  {
    FormFieldChrome.of(item, settings: settings, boxHeight: placement.size.height, viewScale: placement.scale)
  }

  /// Where `item`'s box sits on `visiblePage`. The control is laid out in
  /// the widget's unturned `frame` and turned about the middle of its
  /// `bounds` by its rotation and the page's, so text runs along the field
  /// as the page paints it.
  package static func placement(of item: FormFillItem, on visiblePage: StageVisiblePage, info: PageInfo)
    -> Placement
  {
    // A unit square is one scale wide and tall at any quarter turn.
    let scale = visiblePage.localRect(Rect(x: 0, y: 0, width: 1, height: 1), info: info).width
    let bounds = visiblePage.localRect(item.bounds, info: info)
    return Placement(
      angle: (item.rotation + visiblePage.transform.rotation).truncatingRemainder(dividingBy: 360),
      center: CGPoint(x: bounds.midX, y: bounds.midY),
      scale: scale,
      size: CGSize(width: item.frame.width * scale, height: item.frame.height * scale))
  }
}

/// A widget across reads, as the model tells them apart.
fileprivate struct WidgetID: Hashable {
  let annotObjectNumber: UInt32
  let field: FormFieldRef
}

extension FormFillItem {
  fileprivate var widgetID: WidgetID { WidgetID(annotObjectNumber: annotObjectNumber, field: fieldRef) }
}

/// One widget's box: its chrome, and its control while the fields take input.
private struct FormBox: View {
  let chrome: FormFieldChrome
  /// How far the tap area reaches past each unturned side.
  let hitOutset: CGSize
  let item: FormFillItem
  let model: FormLayerModel
  let placement: FormLayer.Placement
  let takesInput: Bool
  let textColor: Color
  @Binding
  var editing: WidgetID?
  @Binding
  var listing: WidgetID?
  var focus: FocusState<WidgetID?>.Binding

  var body: some View {
    let shown = shownText
    ZStack(alignment: .topLeading) {
      chromeCanvas(placeholder: shown == nil && editing != item.widgetID)
      if takesInput {
        control(shown: shown)
      } else {
        if let shown { textBox(shown) }
        Color.clear
          .accessibilityElement()
          .accessibilityLabel(item.label)
          .accessibilityHint(item.hint ?? "")
      }
    }
    .frame(width: placement.size.width, height: placement.size.height)
    .rotationEffect(.degrees(placement.angle))
    .position(placement.center)
  }

  private var multiline: Bool {
    if case let .text(_, multiline, _, _, _) = item.control { return multiline }
    return false
  }

  private var padding: CGFloat { 2 * placement.scale }

  /// The text a text box holds that the page image may not show yet: its
  /// draft, else the text it committed.
  private var shownText: String? {
    guard case .text = item.control else { return nil }
    return model.draft(for: item) ?? model.committedText(for: item)
  }

  private func chromeCanvas(placeholder showsPlaceholder: Bool) -> some View {
    let chrome = chrome
    let padding = padding
    let multiline = multiline
    return Canvas { context, size in
      let rect = CGRect(origin: .zero, size: size)
      if let fill = chrome.fill { context.fill(Path(rect), with: .color(fill)) }
      if let edge = chrome.edge, chrome.edgeWidth > 0 {
        let half = chrome.edgeWidth / 2
        context.stroke(Path(rect.insetBy(dx: half, dy: half)), with: .color(edge), lineWidth: chrome.edgeWidth)
      }
      guard showsPlaceholder, let words = chrome.placeholder else { return }
      let text = context.resolve(
        Text(words).font(.system(size: chrome.placeholderSize))
          .foregroundStyle(chrome.placeholderColor ?? .gray))
      let inner = rect.insetBy(dx: padding, dy: multiline ? padding : 0)
      let y = multiline ? inner.minY : inner.midY
      let (x, anchor): (CGFloat, UnitPoint) = switch chrome.placeholderAlign {
      case .left: (inner.minX, multiline ? .topLeading : .leading)
      case .center: (inner.midX, multiline ? .top : .center)
      case .right: (inner.maxX, multiline ? .topTrailing : .trailing)
      }
      context.clip(to: Path(rect))
      context.draw(text, at: CGPoint(x: x, y: y), anchor: anchor)
    }
    .allowsHitTesting(false)
    .accessibilityHidden(true)
  }

  @ViewBuilder
  private func control(shown: String?) -> some View {
    let id = item.widgetID
    if item.disabled {
      tapTarget { await model.press(item) }
    } else {
      switch item.control {
      case let .text(value, multiline, password, maxLength, _):
        if editing == id {
          editor(value: value, multiline: multiline, password: password, maxLength: maxLength)
        } else {
          Button {
            editing = id
            // The click runs the widget's action too, as on the web.
            Task {
              await model.focus(item)
              await model.press(item)
            }
          } label: {
            ZStack {
              Color.clear
              if let shown { textBox(shown) }
            }
            .contentShape(hitArea)
          }
          .buttonStyle(.plain)
          .labelled(item)
          .accessibilityValue(password ? "" : shown ?? value)
        }
      case let .toggle(radio, checked, _, _):
        if radio {
          // A radio is a button that is selected or not; tapping a selected
          // one leaves it selected, so it is no toggle.
          tapTarget { await model.press(item) }
            .accessibilityValue(checked ? Text("Selected") : Text("Not selected"))
        } else {
          tapTarget { await model.press(item) }
            .accessibilityAddTraits(.isToggle)
            .accessibilityValue(checked ? Text("Checked") : Text("Not checked"))
        }
      case let .choice(list, _, multi, options, selected):
        if list {
          listBox(options: options, selected: selected, multi: multi)
        } else {
          dropdown(options: options, selected: selected)
        }
      case .button, .signature, .image:
        tapTarget { await model.press(item) }
      }
    }
  }

  private func dropdown(options: [FormChoiceOption], selected: [String]) -> some View {
    #if os(iOS)
      ChoiceMenuButton(
        label: item.label, hint: item.hint, options: options, selected: selected,
        value: Self.chosenLabels(options, selected), onOpen: dropdownOpened,
        onSelect: { value in Task { await model.select([value], for: item) } }
      )
      // UIKit takes touches only inside the view, so the view is the tap area,
      // and the box keeps its own size in the layout.
      .frame(
        width: placement.size.width + 2 * hitOutset.width,
        height: placement.size.height + 2 * hitOutset.height
      )
      .padding(.horizontal, -hitOutset.width)
      .padding(.vertical, -hitOutset.height)
    #else
      Menu {
        ForEach(options, id: \.value) { option in
          Button {
            Task { await model.select([option.value], for: item) }
          } label: {
            if selected.contains(option.value) {
              Label(option.label, systemImage: "checkmark")
            } else {
              Text(option.label)
            }
          }
        }
      } label: {
        Color.clear.contentShape(hitArea)
      }
      .menuStyle(.button)
      .buttonStyle(.plain)
      .menuIndicator(.hidden)
      .accessibilityValue(Self.chosenLabels(options, selected))
      // Opening the menu is the box's click: it runs the widget's action.
      .simultaneousGesture(
        TapGesture().onEnded { dropdownOpened() })
      .labelled(item)
    #endif
  }

  /// Opening the menu is the box's click: it ends another box's edit and runs
  /// the widget's action.
  private func dropdownOpened() {
    focus.wrappedValue = nil
    Task { await model.press(item) }
  }

  private func editor(value: String, multiline: Bool, password: Bool, maxLength: UInt32?) -> some View {
    let item = item
    let model = model
    let text = Binding<String>(
      // The text committed while the page image catches up, not the value
      // the box held before.
      get: { model.draft(for: item) ?? model.committedText(for: item) ?? value },
      set: { typed in
        let clamped = maxLength.map { String(typed.prefix(Int($0))) } ?? typed
        model.setDraft(clamped, for: item)
      })
    let id = item.widgetID
    let prompt = chrome.placeholder.map { Text($0).foregroundStyle(chrome.placeholderColor ?? .gray) }
    return Group {
      if password {
        SecureField("", text: text, prompt: prompt)
      } else if multiline {
        TextField("", text: text, prompt: prompt, axis: .vertical)
      } else {
        TextField("", text: text, prompt: prompt)
      }
    }
    .textFieldStyle(.plain)
    .font(.system(size: chrome.placeholderSize))
    .foregroundStyle(textColor)
    .padding(.horizontal, padding)
    .padding(.vertical, multiline ? padding : 0)
    .frame(
      width: placement.size.width, height: placement.size.height,
      alignment: multiline ? .topLeading : .leading)
    .background(Color.white)
    .focused(focus, equals: id)
    .onSubmit { if !multiline { focus.wrappedValue = nil } }
    // Once the editor is in the hierarchy, so the focus finds it.
    .task { focus.wrappedValue = id }
    .labelled(item)
  }

  private func listBox(options: [FormChoiceOption], selected: [String], multi: Bool) -> some View {
    let id = item.widgetID
    let shows = Binding(get: { listing == id }, set: { if !$0, listing == id { listing = nil } })
    return Button {
      focus.wrappedValue = nil
      listing = id
      Task { await model.press(item) }
    } label: {
      Color.clear.contentShape(hitArea)
    }
    .buttonStyle(.plain)
    .labelled(item)
    .accessibilityValue(Self.chosenLabels(options, selected))
    .popover(isPresented: shows) {
      ChoiceList(multi: multi, options: options, selected: Set(selected)) { values in
        listing = nil
        Task { await model.select(values, for: item) }
      }
      .presentationCompactAdaptation(.popover)
    }
  }

  /// The labels of a choice box's chosen values, for accessibility; a value
  /// no option names, which an editable dropdown can hold, reads as itself.
  private static func chosenLabels(_ options: [FormChoiceOption], _ selected: [String]) -> String {
    selected.map { value in options.first { $0.value == value }?.label ?? value }.joined(separator: ", ")
  }

  /// The box's tap area: the box, reaching ``hitOutset`` past each side.
  private var hitArea: Path {
    Path(
      CGRect(origin: .zero, size: placement.size)
        .insetBy(dx: -hitOutset.width, dy: -hitOutset.height))
  }

  /// A clear box that runs `action` on a tap, after taking the cursor from
  /// any editor so its text commits.
  private func tapTarget(_ action: @escaping @MainActor () async -> Void) -> some View {
    Button {
      focus.wrappedValue = nil
      Task { await action() }
    } label: {
      Color.clear.contentShape(hitArea)
    }
    .buttonStyle(.plain)
    .labelled(item)
  }

  /// `text` as the box shows it until the page image does: opaque, read-only.
  private func textBox(_ text: String) -> some View {
    let password = if case let .text(_, _, password, _, _) = item.control { password } else { false }
    return Text(password ? String(repeating: "•", count: text.count) : text)
      .font(.system(size: chrome.placeholderSize))
      .foregroundStyle(textColor)
      .lineLimit(multiline ? nil : 1)
      .padding(.horizontal, padding)
      .padding(.vertical, multiline ? padding : 0)
      .frame(
        width: placement.size.width, height: placement.size.height,
        alignment: multiline ? .topLeading : .leading)
      .background(Color.white)
      .clipped()
      .allowsHitTesting(false)
  }
}

extension View {
  /// The box's name and hint for accessibility.
  fileprivate func labelled(_ item: FormFillItem) -> some View {
    accessibilityLabel(item.label).accessibilityHint(item.hint ?? "")
  }
}

/// A list box's options, one chosen at a time or several, written on Done.
private struct ChoiceList: View {
  let multi: Bool
  let options: [FormChoiceOption]
  let done: ([String]) -> Void
  @State
  private var chosen: Set<String>

  init(multi: Bool, options: [FormChoiceOption], selected: Set<String>, done: @escaping ([String]) -> Void) {
    self.options = options
    self.multi = multi
    self.done = done
    _chosen = State(initialValue: selected)
  }

  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Spacer()
        Button("Done") { done(options.map(\.value).filter(chosen.contains)) }
          .bold()
      }
      .padding(12)
      List(options, id: \.value) { option in
        Button {
          if multi {
            if chosen.contains(option.value) { chosen.remove(option.value) } else { chosen.insert(option.value) }
          } else {
            chosen = [option.value]
          }
        } label: {
          HStack {
            Text(option.label)
            Spacer()
            if chosen.contains(option.value) { Image(systemName: "checkmark") }
          }
          .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(chosen.contains(option.value) ? .isSelected : [])
      }
      .listStyle(.plain)
    }
    .frame(minWidth: 220, minHeight: 200)
  }
}
