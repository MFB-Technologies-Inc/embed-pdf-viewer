//! Whether a push button takes an image: an image field, which a person
//! fills with a picture (#1177). Ports `core/src/forms/takesImage.ts`.
//!
//! A PDF has no such field type. Acrobat's image field is a push button
//! whose press runs one script, which asks for a picture and puts it in the
//! button as its icon, so that script is the one record of it: a read works
//! the fact out from each widget's press, and a write composes the script.
//! What a widget's press holds is read by
//! [`super::button_image::read_button_presses`]; this module decides from
//! it, and says what a write does.

use serde_json::Value;

use super::snapshot::FormFieldFamily;
use crate::dto::Patch;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::actions::write::{ActionWrite, ActionWriteKind, WidgetActionsPatch};

pub use super::button_image::{IMPORT_ICON_SCRIPT, is_import_icon_script};

/// What one press event of a widget holds (`activate`, `/A`, or `mouseUp`,
/// `/AA /U`), as far as the fact reads it: whether its action is the
/// import-icon script alone. An action that can't be read is held, and is
/// no script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressAction {
    /// One JavaScript action, nothing after it, that is the import-icon call.
    ImportsIcon,
    /// Any other action.
    Other,
}

/// A widget's press (`WidgetPress`): each of its two press events, `None`
/// for one that holds no action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WidgetPress {
    pub activate: Option<PressAction>,
    pub mouse_up: Option<PressAction>,
}

/// One of the two events a press runs (`PressEvent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressEvent {
    Activate,
    MouseUp,
}

/// What a `takesImage` write does to one widget (`PressWrite`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressWrite {
    Keep,
    Write,
    Remove(PressEvent),
}

/// `pressHasAction`: one of the press's two events holds an action.
pub fn press_has_action(press: Option<&WidgetPress>) -> bool {
    press.is_some_and(|press| press.activate.is_some() || press.mouse_up.is_some())
}

/// `pressImportsIcon`: one of the two press events holds the import-icon
/// script alone and the other holds nothing. The widget's other events say
/// nothing either way.
pub fn press_imports_icon(press: Option<&WidgetPress>) -> bool {
    let Some(press) = press else { return false };
    match (press.activate, press.mouse_up) {
        (Some(held), None) | (None, Some(held)) => held == PressAction::ImportsIcon,
        _ => false,
    }
}

/// `takesImageOf`: a push button takes an image when it has a widget and
/// every widget's press is the import-icon script. `presses` holds each
/// widget's, `None` for one whose press can't be read.
pub fn takes_image_of(presses: &[Option<WidgetPress>]) -> bool {
    !presses.is_empty() && presses.iter().all(|press| press_imports_icon(press.as_ref()))
}

/// `importIconAction`: the import-icon script as a write of a widget's
/// activation action.
pub fn import_icon_action<D>() -> ActionWrite<D> {
    ActionWrite {
        kind: ActionWriteKind::Javascript { script: IMPORT_ICON_SCRIPT.to_owned() },
        next: None,
    }
}

/// `imageFieldWidgetActions`: the actions a widget added to an image field
/// is placed with: its own, and the import-icon script as its activation
/// action. A placement that names a press action of its own (`activate` or
/// `mouseUp`, `null` too) keeps it, and the script stays out.
pub fn image_field_widget_actions<D>(
    actions: Option<WidgetActionsPatch<D>>,
) -> WidgetActionsPatch<D> {
    let mut actions = actions.unwrap_or_default();
    if actions.activate.is_keep() && actions.mouse_up.is_keep() {
        actions.activate = Patch::Set(import_icon_action());
    }
    actions
}

fn refused(message: impl Into<String>) -> EngineError {
    EngineError::with_message(EngineErrorCode::InvalidArg, message)
        .with_details(serde_json::json!({ "field": "takesImage" }))
}

fn no_widget() -> EngineError {
    refused(
        "'takesImage' needs a widget: the script that makes an image field is its widgets' press",
    )
}

