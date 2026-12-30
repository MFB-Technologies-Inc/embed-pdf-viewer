//! `EPDFForm_CreateMergedField`: a widget annotation becomes a field of its
//! own, one object, and a refusal writes nothing.
//!
//! The form (its header says so): `person` (5) holds `name` (6) and `email`
//! (8), `plan` (10), `agree` (12) and `hidden` (14).

use pdfium::{CreatableFieldFamily, Document, Library};

const FORM: &str = "packages/engine/main/test/fixtures/form_page_import.pdf";
/// `FPDF_ANNOT_WIDGET`.
const WIDGET: i32 = 20;

fn open() -> Document {
    Document::from_bytes(Library::acquire(), &test_support::fixture(FORM), None)
        .expect("the PDF opens")
}

/// A widget on the first page that is no field's.
fn widget(document: &Document) -> u32 {
    document.create_annotation_raw(0, WIDGET, 0).expect("a widget").object_number()
}

/// Every field's full name, own object number and widget count.
fn fields(document: &Document) -> Vec<(String, u32, u32)> {
    let model = document.form_model().expect("a form model");
    (0..model.field_count())
        .map(|index| {
            let field = model.field(index).expect("a field");
            let name = field.name().unwrap().unwrap_or_default();
            (name, field.object_number(), field.widget_count())
        })
        .collect()
}

#[test]
fn a_widget_becomes_a_field_that_is_one_object_with_it() {
    let document = open();
    let before = fields(&document).len();
    let number = widget(&document);
    assert!(document.create_merged_field(CreatableFieldFamily::Signature, "seal", number, ""));
    let after = fields(&document);
    assert_eq!(after.len(), before + 1);
    assert!(after.contains(&("seal".to_owned(), number, 1)), "{after:?}");
    // It is a field now, so it can't become another.
    assert!(!document.create_merged_field(CreatableFieldFamily::Signature, "again", number, ""));
    assert_eq!(fields(&document), after);
}

#[test]
fn a_refused_field_leaves_the_form_and_the_widget_as_they_were() {
    let document = open();
    let before = fields(&document);
    let number = widget(&document);
    let merged = |name: &str, object_number: u32, family, on_state: &str| {
        document.create_merged_field(family, name, object_number, on_state)
    };
    let signature = CreatableFieldFamily::Signature;
    // Names a field, a group of fields and nothing at all have.
    for taken in ["plan", "person", "person.name", ""] {
        assert!(!merged(taken, number, signature, ""), "{taken:?}");
    }
    // A page, and an object the document hasn't got.
    for no_widget in [3, 9999] {
        assert!(!merged("seal", no_widget, signature, ""), "{no_widget}");
    }
    // A toggle needs a state to turn on with.
    for state in ["", "Off", "O\0n"] {
        assert!(!merged("seal", number, CreatableFieldFamily::Checkbox, state), "{state:?}");
    }
    assert_eq!(fields(&document), before);
    // The widget is still free to become one.
    assert!(merged("seal", number, CreatableFieldFamily::Checkbox, "On"));
}

/// A field made under a parent with an `/Ff` of its own gets its family's
/// flags: the parent's `/Ff` doesn't show through, whichever call makes it.
#[test]
fn a_field_made_under_a_parent_does_not_take_the_parents_flags() {
    // Read-only and required, on `person`; the object only grows, so PDFium
    // rebuilds the cross-reference table.
    let mut bytes = test_support::fixture(FORM);
    let name = b"/T (person)";
    let at = bytes.windows(name.len()).position(|part| part == name).expect("the parent");
    bytes.splice(at..at, b"/Ff 3 ".iter().copied());
    let document = Document::from_bytes(Library::acquire(), &bytes, None).expect("the PDF opens");
    let flags = |name: &str| {
        let model = document.form_model().expect("a form model");
        (0..model.field_count())
            .filter_map(|index| model.field(index))
            .find(|field| field.name().unwrap().as_deref() == Some(name))
            .unwrap_or_else(|| panic!("no {name}"))
            .flags()
    };
    assert_eq!(flags("person.name"), 3, "a field that was there inherits them");
    let text = CreatableFieldFamily::Text;
    assert!(document.create_field(text, "person.apart", 0).is_some());
    assert!(document.create_merged_field(text, "person.merged", widget(&document), ""));
    assert_eq!((flags("person.apart"), flags("person.merged")), (0, 0));
}
