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
/// pass.
pub fn is_import_icon_script(script: &str) -> bool {
    static CALL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        let s = r"[\s\x{FEFF}]*";
        regex::Regex::new(&format!(
            r"^{s}event{s}\.{s}target{s}\.{s}buttonImportIcon{s}\({s}\){s}(?:;{s})?$"
        ))
        .expect("the import-icon pattern compiles")
    });
    CALL.is_match(script)
}

/// A widget's press as `readButtonPresses` reads it: each of its two press
/// events (`activate`, `mouseUp`) that holds an action, as `Some` of the
/// lone script it is (`None` for any other action, an unreadable one too).
type Press = Vec<Option<String>>;

/// `readButtonPresses`: each widget's press, opened from its page's
/// `/Annots` without loading the page; `None` for a widget that can't be
/// opened that way.
fn read_button_presses(
    document: &Document,
    widgets: &[FormWidgetRef],
    pages: &mut PageIndexLookup,
) -> Vec<Option<Press>> {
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
            let mut press = Vec::new();
            for event in [AnnotationActionEvent::Activate, AnnotationActionEvent::MouseUp] {
                let Some(model) = document.annotation_action_model(&annotation, event) else {
                    continue;
                };
                // An action that can't be read is held, and is no script.
                let script = read_action_model(&model, &mut budget)
                    .ok()
                    .and_then(|tree| super::format::lone_script_of(&tree).map(str::to_owned));
                press.push(script);
            }
            Some(press)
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
    let presses = read_button_presses(document, widgets, pages);
    !presses.is_empty()
        && presses.iter().all(|press| match press.as_deref() {
            Some([Some(script)]) => is_import_icon_script(script),
            _ => false,
        })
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
