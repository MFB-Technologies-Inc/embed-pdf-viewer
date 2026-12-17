import XCTest

/// How many times opening a combo box runs its action. The demo opens
/// `combo_action.pdf` with `--combo-action` and shows how many actions ran.
/// The first two tests check the counter; the others mean nothing without them.
final class ComboBoxActionTests: XCTestCase {
  @MainActor
  func testTheCounterCounts() throws {
    let app = launched()
    app.buttons["submit"].tap()
    expectCount(1, in: app)
  }

  @MainActor
  func testABoxWithNoActionCountsNothing() throws {
    let app = launched()
    let subscribe = app.switches["subscribe"]
    let before = try XCTUnwrap(subscribe.value as? String)
    subscribe.tap()
    expectValue(of: subscribe, toBe: before == "Checked" ? "Not checked" : "Checked")
    expectCount(0, in: app)
  }

  @MainActor
  func testTappingTheBoxRunsTheActionOnce() throws {
    let app = launched()
    let country = app.buttons["country"]
    country.tap()
    let germany = openedMenu(in: app)
    expectCount(1, in: app)
    germany.tap()
    expectValue(of: country, toBe: "Germany")
    expectCount(1, in: app)
  }

  /// A long touch opens the menu before the finger lifts.
  @MainActor
  func testHoldingTheBoxRunsTheActionOnce() throws {
    let app = launched()
    app.buttons["country"].press(forDuration: 1)
    _ = openedMenu(in: app)
    expectCount(1, in: app)
  }

  /// Hold, slide to an option and lift: one touch opens the menu and picks.
  @MainActor
  func testSlidingToAnOptionRunsTheActionOnce() throws {
    let app = launched()
    let country = app.buttons["country"]
    // The first opening shows where the option is.
    country.tap()
    let frame = openedMenu(in: app).frame
    dismissMenu(in: app)
    expectCount(1, in: app)

    let option = app.coordinate(withNormalizedOffset: .zero)
      .withOffset(CGVector(dx: frame.midX, dy: frame.midY))
    // Rests on the option before it lifts, as a finger does: the menu picks
    // what is highlighted, and a drag that lifts at once highlights nothing.
    country.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
      .press(forDuration: 1, thenDragTo: option, withVelocity: .slow, thenHoldForDuration: 0.5)
    expectValue(of: country, toBe: "Germany")
    expectCount(2, in: app)
  }

  @MainActor
  func testOpeningTwiceRunsTheActionTwice() throws {
    let app = launched()
    let country = app.buttons["country"]
    country.tap()
    _ = openedMenu(in: app)
    expectCount(1, in: app)
    dismissMenu(in: app)
    country.tap()
    _ = openedMenu(in: app)
    expectCount(2, in: app)
  }

  /// A box the form has disabled still runs its action, and opens no menu.
  @MainActor
  func testADisabledBoxRunsTheActionOnceAndOpensNoMenu() throws {
    let app = launched(["--combo-disabled"])
    let country = app.buttons["country"]
    // A disabled box reads no value, so this is when the layer disabled it.
    let disabled = expectation(for: NSPredicate(format: "value != 'France'"), evaluatedWith: country)
    wait(for: [disabled], timeout: 10)
    country.tap()
    expectCount(1, in: app)
    XCTAssertFalse(app.buttons["Germany"].exists, "a disabled box opened its menu")
  }

  /// Opening the menu ends an edit in another box and keeps its text.
  @MainActor
  func testOpeningTheMenuEndsAnotherBoxsEdit() throws {
    let app = launched()
    let name = app.buttons["Your full name"]
    name.tap()
    let editor = app.textFields["Your full name"]
    XCTAssertTrue(editor.waitForExistence(timeout: 10), "the editor never opened")
    editor.typeText(" King")
    app.buttons["country"].tap()
    _ = openedMenu(in: app)
    expectCount(1, in: app)
    XCTAssertFalse(editor.exists, "the editor stayed open")
    dismissMenu(in: app)
    expectValue(of: name, toBe: "Ada Lovelace King")
  }

  /// A drag that starts on the box moves the zoomed page, opens no menu and
  /// runs nothing.
  @MainActor
  func testDraggingFromTheBoxMovesThePage() throws {
    let app = launched()
    let country = app.buttons["country"]
    let fitted = country.frame.width
    // In the page's right margin, outside every box's tap area, so the double
    // tap zooms, and near enough that the box stays on screen.
    country.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5))
      .withOffset(CGVector(dx: 30, dy: 0)).doubleTap()
    let zoomed = expectation(
      for: NSPredicate { _, _ in MainActor.assumeIsolated { country.frame.width > fitted * 1.5 } }, evaluatedWith: nil)
    wait(for: [zoomed], timeout: 10)
    RunLoop.current.run(until: Date().addingTimeInterval(1))
    let before = country.frame
    let visible = before.intersection(app.windows.firstMatch.frame)
    let start = app.coordinate(withNormalizedOffset: .zero)
      .withOffset(CGVector(dx: visible.midX, dy: visible.midY))
    start.press(forDuration: 0, thenDragTo: start.withOffset(CGVector(dx: 120, dy: 0)))
    RunLoop.current.run(until: Date().addingTimeInterval(1))
    XCTAssertGreaterThan(country.frame.minX, before.minX + 50, "the page didn't move")
    XCTAssertFalse(app.buttons["Germany"].exists, "the drag opened the menu")
    expectCount(0, in: app)
  }

  /// The demo with the form's boxes up and the counter at zero.
  @MainActor
  private func launched(_ arguments: [String] = []) -> XCUIApplication {
    let app = XCUIApplication()
    app.launchArguments = ["--combo-action"] + arguments
    app.launch()
    XCTAssertTrue(app.buttons["country"].waitForExistence(timeout: 30), "the form layer never showed")
    XCTAssertTrue(app.staticTexts["actionCount"].waitForExistence(timeout: 10), "the demo never counted")
    XCTAssertEqual(app.staticTexts["actionCount"].label, "0")
    return app
  }

  /// The menu's Germany option, once the menu is open.
  @MainActor
  private func openedMenu(in app: XCUIApplication) -> XCUIElement {
    let germany = app.buttons["Germany"]
    XCTAssertTrue(germany.waitForExistence(timeout: 10), "the menu never opened")
    return germany
  }

  /// A tap on the navigation bar's title, which closes the menu and picks
  /// nothing. The status bar above it takes its own taps and leaves the menu up.
  @MainActor
  private func dismissMenu(in app: XCUIApplication) {
    app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)).tap()
    let closed = expectation(for: NSPredicate(format: "exists == false"), evaluatedWith: app.buttons["Germany"])
    wait(for: [closed], timeout: 10)
  }

  /// Waits for `count`, then one second more, so a late extra action fails.
  @MainActor
  private func expectCount(_ count: Int, in app: XCUIApplication, file: StaticString = #filePath, line: UInt = #line) {
    let label = app.staticTexts["actionCount"]
    let deadline = Date().addingTimeInterval(10)
    while label.label != "\(count)", Date() < deadline {
      RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    }
    RunLoop.current.run(until: Date().addingTimeInterval(1))
    XCTAssertEqual(label.label, "\(count)", "actions run", file: file, line: line)
  }

  @MainActor
  private func expectValue(of element: XCUIElement, toBe value: String) {
    let matches = expectation(for: NSPredicate(format: "value == %@", value), evaluatedWith: element)
    wait(for: [matches], timeout: 10)
  }
}
