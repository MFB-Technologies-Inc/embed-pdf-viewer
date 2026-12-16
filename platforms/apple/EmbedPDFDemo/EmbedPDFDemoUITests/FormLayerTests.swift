import XCTest

/// The reader's form layer over `form_fields.pdf`, which the demo opens with
/// `--form-fields`: a checkbox, a text box and a dropdown take input.
final class FormLayerTests: XCTestCase {
  @MainActor
  func testFillTheForm() throws {
    let app = launched()

    // 13 points square at the fitted zoom: its tap area reaches past it.
    let subscribe = app.switches["subscribe"]
    XCTAssertTrue(subscribe.waitForExistence(timeout: 30), "the form layer never showed")
    let before = try XCTUnwrap(subscribe.value as? String)
    subscribe.tap()
    expectValue(of: subscribe, toBe: Self.toggled(before))

    let name = app.buttons["Your full name"]
    XCTAssertTrue(name.waitForExistence(timeout: 10))
    name.tap()
    let editor = app.textFields["Your full name"]
    XCTAssertTrue(editor.waitForExistence(timeout: 10))
    // The editor opens with the cursor after the field's "Ada Lovelace".
    let held = editor.value as? String ?? ""
    editor.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: held.count) + "ACME")
    app.buttons["Done"].tap()
    expectValue(of: name, toBe: "ACME")

    let country = app.buttons["country"]
    XCTAssertTrue(country.waitForExistence(timeout: 10))
    country.tap()
    let germany = app.buttons["Germany"]
    XCTAssertTrue(germany.waitForExistence(timeout: 10), "the dropdown's menu never opened")
    germany.tap()
    expectValue(of: country, toBe: "Germany")

    XCTAssertFalse(app.staticTexts["formError"].exists, "a write failed")
    let screenshot = XCTAttachment(screenshot: app.screenshot())
    screenshot.lifetime = .keepAlways
    add(screenshot)
  }

  /// The checkbox takes a tap after a double tap has zoomed the page in.
  @MainActor
  func testTapACheckboxZoomedIn() throws {
    let app = launched()
    let subscribe = app.switches["subscribe"]
    XCTAssertTrue(subscribe.waitForExistence(timeout: 30), "the form layer never showed")
    let fitted = subscribe.frame.width
    // 44 points below the checkbox is outside every box's tap area, and near
    // enough that the zoom doesn't move the checkbox under the search bar.
    subscribe.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
      .withOffset(CGVector(dx: 0, dy: 44)).doubleTap()
    waitUntil("the double tap zooms in") { subscribe.frame.width > fitted * 1.5 }
    let before = try XCTUnwrap(subscribe.value as? String)
    subscribe.tap()
    expectValue(of: subscribe, toBe: Self.toggled(before))
  }

  /// A double tap on a checkbox is two presses of it, and the page under it
  /// doesn't zoom.
  @MainActor
  func testADoubleTapOnACheckboxDoesNotZoom() throws {
    let app = launched()
    let subscribe = app.switches["subscribe"]
    XCTAssertTrue(subscribe.waitForExistence(timeout: 30), "the form layer never showed")
    let before = try XCTUnwrap(subscribe.value as? String)
    let fitted = subscribe.frame.width
    subscribe.doubleTap()
    // Long enough for a zoom to have run.
    RunLoop.current.run(until: Date().addingTimeInterval(1))
    XCTAssertEqual(subscribe.value as? String, before, "the checkbox didn't take both presses")
    XCTAssertEqual(subscribe.frame.width, fitted, accuracy: 1, "the page zoomed")
  }

  /// A tap past the checkbox's side, in its tap area, checks it.
  @MainActor
  func testATapInsideTheTapAreaChecksTheBox() throws {
    let app = launched()
    let subscribe = app.switches["subscribe"]
    XCTAssertTrue(subscribe.waitForExistence(timeout: 30), "the form layer never showed")
    let before = try XCTUnwrap(subscribe.value as? String)
    // The element's frame is the tap area, 26 points wide around the 13-point
    // box, so 2 points short of its side is outside the box and inside the area.
    subscribe.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
      .withOffset(CGVector(dx: subscribe.frame.width / 2 - 2, dy: 0)).tap()
    expectValue(of: subscribe, toBe: Self.toggled(before))
  }

  /// Checkboxes 20 points square that touch their neighbours, 13 points at
  /// the fitted zoom: no tap area reaches past them, and a tap at each one's
  /// middle still checks it.
  @MainActor
  func testTapAbuttingCheckboxesAtTheFittedZoom() throws {
    let app = launched(["--abutting-fields"])
    for name in ["grid_1_1", "grid_0_0", "grid_0_1", "grid_2_2"] {
      let box = app.switches[name]
      XCTAssertTrue(box.waitForExistence(timeout: 30), "\(name) never showed")
      XCTAssertLessThan(box.frame.width, 15, "\(name) is not at the fitted zoom")
      let before = try XCTUnwrap(box.value as? String)
      box.tap()
      expectValue(of: box, toBe: Self.toggled(before))
    }
    XCTAssertFalse(app.staticTexts["formError"].exists, "a write failed")
  }

  /// A radio reads as selected or not, and a tap selects it.
  @MainActor
  func testARadioReadsAsSelected() throws {
    let app = launched()
    let red = app.buttons["colour: Red"]
    let blue = app.buttons["colour: Blue"]
    XCTAssertTrue(red.waitForExistence(timeout: 30), "the form layer never showed")
    let target = red.value as? String == "Selected" ? blue : red
    XCTAssertEqual(target.value as? String, "Not selected")
    target.tap()
    expectValue(of: target, toBe: "Selected")
  }

  /// A checkbox's state as VoiceOver reads it after a tap.
  private static func toggled(_ value: String) -> String {
    value == "Checked" ? "Not checked" : "Checked"
  }

  /// The keyboard toolbar's Next moves the cursor from "Your full name" to
  /// the field after it in the document's order, the multiline `notes`, and
  /// from there past the checkbox, the radios, the choice boxes and the
  /// button to the next text box, `quantity`.
  @MainActor
  func testNextMovesTheCursorToTheNextField() throws {
    let app = launched()
    let name = app.buttons["Your full name"]
    XCTAssertTrue(name.waitForExistence(timeout: 30), "the form layer never showed")
    name.tap()
    let editor = app.textFields["Your full name"]
    XCTAssertTrue(editor.waitForExistence(timeout: 10))
    waitUntil("the name's editor has the keyboard") { editor.hasKeyboardFocus }
    app.buttons["Next"].tap()
    let notes = openEditor(labelled: "notes", in: app)
    XCTAssertTrue(notes.waitForExistence(timeout: 10), "the next field's editor never opened")
    waitUntil("the next field's editor has the keyboard") { notes.hasKeyboardFocus }
    XCTAssertFalse(app.textFields["Your full name"].exists, "the name's editor stayed open")

    app.buttons["Next"].tap()
    let quantity = openEditor(labelled: "quantity", in: app)
    XCTAssertTrue(quantity.waitForExistence(timeout: 10), "Next from notes never reached quantity")
    waitUntil("quantity's editor has the keyboard") { quantity.hasKeyboardFocus }
  }

  /// A text box's open editor: a text view when multiline, else a text field.
  private func openEditor(labelled label: String, in app: XCUIApplication) -> XCUIElement {
    app.descendants(matching: .any).matching(
      NSPredicate(
        format: "label == %@ AND (elementType == %d OR elementType == %d)", label,
        XCUIElement.ElementType.textView.rawValue, XCUIElement.ElementType.textField.rawValue)
    ).firstMatch
  }

  @MainActor
  private func launched(_ arguments: [String] = []) -> XCUIApplication {
    let app = XCUIApplication()
    app.launchArguments = ["--form-fields"] + arguments
    app.launch()
    return app
  }

  private func expectValue(of element: XCUIElement, toBe value: String) {
    let matches = expectation(for: NSPredicate(format: "value == %@", value), evaluatedWith: element)
    wait(for: [matches], timeout: 10)
  }

  private func waitUntil(_ what: String, _ condition: () -> Bool) {
    let deadline = Date().addingTimeInterval(10)
    while !condition() {
      guard Date() < deadline else { return XCTFail("timed out waiting until \(what)") }
      RunLoop.current.run(until: Date().addingTimeInterval(0.2))
    }
  }
}

extension XCUIElement {
  /// Whether the keyboard types into this element.
  fileprivate var hasKeyboardFocus: Bool { (value(forKey: "hasKeyboardFocus") as? Bool) ?? false }
}
