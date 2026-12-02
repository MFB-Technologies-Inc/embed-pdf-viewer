import CustomDump
import EmbedPDF
import Foundation
import Testing

/// The 2026-12-01 catch-up's form surface (CU-C8), through the native engine:
/// repeating a field onto more pages as boxes or as fields (#1190, D-1),
/// whether a field can be repeated, and a toggle field's `hasValuesList`. The
/// same cases as Kotlin's `FormRepeatTest` and .NET's `FormRepeatTests`.
extension BaseSuite {
  @Suite
  struct FormRepeatTests {
    func opened() async throws -> (PDFViewer, DocumentInfo, FormCapability, [PageRef]) {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", history: true, form: FormConfig()))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      let form = try await viewer.form(for: document)
      try await form.refresh()
      let pages = try await viewer.pages(of: document).map(\.page)
      return (viewer, document, form, pages)
    }

    func field(_ family: FormFieldFamily, _ name: String, on page: PageRef, y: Double) -> FormCreateFieldInput {
      FormCreateFieldInput(family: family, name: name, page: page, bounds: Rect(x: 40, y: y, width: 90, height: 30))
    }

    @Test
    func aTextFieldRepeatsOntoEveryPageAsBoxesAndUndoes() async throws {
      let (viewer, document, form, pages) = try await opened()
      #expect(pages.count > 2)
      let text = try await form.create(field(.text, "repeat_me", on: pages[0], y: 60))
      #expect(try await form.canRepeat(text.fieldRef))
      let result = try await form.repeat(text.fieldRef, options: FormRepeatOptions(pages: .all, repeatAs: .boxes))
      expectNoDifference(result.widgets.count, pages.count - 1)
      expectNoDifference(try #require(result.fields.first).widgets.count, pages.count)
      expectNoDifference(result.fields.count, 1)
      expectNoDifference(result.droppedJson, "[]")
      let repeated = try #require(try await form.field(text.fieldRef))
      expectNoDifference(repeated.widgets.count, pages.count)
      try await viewer.history(for: document).undo()
      var widgets = try #require(try await form.field(text.fieldRef)).widgets.count
      for _ in 0..<250 where widgets != 1 {
        try await Task.sleep(for: .milliseconds(20))
        widgets = try #require(try await form.field(text.fieldRef)).widgets.count
      }
      expectNoDifference(widgets, 1)
      try await viewer.destroy()
    }

    @Test
    func anImageFieldRepeatsAsFieldsOntoTheListedPages() async throws {
      let (viewer, _, form, pages) = try await opened()
      var input = field(.pushbutton, "photo", on: pages[0], y: 100)
      input.takesImage = true
      let photo = try await form.create(input)
      let listed = [pages[1], pages[2]]
      let result = try await form.repeat(
        photo.fieldRef, options: FormRepeatOptions(pages: .pages(pages: listed), repeatAs: .fields))
      expectNoDifference(result.fields.count, 2)
      expectNoDifference(result.widgets.count, 2)
      for (copy, page) in zip(result.fields, listed) {
        #expect(copy.fieldRef != photo.fieldRef)
        expectNoDifference(copy.widgets.map(\.page), [page])
        expectNoDifference(copy.detail, .pushbutton(hasImage: false, takesImage: true))
      }
      try await viewer.destroy()
    }

    @Test
    func aSignatureFieldCannotRepeatAndARadioGroupSaysWhetherItListsItsValues() async throws {
      let (viewer, _, form, pages) = try await opened()
      let signature = try await form.create(field(.signature, "sign_here", on: pages[0], y: 140))
      #expect(try await !form.canRepeat(signature.fieldRef))
      await #expect {
        try await form.repeat(signature.fieldRef, options: FormRepeatOptions(pages: .all))
      } throws: {
        ($0 as? PDFError)?.code == .invalidInput
      }
      var input = field(.radio, "choice", on: pages[0], y: 180)
      input.exportValue = "A"
      let radio = try await form.create(input)
      // A group made here names its values by its buttons' on-states.
      guard case let .radio(_, _, _, hasValuesList) = radio.detail else {
        Issue.record("not a radio: \(radio.detail)")
        return
      }
      #expect(!hasValuesList)
      try await viewer.destroy()
    }
  }
}
