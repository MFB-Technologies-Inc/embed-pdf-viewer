import CustomDump
import EmbedPDF
import Foundation
import Testing

/// The 2026-11-30 catch-up's form surface (CU-C9), through the native engine:
/// a field's assignment (#1166), placeholder (#1173), lock (#1168) and image
/// field (#1177); assigning fields and the design assignment; design mode and
/// the layer's mode; the purposes; the value checks and prefill; a picture put
/// into an image field through the plugin (#1178); the new look settings and
/// settings controls; and a lent widget's placeholder and outline. The same
/// cases as .NET's `FormAssignmentTests` and Kotlin's `FormAssignmentTest`.
extension BaseSuite {
  @Suite
  struct FormAssignmentTests {
    func opened() async throws -> (PDFViewer, DocumentInfo, FormCapability, PageRef) {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", form: FormConfig()))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      let form = try await viewer.form(for: document)
      try await form.refresh()
      let page = try #require(try await viewer.pages(of: document).first).page
      return (viewer, document, form, page)
    }

    func field(
      _ family: FormFieldFamily, _ name: String, on page: PageRef, y: Double, height: Double = 24
    ) -> FormCreateFieldInput {
      FormCreateFieldInput(family: family, name: name, page: page, bounds: Rect(x: 40, y: y, width: 120, height: height))
    }

    func tinyPng() throws -> Data {
      let url = try #require(Bundle.module.url(forResource: "tiny", withExtension: "png", subdirectory: "Fixtures"))
      return try Data(contentsOf: url)
    }

    func expectCode(
      _ code: PDFError.Code, sourceLocation: SourceLocation = #_sourceLocation,
      _ body: @Sendable () async throws -> Void
    ) async {
      await #expect(sourceLocation: sourceLocation) {
        try await body()
      } throws: {
        ($0 as? PDFError)?.code == code
      }
    }

    @Test
    func assignmentPlaceholderAndImageFieldAreWrittenReadAndSaved() async throws {
      let (viewer, document, form, page) = try await opened()
      var initialsInput = field(.text, "initials", on: page, y: 60)
      initialsInput.assignment = .anyone
      initialsInput.placeholder = "Your initials"
      let initials = try await form.create(initialsInput)
      expectNoDifference(initials.assignment, .anyone)
      #expect(initials.groupId == nil)
      expectNoDifference(initials.placeholder, "Your initials")
      #expect(initials.lockedBy == nil)
      var danaInput = field(.text, "dana", on: page, y: 100)
      danaInput.assignment = .group(groupId: "dana")
      let dana = try await form.create(danaInput)
      expectNoDifference(dana.assignment, .group(groupId: "dana"))
      expectNoDifference(dana.groupId, "dana")
      var photoInput = field(.pushbutton, "photo", on: page, y: 140, height: 90)
      photoInput.takesImage = true
      photoInput.layout = .image
      let photo = try await form.create(photoInput)
      expectNoDifference(photo.detail, .pushbutton(hasImage: false, takesImage: true))
      // A blank placeholder is refused.
      await expectCode(.invalidInput) {
        _ = try await form.update(initials.fieldRef, FormFieldPatch(placeholder: "  "))
      }
      let patched = try await form.update(initials.fieldRef, FormFieldPatch(placeholder: "Initial here"))
      expectNoDifference(patched.placeholder, "Initial here")
      let cleared = try await form.update(dana.fieldRef, FormFieldPatch(assignment: .unassigned))
      expectNoDifference(cleared.assignment, .unassigned)
      let reopened = try await viewer.open(try await viewer.save(document))
      let again = try await viewer.form(for: reopened)
      try await again.refresh()
      let found = try await again.field(initials.fieldRef)
      expectNoDifference(found?.assignment, .anyone)
      expectNoDifference(found?.placeholder, "Initial here")
      let danaAgain = try await again.field(dana.fieldRef)
      expectNoDifference(danaAgain?.assignment, .unassigned)
      let photoAgain = try await again.field(photo.fieldRef)
      expectNoDifference(photoAgain?.detail, .pushbutton(hasImage: false, takesImage: true))
      let none = try await again.update(initials.fieldRef, FormFieldPatch(clear: [.placeholder]))
      #expect(none.placeholder == nil)
    }

