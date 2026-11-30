//! A push button's image: the drawing its widgets name as their icon
//! (`/MK /I`). Ports `services/src/features/forms/internal/buttonImage.ts`
//! (7d5691a5a); `readButtonHasImage` and `PageIndexLookup` are in
//! [`super::snapshot`], where the read uses them.
//!
//! The image is a drawing of the document ([`drawing_for_format`]), the same
//! one a stamp or a signature mark of the same picture places, so the
//! document holds it once however many fields show it.

use pdfium::{Annotation, Document, MkIcon};

use super::snapshot::{FormWidgetRef, PageIndexLookup};
use super::takes_image::{PressAction, PressWrite, WidgetPress, press_patch_of, takes_image_of};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::write::stamp::{
    DrawingIndex, drawing_for_format, picture_format_of,
};

/// The script an image field's press runs, as Acrobat's image field tool
/// writes it (`IMPORT_ICON_SCRIPT`, #1177).
pub const IMPORT_ICON_SCRIPT: &str = "event.target.buttonImportIcon();";

/// `isImportIconScript`: Acrobat's import-icon call and nothing else: white
/// space wherever a script allows it, and one `;` after it or none.
/// `regex` runs in linear time, so a long script from the file reads in one
/// pass. The white space is JavaScript's `\s`, named one by one: Rust's
/// `\s` also takes U+0085, which JavaScript's doesn't.
pub fn is_import_icon_script(script: &str) -> bool {
    static CALL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        let s = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*";
        regex::Regex::new(&format!(
            r"^{s}event{s}\.{s}target{s}\.{s}buttonImportIcon{s}\({s}\){s}(?:;{s})?$"
        ))
        .expect("the import-icon pattern compiles")
    });
    CALL.is_match(script)
}

/// `readButtonPresses`: each widget's press, its activation action (`/A`)
/// and its mouse-up action (`/AA /U`), the two a click runs, in `widgets`
/// order; `None` for a widget that can't be opened from its page's
/// `/Annots` without loading the page (one on no page, or stored inline).
/// Each widget has a read budget of its own; an action past it, or one that
/// can't be read, is held and is no script.
pub fn read_button_presses(
    document: &Document,
    widgets: &[FormWidgetRef],
    pages: &mut PageIndexLookup,
) -> Vec<Option<WidgetPress>> {
    use crate::features::actions::reader::read_action_model;
    use crate::features::actions::vocabulary::ActionReadBudgetTracker;
    use pdfium::AnnotationActionEvent;
    widgets
        .iter()
        .map(|widget| {
            if widget.page_object_number == 0 || widget.annot_object_number == 0 {
                return None;
            }
            let page_index = pages.index_of(document, widget.page_object_number)?;
            let annotation = document
                .raw_annotation_index_by_object_number(page_index, widget.annot_object_number)
                .and_then(|index| document.raw_annotation(page_index, index))?;
            let mut budget = ActionReadBudgetTracker::default();
            let mut read = |event| {
                let model = document.annotation_action_model(&annotation, event)?;
                let imports = read_action_model(&model, &mut budget).ok().is_some_and(|tree| {
                    super::format::lone_script_of(&tree).is_some_and(is_import_icon_script)
                });
                Some(if imports { PressAction::ImportsIcon } else { PressAction::Other })
            };
            let activate = read(AnnotationActionEvent::Activate);
            let mouse_up = read(AnnotationActionEvent::MouseUp);
            Some(WidgetPress { activate, mouse_up })
        })
        .collect()
}

/// `readButtonTakesImage` (`takesImageOf`): whether a push button is an
/// image field: it has a widget, and every widget's press is Acrobat's
/// import-icon script and nothing else (`pressImportsIcon`). A widget whose
/// press can't be read makes it none.
pub fn read_button_takes_image(
    document: &Document,
    widgets: &[FormWidgetRef],
    pages: &mut PageIndexLookup,
) -> bool {
    takes_image_of(&read_button_presses(document, widgets, pages))
}