/// `takesImageWriteOf`: the fact a write gives a field of `family`,
/// checked, or `None` when the write names none. Refused with `InvalidArg`:
/// the fact on a field that is no push button, and a value that is neither
/// `true` nor `false` (`null` included).
pub fn takes_image_write_of(
    write: &Patch<Value>,
    family: FormFieldFamily,
) -> Result<Option<bool>, EngineError> {
    if write.is_keep() {
        return Ok(None);
    }
    if family != FormFieldFamily::Pushbutton {
        let kind = serde_json::to_value(family)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_else(|| "unknown".to_owned());
        return Err(refused(format!("'takesImage' does not apply to a {kind} field")));
    }
    match write {
        Patch::Set(Value::Bool(takes)) => Ok(Some(*takes)),
        _ => Err(refused("'takesImage' is true or false")),
    }
}

/// `assertTakesImageDraft`: a create that names `takesImage` against the
/// widgets it places. The fact beside a press action of a widget's placement
/// (`activate` or `mouseUp`, `null` too) is refused, and so is `true` for a
/// button placed nowhere.
pub fn assert_takes_image_draft<D>(
    takes_image: Option<bool>,
    placements: &[Option<&WidgetActionsPatch<D>>],
) -> Result<(), EngineError> {
    let Some(takes_image) = takes_image else { return Ok(()) };
    for actions in placements.iter().flatten() {
        for (event, write) in [("activate", &actions.activate), ("mouseUp", &actions.mouse_up)] {
            if !write.is_keep() {
                return Err(refused(format!(
                    "'takesImage' writes each widget's press: name it or a widget's actions.{event}, not both"
                )));
            }
        }
    }
    if takes_image && placements.is_empty() {
        return Err(no_widget());
    }
    Ok(())
}

/// `pressWriteOf`: what a `takesImage` write does to one widget, from its
/// press as it reads. `true` writes the script on a widget whose press does
/// nothing, keeps one that has it, and is refused on one whose press does
/// anything else; `false` takes the script off a widget whose press is
/// exactly it and keeps any other.
pub fn press_write_of(
    press: Option<&WidgetPress>,
    takes_image: bool,
) -> Result<PressWrite, EngineError> {
    if !takes_image {
        if !press_imports_icon(press) {
            return Ok(PressWrite::Keep);
        }
        let held_on_activate = press.is_some_and(|press| press.activate.is_some());
        return Ok(PressWrite::Remove(if held_on_activate {
            PressEvent::Activate
        } else {
            PressEvent::MouseUp
        }));
    }
    if press_imports_icon(press) {
        return Ok(PressWrite::Keep);
    }
    if press_has_action(press) {
        return Err(refused(
            "'takesImage' can't be set: a widget's press already runs another action, which is \
             never overwritten. Remove it first (updateWidget, actions.activate and \
             actions.mouseUp)",
        ));
    }
    Ok(PressWrite::Write)
}

/// `assertTakesImage`: `true` checked against a button's widgets before
/// anything is written: it has a widget, every widget's press is free or the
/// script already, and none is out of a write's reach. `presses` is the
/// press of each widget a page shows, `unplaced` how many more it has.
pub fn assert_takes_image(presses: &[WidgetPress], unplaced: usize) -> Result<(), EngineError> {
    if presses.len() + unplaced == 0 {
        return Err(no_widget());
    }
    if unplaced > 0 {
        return Err(refused(
            "'takesImage' can't be set: a widget of the button is on no page, so its press can't \
             be written",
        ));
    }
    for press in presses {
        press_write_of(Some(press), true)?;
    }
    Ok(())
}

/// `assertTakesImage` over presses as [`super::button_image::read_button_presses`]
/// reads them: `None` for a widget that can't be opened.
pub fn assert_takes_image_read(presses: &[Option<WidgetPress>]) -> Result<(), EngineError> {
    let placed: Vec<WidgetPress> = presses.iter().flatten().copied().collect();
    assert_takes_image(&placed, presses.len() - placed.len())
}

/// `pressPatchOf`: what a `takesImage` write does to one widget, as a patch
/// of its actions.
pub fn press_patch_of<D>(write: PressWrite) -> WidgetActionsPatch<D> {
    let mut patch = WidgetActionsPatch::default();
    match write {
        PressWrite::Keep => {}
        PressWrite::Write => patch.activate = Patch::Set(import_icon_action()),
        PressWrite::Remove(PressEvent::Activate) => patch.activate = Patch::Clear,
        PressWrite::Remove(PressEvent::MouseUp) => patch.mouse_up = Patch::Clear,
    }
    patch
}

