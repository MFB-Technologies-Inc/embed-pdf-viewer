import EmbedPDF
import SwiftUI

/// A scrolling strip of page thumbnails over a `ThumbnailModel`.
///
/// The strip is a scroll view around a lazy stack along `axis`. Each cell is
/// 96 points across the strip and as long as the page's shape as shown makes
/// it, so a cell keeps its size when its image lands. A cell loads its
/// thumbnail when it appears and again when the engine invalidates its page.
/// When it leaves, its load is cancelled, which cancels the render unless
/// another load of that page still waits on it. Until an image lands the
/// cell is a plain placeholder. The cell for `current` has an accent
/// outline.
///
/// Each cell is a button that calls `onSelect` with its page. VoiceOver
/// reads a cell as "Page" and its one-based number, and `current` as
/// selected. The strip does not show the model's `error` and does not
/// scroll to `current`; the app does both where it needs them.
///
/// Give the strip the same `pages` the model was made from, and a new model
/// when the page list changes.
///
///     ThumbnailStrip(model: thumbnails, pages: pages, current: currentPage) { page in
///       currentPage = page.page
///     }
@MainActor
public struct ThumbnailStrip: View {
  private let model: ThumbnailModel
  private let pages: [PageInfo]
  private let current: PageRef?
  private let axis: Axis
  private let onSelect: (PageInfo) -> Void

  /// Creates a strip over a model.
  ///
  /// - Parameters:
  ///   - model: The model that renders and caches the thumbnails.
  ///   - pages: The pages to show, in order: the same list the model was made
  ///     from.
  ///   - current: The page whose cell has an accent outline, or `nil` for
  ///     none.
  ///   - axis: The direction the strip scrolls; horizontal by default.
  ///   - onSelect: Called on the main actor with a cell's page when the user
  ///     taps it.
  public init(
    model: ThumbnailModel, pages: [PageInfo], current: PageRef?, axis: Axis = .horizontal,
    onSelect: @escaping (PageInfo) -> Void
  ) {
    self.model = model
    self.pages = pages
    self.current = current
    self.axis = axis
    self.onSelect = onSelect
  }

  public var body: some View {
    let cells = ForEach(pages, id: \.page) { page in
      ThumbnailCell(model: model, page: page, isCurrent: page.page == current, axis: axis) {
        onSelect(page)
      }
    }
    switch axis {
    case .horizontal:
      ScrollView(.horizontal) { LazyHStack(spacing: ThumbnailCell.spacing) { cells }.padding(ThumbnailCell.spacing) }
    case .vertical:
      ScrollView(.vertical) { LazyVStack(spacing: ThumbnailCell.spacing) { cells }.padding(ThumbnailCell.spacing) }
    }
  }
}

/// One page's thumbnail, rendered through a `ThumbnailModel`, for layouts the
/// strip doesn't cover.
///
/// `ThumbnailStrip` is made of these cells. Use one directly to lay thumbnails
/// out another way, such as an adaptive grid. The cell loads its thumbnail
/// when it appears and again when the engine invalidates its page, and
/// cancels the load when it leaves. It is a button that calls `select`.
/// VoiceOver reads it as "Page" and its one-based number, and `isCurrent` as
/// selected.
///
/// The cell is `size` points across `axis` and as long as the page's shape
/// as shown makes it, so it keeps its size when its image lands. Put a
/// vertical cell in a grid column and a horizontal one in a row:
///
///     LazyVGrid(columns: [GridItem(.adaptive(minimum: 96))], spacing: 12) {
///       ForEach(pages, id: \.page) { page in
///         VStack {
///           ThumbnailCell(
///             model: thumbnails, page: page, isCurrent: page.page == currentPage,
///             axis: .vertical
///           ) { currentPage = page.page }
///           Text("\(page.index + 1)")
///         }
///       }
///     }
///
/// Give the cell a page from the list the model was made from.
@MainActor
public struct ThumbnailCell: View {
  static let spacing: CGFloat = 8
  /// The length across the strip that `ThumbnailStrip` uses, in points: the
  /// default `size` of the public initializer.
  static let breadth: CGFloat = 96

  let model: ThumbnailModel
  let page: PageInfo
  let isCurrent: Bool
  let axis: Axis
  let size: CGFloat
  let background: AnyShapeStyle
  let outline: Color
  let select: () -> Void

  /// Creates a cell for one page.
  ///
  /// - Parameters:
  ///   - model: The model that renders and caches the thumbnails.
  ///   - page: The page to show, from the list the model was made from.
  ///   - isCurrent: Whether to draw the outline and mark the cell selected
  ///     for VoiceOver.
  ///   - axis: The direction the cell's row or column runs. A vertical cell
  ///     is `size` wide, a horizontal one `size` high; the other side
  ///     follows the page's shape. Horizontal by default.
  ///   - size: The cell's length across `axis`, in points; 96 by default.
  ///   - background: What fills the cell until the image lands; the
  ///     quaternary style by default.
  ///   - outline: The color of the border drawn when `isCurrent`; the accent
  ///     color by default.
  ///   - select: Called on the main actor when the user taps the cell.
  public init(
    model: ThumbnailModel, page: PageInfo, isCurrent: Bool, axis: Axis = .horizontal,
    size: CGFloat = 96, background: AnyShapeStyle = AnyShapeStyle(.quaternary),
    outline: Color = .accentColor, select: @escaping () -> Void
  ) {
    self.model = model
    self.page = page
    self.isCurrent = isCurrent
    self.axis = axis
    self.size = size
    self.background = background
    self.outline = outline
    self.select = select
  }

  /// What restarts the load task: the model, the page and the page's
  /// revision. The model's identity is part of it, so a model swapped into a
  /// mounted cell loads again even when the page and revision match.
  private struct LoadID: Hashable {
    let model: ObjectIdentifier
    let page: PageRef
    let revision: UInt64
  }

  /// The identity the cell's load task restarts on: the model, the page
  /// and the page's revision. For tests.
  @_spi(Testing) public static func loadID(model: ThumbnailModel, page: PageRef) -> AnyHashable {
    LoadID(model: ObjectIdentifier(model), page: page, revision: model.revision(for: page))
  }

  /// The page's thumbnail, or the background until it lands, as a button
  /// that calls `select`, outlined when `isCurrent`. It loads the thumbnail
  /// when it appears and again when the model invalidates the page.
  public var body: some View {
    Button(action: select) {
      Group {
        if let image = model.image(for: page.page) {
          Image(decorative: image, scale: 1).resizable()
        } else {
          Rectangle().fill(background)
        }
      }
      .aspectRatio(aspectRatio, contentMode: .fit)
      .frame(
        width: axis == .vertical ? size : nil,
        height: axis == .horizontal ? size : nil
      )
      .overlay { Rectangle().strokeBorder(isCurrent ? outline : Color.clear, lineWidth: 2) }
      .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .accessibilityLabel("Page \(page.index + 1)")
    .accessibilityAddTraits(isCurrent ? .isSelected : [])
    // Performance: `revision(for:)` reads one observed dictionary that holds
    // every page's revision, so one page's invalidation evaluates the body
    // of every cell the lazy stack has made, not only that page's. It bites
    // on each annotation edit once a long strip has been scrolled. A stored
    // observable value per page limits an invalidation to its own cell.
    .task(id: Self.loadID(model: model, page: page.page)) {
      await model.load(page.page)
    }
  }

  /// Width over height of the page as shown; a square for a page with no
  /// area.
  private var aspectRatio: CGFloat {
    let size = page.geometry.displayCGSize
    return size.width > 0 && size.height > 0 ? size.width / size.height : 1
  }
}