/// `writeWidgetPress`: what a `takesImage` write does to one widget
/// (`pressWriteOf`): the import-icon script as its activation action, or
/// the event that holds the script emptied. Its other actions are left
/// alone, and a widget the write keeps is not opened.
pub fn write_widget_press(
    document: &Document,
    pages: &mut PageIndexLookup,
    widget: &FormWidgetRef,
    write: PressWrite,
) -> Result<(), EngineError> {
    if write == PressWrite::Keep {
        return Ok(());
    }
    let annotation = open_widget_raw(document, pages, widget)?;
    crate::features::actions::write::write_widget_actions(
        document,
        &annotation,
        Some(&press_patch_of(write)),
    )
}

/// What a push button's image is called in a refusal (`pictureFormatOf`'s
/// `what`).
const WHAT: &str = "a push button's image";

/// The drawing `bytes` (a PNG, a JPEG or a one-page PDF) are in the
/// document, found again when the document holds it already, else added.
/// Bytes that are none of the three are refused with `InvalidArg` naming the
/// `image` resource, and a PDF that doesn't open with `MalformedPdf`.
pub fn image_drawing(
    document: &Document,
    drawings: &mut DrawingIndex,
    bytes: &[u8],
) -> Result<u32, EngineError> {
    let format = picture_format_of(document, bytes, WHAT, false, "image")?;
    drawing_for_format(document, drawings, bytes, format)
}

/// Check `bytes` as a push button's image before anything is written
/// (`pictureFormatOf`), without adding a drawing.
pub fn check_image(document: &Document, bytes: &[u8]) -> Result<(), EngineError> {
    picture_format_of(document, bytes, WHAT, false, "image").map(|_| ())
}

/// A widget opened from its page's `/Annots`, without loading the page
/// (`openAnnotRaw`). `NotFound` for a widget on no page, or one its page
/// doesn't list.
fn open_widget_raw<'d>(
    document: &'d Document,
    pages: &mut PageIndexLookup,
    widget: &FormWidgetRef,
) -> Result<Annotation<'d>, EngineError> {
    let not_found = || {
        EngineError::with_message(
            EngineErrorCode::NotFound,
            format!("no widget {} on its page", widget.annot_object_number),
        )
    };
    if widget.page_object_number == 0 {
        return Err(not_found());
    }
    let page_index = pages.index_of(document, widget.page_object_number).ok_or_else(not_found)?;
    let index = document
        .raw_annotation_index_by_object_number(page_index, widget.annot_object_number)
        .ok_or_else(not_found)?;
    document.raw_annotation(page_index, index).ok_or_else(not_found)
}

/// The drawing a push button's widget shows as its icon (`/MK /I`), by
/// object number; `None` for none (`readWidgetIcon`).
pub fn read_widget_icon(
    document: &Document,
    pages: &mut PageIndexLookup,
    widget: &FormWidgetRef,
) -> Result<Option<u32>, EngineError> {
    Ok(open_widget_raw(document, pages, widget)?.mk_icon(MkIcon::Normal))
}

/// Make a push button's widget show `drawing` as its icon (`/MK /I`) and
/// draw its look again from it, or, with `None`, take the icon out and draw
/// its box again (`setWidgetIcon`). A widget without an icon is left as it
/// is by `None`, and one that names `drawing` already by `drawing`.
pub fn set_widget_icon(
    document: &Document,
    pages: &mut PageIndexLookup,
    widget: &FormWidgetRef,
    drawing: Option<u32>,
) -> Result<(), EngineError> {
    let annotation = open_widget_raw(document, pages, widget)?;
    if annotation.mk_icon(MkIcon::Normal) == drawing {
        return Ok(());
    }
    let written = match drawing {
        None => annotation.clear_mk_icon(MkIcon::Normal),
        Some(drawing) => annotation.set_mk_icon(MkIcon::Normal, drawing),
    };
    if !written {
        return Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "the push button's icon (/MK /I) could not be written",
        ));
    }
    if !annotation.generate_form_field_appearance() {
        return Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "the push button's look could not be drawn",
        ));
    }
    Ok(())
}

/// The drawing a push button's image is: the first of its widgets' icons
/// (`imageOf`); `None` when none has one.
pub fn image_of(
    document: &Document,
    pages: &mut PageIndexLookup,
    widgets: &[FormWidgetRef],
) -> Result<Option<u32>, EngineError> {
    for widget in widgets.iter().filter(|widget| widget.page_object_number != 0) {
        if let Some(drawing) = read_widget_icon(document, pages, widget)? {
            return Ok(Some(drawing));
        }
    }
    Ok(None)
}