/// A widget's press from its row's `actions` as a read gives them (a JSON
/// row, a bundle's or a form list's): the trees of `activate` and `mouseUp`.
pub fn press_of_actions(actions: Option<&Value>) -> WidgetPress {
    use crate::features::actions::reader::ActionTree;
    let held = |event: &str| -> Option<PressAction> {
        let tree = actions?.get(event).filter(|tree| !tree.is_null())?;
        let imports =
            serde_json::from_value::<ActionTree<Value>>(tree.clone()).ok().is_some_and(|tree| {
                super::format::lone_script_of(&tree).is_some_and(is_import_icon_script)
            });
        Some(if imports { PressAction::ImportsIcon } else { PressAction::Other })
    };
    WidgetPress { activate: held("activate"), mouse_up: held("mouseUp") }
}

/// `takesImageOf` over widget rows (JSON), each with its `actions`.
pub fn rows_take_image(rows: &[&Value]) -> bool {
    let presses: Vec<Option<WidgetPress>> =
        rows.iter().map(|row| Some(press_of_actions(row.get("actions")))).collect();
    takes_image_of(&presses)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMPORTS: Option<PressAction> = Some(PressAction::ImportsIcon);
    const OTHER: Option<PressAction> = Some(PressAction::Other);

    fn press(activate: Option<PressAction>, mouse_up: Option<PressAction>) -> WidgetPress {
        WidgetPress { activate, mouse_up }
    }

    /// `takesImage.test.ts`, "Acrobat's import-icon script".
    #[test]
    fn the_script_is_the_call_with_space_where_a_script_allows_it_and_no_near_miss() {
        assert_eq!(IMPORT_ICON_SCRIPT, "event.target.buttonImportIcon();");
        assert!(is_import_icon_script(IMPORT_ICON_SCRIPT));
        for script in [
            "event.target.buttonImportIcon()",
            "  event.target.buttonImportIcon();  ",
            "event.target.buttonImportIcon ( ) ;",
            "event . target . buttonImportIcon()",
            "event\n  .target\n  .buttonImportIcon(\n);\n",
            "\tevent.target.buttonImportIcon()\r\n",
            "\u{FEFF}event.target.buttonImportIcon();\u{3000}",
        ] {
            assert!(is_import_icon_script(script), "{script:?}");
        }
        for script in [
            "",
            "event.target.buttonImportIcon",
            "event.target.buttonImportIcon();;",
            "event.target.buttonImportIcon(); app.beep(0);",
            "app.beep(0); event.target.buttonImportIcon();",
            "event.target.buttonImportIcon(\"photo.png\");",
            "event.target.buttonImportIcon(0);",
            "this.getField(\"photo\").buttonImportIcon();",
            "event.source.buttonImportIcon();",
            "event.target.buttonimporticon();",
            "event.target.buttonImportIcon2();",
            "xevent.target.buttonImportIcon();",
            "event.target.button ImportIcon();",
            "if (true) event.target.buttonImportIcon();",
            "(event.target.buttonImportIcon());",
            "event.target.buttonImportIcon(); // ask for a picture",
            "/* ask */ event.target.buttonImportIcon();",
            "var r = event.target.buttonImportIcon();",
            // JavaScript's `\s` has no U+0085, which Rust's has.
            "\u{85}event.target.buttonImportIcon();",
        ] {
            assert!(!is_import_icon_script(script), "{script:?}");
        }
    }

    #[test]
    fn a_long_script_from_a_file_is_read_in_one_pass() {
        let spaces = " ".repeat(200_000);
        let started = std::time::Instant::now();
        for (script, expected) in [
            (format!("{spaces}event.target.buttonImportIcon(){spaces}"), true),
            (format!("event{spaces}.target.buttonImportIcon({spaces});{spaces}"), true),
            (format!("event.target.buttonImportIcon(){spaces}x"), false),
            (format!("event.target.buttonImportIcon();{spaces}x"), false),
            (format!("event.target.buttonImportIcon({spaces}){spaces};{spaces};"), false),
            (format!("{spaces}x"), false),
        ] {
            assert_eq!(is_import_icon_script(&script), expected);
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "{:?}", started.elapsed());
    }

    #[test]
    fn a_press_imports_the_icon_on_one_event_alone() {
        assert!(press_imports_icon(Some(&press(IMPORTS, None))));
        assert!(press_imports_icon(Some(&press(None, IMPORTS))));
        assert!(!press_imports_icon(Some(&press(IMPORTS, IMPORTS))));
        assert!(!press_imports_icon(Some(&press(IMPORTS, OTHER))));
        assert!(!press_imports_icon(Some(&press(OTHER, None))));
        assert!(!press_imports_icon(Some(&press(None, None))));
        assert!(!press_imports_icon(None));
        assert!(!takes_image_of(&[]));
        assert!(takes_image_of(&[Some(press(IMPORTS, None)), Some(press(None, IMPORTS))]));
        assert!(!takes_image_of(&[Some(press(IMPORTS, None)), None]));
    }

    #[test]
    fn a_write_keeps_writes_removes_or_is_refused() {
        let free = press(None, None);
        assert_eq!(press_write_of(Some(&free), true).unwrap(), PressWrite::Write);
        assert_eq!(press_write_of(None, true).unwrap(), PressWrite::Write);
        assert_eq!(press_write_of(Some(&press(None, IMPORTS)), true).unwrap(), PressWrite::Keep);
        let refused = press_write_of(Some(&press(OTHER, None)), true).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::InvalidArg);
        assert_eq!(
            press_write_of(Some(&press(IMPORTS, None)), false).unwrap(),
            PressWrite::Remove(PressEvent::Activate)
        );
        assert_eq!(
            press_write_of(Some(&press(None, IMPORTS)), false).unwrap(),
            PressWrite::Remove(PressEvent::MouseUp)
        );
        assert_eq!(
            press_write_of(Some(&press(IMPORTS, IMPORTS)), false).unwrap(),
            PressWrite::Keep
        );
        assert_eq!(press_write_of(Some(&press(OTHER, None)), false).unwrap(), PressWrite::Keep);
    }

    #[test]
    fn true_needs_a_widget_every_one_on_a_page() {
        assert!(assert_takes_image(&[], 0).is_err());
        assert!(assert_takes_image(&[press(None, None)], 1).is_err());
        assert!(assert_takes_image(&[press(None, None), press(None, IMPORTS)], 0).is_ok());
        assert!(assert_takes_image(&[press(None, None), press(OTHER, None)], 0).is_err());
    }

    #[test]
    fn the_fact_goes_on_a_push_button_only_as_true_or_false() {
        let set = |value: Value| Patch::Set(value);
        assert_eq!(takes_image_write_of(&Patch::Keep, FormFieldFamily::Text).unwrap(), None);
        assert_eq!(
            takes_image_write_of(&set(Value::Bool(true)), FormFieldFamily::Pushbutton).unwrap(),
            Some(true)
        );
        for (value, family) in [
            (set(Value::Bool(true)), FormFieldFamily::Text),
            (set(Value::Bool(false)), FormFieldFamily::Checkbox),
            (set(serde_json::json!("yes")), FormFieldFamily::Pushbutton),
            (set(serde_json::json!(1)), FormFieldFamily::Pushbutton),
            (set(serde_json::json!({})), FormFieldFamily::Pushbutton),
            (Patch::Clear, FormFieldFamily::Pushbutton),
        ] {
            let error = takes_image_write_of(&value, family).unwrap_err();
            assert_eq!(error.code, EngineErrorCode::InvalidArg);
            assert_eq!(error.details.as_ref().unwrap()["field"], "takesImage");
        }
    }

    #[test]
    fn a_new_place_of_an_image_field_gets_the_script_unless_it_names_a_press() {
        let added: WidgetActionsPatch = image_field_widget_actions(None);
        assert_eq!(added.activate, Patch::Set(import_icon_action()));
        let own: WidgetActionsPatch =
            WidgetActionsPatch { mouse_up: Patch::Clear, ..WidgetActionsPatch::default() };
        assert_eq!(image_field_widget_actions(Some(own.clone())), own);
        let focus: WidgetActionsPatch = WidgetActionsPatch {
            focus: Patch::Set(import_icon_action()),
            ..WidgetActionsPatch::default()
        };
        let placed = image_field_widget_actions(Some(focus));
        assert_eq!(placed.activate, Patch::Set(import_icon_action()));
        assert!(!placed.focus.is_keep());
    }
}
