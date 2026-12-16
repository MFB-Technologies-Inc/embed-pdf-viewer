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
    XCTExpectFailure("#74") { expectCount(1, in: app) }
    germany.tap()
    expectValue(of: country, toBe: "Germany")
    XCTExpectFailure("#74") { expectCount(1, in: app) }
  }

  /// A long touch opens the menu before the finger lifts.
  @MainActor
  func testHoldingTheBoxRunsTheActionOnce() throws {
    let app = launched()
    app.buttons["country"].press(forDuration: 1)
    _ = openedMenu(in: app)
    XCTExpectFailure("#74") { expectCount(1, in: app) }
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
    XCTExpectFailure("#74") { expectCount(1, in: app) }

    let option = app.coordinate(withNormalizedOffset: .zero)
      .withOffset(CGVector(dx: frame.midX, dy: frame.midY))
    // Rests on the option before it lifts, as a finger does: the menu picks
    // what is highlighted, and a drag that lifts at once highlights nothing.
    country.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
      .press(forDuration: 1, thenDragTo: option, withVelocity: .slow, thenHoldForDuration: 0.5)
    expectValue(of: country, toBe: "Germany")
    XCTExpectFailure("#74") { expectCount(2, in: app) }
  }

  @MainActor
  func testOpeningTwiceRunsTheActionTwice() throws {
    let app = launched()
    let country = app.buttons["country"]
    country.tap()
    _ = openedMenu(in: app)
    XCTExpectFailure("#74") { expectCount(1, in: app) }
    dismissMenu(in: app)
    country.tap()
    _ = openedMenu(in: app)
    XCTExpectFailure("#74") { expectCount(2, in: app) }
  }

  /// The demo with the form's boxes up and the counter at zero.
  @MainActor
  private func launched() -> XCUIApplication {
    let app = XCUIApplication()
    app.launchArguments = ["--combo-action"]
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