    @Test
    func fieldsAreAssignedAndTheDesignAssignmentIsSetAndAnnounced() async throws {
      let (_, _, form, page) = try await opened()
      let name = try await form.create(field(.text, "name", on: page, y: 60))
      let events = form.events
      let start = try await form.designAssignment()
      expectNoDifference(start, .unassigned)
      #expect(try await form.canAssign(.anyone))
      try await form.setDesignAssignment(.anyone)
      let design = try await form.designAssignment()
      expectNoDifference(design, .anyone)
      let designGroup = try await form.designGroup()
      #expect(designGroup == nil)
      var changed: (String?, FormFieldAssignment)?
      for await event in events {
        if case let .designGroupChanged(groupID, assignment) = event {
          changed = (groupID, assignment)
          break
        }
      }
      #expect(changed?.0 == nil)
      expectNoDifference(changed?.1, .anyone)
      let assigned = try await form.assign([name.fieldRef], to: .group(groupId: "ari"))
      expectNoDifference(assigned.map(\.assignment), [.group(groupId: "ari")])
      let signature = try await form.create(field(.signature, "sign_here", on: page, y: 120))
      await expectCode(.invalidInput) { _ = try await form.assign([signature.fieldRef], to: .anyone) }
      let kept = try await form.field(signature.fieldRef)
      expectNoDifference(kept?.assignment, .unassigned)
    }

    @Test
    func theLayerSaysItsModeAndTheLentWidgetItsPlaceholderAndOutline() async throws {
      let (viewer, document, form, page) = try await opened()
      var input = field(.text, "initials", on: page, y: 60)
      input.placeholder = "Your initials"
      let created = try await form.create(input)
      let widget = try #require(created.widgets.first?.annotationRef)
      #expect(try await !form.isDesigning())
      let filling = try await form.layerMode()
      expectNoDifference(filling, .fill)
      let interaction = try await viewer.interaction(for: document)
      let annotations = try await viewer.annotations(for: document)
      try await interaction.activateTool(.formEdit)
      #expect(try await form.isDesigning())
      let designing = try await form.layerMode()
      expectNoDifference(designing, .design)
      try await annotations.refresh()
      let lent: AnnotationInfo? = try await annotations.get(widget)
      expectNoDifference(lent?.placeholder?.text, "Your initials")
      #expect(lent?.outline != nil)
      let purposes = try await form.purposes()
      expectNoDifference(
        purposes.map(\.id),
        ["name", "email", "organization", "organization-title", "date-signed", "signature", "initials"])
      #expect(purposes.allSatisfy { !$0.label.isEmpty })
    }

    @Test
    func valuesAreValidatedAndPrefilled() async throws {
      let (_, _, form, page) = try await opened()
      var input = field(.text, "email", on: page, y: 60)
      input.purpose = "email"
      let email = try await form.create(input)
      _ = try await form.update(email.fieldRef, FormFieldPatch(required: true))
      let plain = try await form.validate()
      #expect(plain.required.contains { $0.fieldRef == email.fieldRef })
      #expect(plain.missing.contains { $0.fieldRef == email.fieldRef })
      let checked = try await form.validateValues()
      #expect(!checked.valid)
      expectNoDifference(checked.required.map(\.fieldRef), plain.required.map(\.fieldRef))
      #expect(checked.invalid.isEmpty)
      // The session has no identity: nothing to prefill the email with.
      let prefilled = try await form.prefill()
      #expect(prefilled.applied.isEmpty)
      #expect(prefilled.failed.isEmpty)
    }

    @Test
    func anImageFieldFillsAsAnImageBoxAndTakesAPictureThroughThePlugin() async throws {
      let (_, _, form, page) = try await opened()
      var photoInput = field(.pushbutton, "photo", on: page, y: 200, height: 90)
      photoInput.takesImage = true
      photoInput.placeholder = "Add a photo"
      let photo = try await form.create(photoInput)
      var initialsInput = field(.text, "initials", on: page, y: 60)
      initialsInput.assignment = .anyone
      initialsInput.placeholder = "Your initials"
      let initials = try await form.create(initialsInput)
      let items = try await form.widgets(on: page)
      let image = try #require(items.first { $0.fieldRef == photo.fieldRef })
      expectNoDifference(image.control, .image(hasImage: false))
      let text = try #require(items.first { $0.fieldRef == initials.fieldRef })
      expectNoDifference(text.assignment, .anyone)
      #expect(text.yours && text.empty)
      expectNoDifference(text.placeholder, "Your initials")
      expectNoDifference(text.accent?.color, "#0891b2")
      expectNoDifference(text.accent?.setting, "form.fields.anyoneTintColor")
      let hit = try await form.widget(at: Point(x: image.bounds.x + 10, y: image.bounds.y + 10), on: page)
      #expect(hit?.imageBox == true)
      let png = try tinyPng()
      let filled = try await form.setFieldImage(photo.fieldRef, image: png)
      expectNoDifference(filled.detail, .pushbutton(hasImage: true, takesImage: true))
      await expectCode(.invalidInput) { _ = try await form.setFieldImage(initials.fieldRef, image: png) }
      let emptied = try await form.setFieldImage(photo.fieldRef, image: nil)
      expectNoDifference(emptied.detail, .pushbutton(hasImage: false, takesImage: true))
    }

    @Test
    func theLookSettingsChangeAndThePanelOffersAssignmentAndFormat() async throws {
      let (_, _, form, page) = try await opened()
      let start = try await form.settings()
      #expect(start.fields.tintColor == nil)
      expectNoDifference(start.fields.anyoneTintColor, "#0891b2")
      expectNoDifference(start.fields.placeholder, "rgb(31 42 68 / 0.55)")
      #expect(start.fields.required == nil)
      expectNoDifference(start.toolsJson, "[]")
      try await form.updateSettings(
        FormSettingsPatch(
          fields: FormFieldSettingsPatch(
            tintColor: "#123456", clearAnyoneTintColor: true, placeholder: "gray", required: "crimson"),
          toolsJson: #"[{"id":"form-text","clickCreate":{"width":90,"height":20}}]"#))
      let settings = try await form.settings()
      expectNoDifference(settings.fields.tintColor, "#123456")
      #expect(settings.fields.anyoneTintColor == nil)
      expectNoDifference([settings.fields.placeholder, settings.fields.required], ["gray", "crimson"])
      #expect(settings.toolsJson.contains("form-text"))
      await expectCode(.invalidInput) { try await form.updateSettings(FormSettingsPatch(toolsJson: "{}")) }
      let when = try await form.create(field(.text, "when", on: page, y: 60))
      let panel = try #require(try await form.fieldSettings(when.fieldRef))
      let assignment = try #require(panel.properties.first { $0.control == .assignment })
      #expect(panel.properties.filter { $0.control == .assignment }.count == 1)
      #expect(assignment.assignments?.contains(.anyone) == true)
      #expect(assignment.assignments?.contains(.unassigned) == true)
      let format = try #require(panel.properties.first { $0.control == .format })
      expectNoDifference(format.formatKinds, ["date", "time"])
      #expect(format.datePatterns?.isEmpty == false)
      let placeholder = try #require(panel.properties.first { $0.key == "placeholder" })
      expectNoDifference(placeholder.trimmed, true)
      expectNoDifference(placeholder.maxLength, 256)
    }
  }
}
