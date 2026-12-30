//! `services/looks.ts`: what a shown widget looks like now, the engine's
//! picture or the painter's drawing of it (`epdf-form-core`).
//!
//! A widget's look is everything its picture depends on: its size and turn,
//! its style, and what it shows (the value, as this session formatted it).
//! Its place isn't, nor the state a toggle shows. A widget is `pending`
//! while its look in the view isn't its confirmed look: a value typed or
//! calculated, a restyle, a field just placed. The layer then draws the
//! painter's scene.
//!
//! `listShownWidgets` is memoized as the TypeScript's `shownOn` is, by its
//! inputs' identities; the other reads are computed when asked.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use epdf_annotation_core::types::Painter;
use epdf_form_core::{
    FieldFacts, SceneNode, ShownValue, TextEditorLayout, WidgetPlacement, WidgetRow, paints,
    text_editor_layout, widget_drawing, widget_scene,
};
use epdf_geometry::Rect;
use serde_json::{Value, json};

use crate::model::{
    FieldIndex, ShownWidget, field_for_widget, picture_version_of, shown_widgets_of, widget_row_of,
};
use crate::value::{get, items, json_stringify, number_key, str_of, truthy};

/// One page's `listShownWidgets` answer and what it was made from: the
/// view, the confirmed form, the formatted texts' version and lending.
pub(crate) struct ShownOn {
    view: Rc<FieldIndex>,
    truth: Rc<FieldIndex>,
    formatted: u64,
    lending: bool,
    shown: Rc<Vec<ShownWidget>>,
}

/// `drawings`: each row's live drawing and the field it draws the row of,
/// by the row's identity, as the TypeScript's `WeakMap` keeps them. An
/// entry holds both weakly, so it keeps neither alive; one whose row is gone
/// is dropped when the next drawing is kept.
#[derive(Default)]
pub(crate) struct Drawings(RefCell<HashMap<*const Value, Drawing>>);

struct Drawing {
    row: Weak<Value>,
    field: Weak<Value>,
    painter: Painter,
}

/// `WidgetPainting`: a widget as the painter draws it, its scene on the page.
#[derive(Clone, Debug)]
pub struct WidgetPainting {
    pub scene: Vec<SceneNode>,
}

/// A widget row or field as the painter reads it. The TypeScript hands the
/// engine's DTO to the painter as it is; here it is decoded first, and a DTO
/// that no longer decodes is reported, not drawn (a Rust-only console line,
/// `[form] the painter could not read a widget:`).
fn decoded<T: serde::de::DeserializeOwned>(value: &Value) -> Option<T> {
    match T::deserialize(value) {
        Ok(decoded) => Some(decoded),
        Err(error) => {
            crate::console::error(
                "[form] the painter could not read a widget:",
                json!({ "message": error.to_string(), "value": value }),
            );
            None
        }
    }
}

/// `numberOf(ref)`: an object-number ref's number, else -1.
fn number_of(reference: &Value) -> f64 {
    if str_of(reference, "kind") == Some("objectNumber") {
        get(reference, "objectNumber").and_then(Value::as_f64).unwrap_or(f64::NAN)
    } else {
        -1.0
    }
}

fn or_null(v: Option<&Value>) -> Value {
    match v {
        Some(v) if !v.is_null() => v.clone(),
        _ => Value::Null,
    }
}

fn rect_of(value: &Value) -> Rect {
    let n = |k: &str| get(value, k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    Rect { x: n("x"), y: n("y"), width: n("width"), height: n("height") }
}

impl crate::controller::Core {
    /// `lookKeyOf(row, field)`: what the widget's picture depends on, as one string.
    fn look_key_of(&self, row: &Value, field: Option<&Value>) -> String {
        let bx = get(row, "box").filter(|b| !b.is_null()).or_else(|| get(row, "rect"));
        let member = |key: &str| field.and_then(|f| get(f, key)).cloned().unwrap_or(Value::Null);
        let formatted = |field: &Value| {
            self.formatted.text_of(field).map(Value::String).unwrap_or_else(|| member("value"))
        };
        let content = match field.and_then(|f| str_of(f, "kind")) {
            Some("text") => json!([
                formatted(field.unwrap()),
                member("multiline"),
                member("password"),
                member("comb"),
                member("maxLength"),
            ]),
            Some("combobox") => json!([formatted(field.unwrap())]),
            Some("listbox") => {
                let options: Vec<Value> = field
                    .map(|f| items(f, "options"))
                    .unwrap_or(&[])
                    .iter()
                    .map(|o| json!([or_null(get(o, "label")), or_null(get(o, "selected"))]))
                    .collect();
                json!([member("topIndex"), options])
            }
            _ => json!([field.and_then(|f| get(f, "kind")).cloned().unwrap_or(Value::Null)]),
        };
        let size = |key: &str| bx.and_then(|b| get(b, key)).cloned().unwrap_or(Value::Null);
        let rotation = match get(row, "rotation") {
            Some(v) if !v.is_null() => v.clone(),
            _ => json!(0),
        };
        json_stringify(&json!([
            size("width"),
            size("height"),
            rotation,
            or_null(get(row, "color")),
            or_null(get(row, "interiorColor")),
            or_null(get(row, "strokeWidth")),
            or_null(get(row, "borderStyle")),
            or_null(get(row, "dashArray")),
            or_null(get(row, "fontFamily")),
            or_null(get(row, "fontSize")),
            or_null(get(row, "fontColor")),
            or_null(get(row, "textAlign")),
            or_null(get(row, "caption")),
            or_null(get(row, "checkStyle")),
            content,
        ]))
    }

    /// `lookOf(index, number)`.
    fn look_of(&self, index: &FieldIndex, number: f64) -> Option<String> {
        let row = widget_row_of(index, number)?;
        Some(self.look_key_of(row, field_for_widget(index, number)))
    }

    /// `listShownWidgets(page)`: the widgets a page shows, in the order the
    /// page draws them; in design mode none, the annotation layer draws them.
    /// The same list while the view, the confirmed form, the formatted texts
    /// and lending stay the same (`shownOn` in the TypeScript).
    pub fn list_shown_widgets(&self, page: &Value) -> Rc<Vec<ShownWidget>> {
        let Some(info) = self.get_page(page) else { return Rc::default() };
        let page = get(&info, "ref").and_then(|r| get(r, "objectNumber")).and_then(Value::as_f64);
        let Some(page) = page else { return Rc::default() };
        let view = self.view();
        let truth = self.truth();
        let formatted = self.formatted.version();
        let lending = self.lending();
        let key = number_key(page);
        if let Some(kept) = self.shown_widgets.borrow().get(&key)
            && Rc::ptr_eq(&kept.view, &view)
            && Rc::ptr_eq(&kept.truth, &truth)
            && kept.formatted == formatted
            && kept.lending == lending
        {
            return kept.shown.clone();
        }
        let shown = Rc::new(if lending {
            Vec::new()
        } else {
            shown_widgets_of(&view, page, &|row| {
                let number = number_of(get(row, "ref").unwrap_or(&Value::Null));
                (
                    self.look_of(&view, number) != self.look_of(&truth, number),
                    picture_version_of(&truth, number),
                )
            })
        });
        self.shown_widgets
            .borrow_mut()
            .insert(key, ShownOn { view, truth, formatted, lending, shown: shown.clone() });
        shown
    }

    /// `looks.isPending(ref)`: the widget's look in the view isn't its
    /// confirmed look yet.
    pub fn widget_is_pending(&self, reference: &Value) -> bool {
        let number = number_of(reference);
        self.look_of(&self.view(), number) != self.look_of(&self.truth(), number)
    }

    /// `paint(row, box, rotation)`: the painter's drawing of `row` in the
    /// view's field, as this session formatted it, at `box`, turned.
    fn paint(&self, row: &Value, bx: Rect, rotation: Option<f64>) -> Option<Vec<SceneNode>> {
        let view = self.view();
        let field = field_for_widget(&view, number_of(get(row, "ref").unwrap_or(&Value::Null)))?;
        self.paint_in(row, field, bx, rotation)
    }

    /// `paintIn(row, field, box, rotation)`: [`Self::paint`] with the field
    /// given: one the view has, or one a tool would place.
    fn paint_in(
        &self,
        row: &Value,
        field: &Value,
        bx: Rect,
        rotation: Option<f64>,
    ) -> Option<Vec<SceneNode>> {
        let text = self.formatted.text_of(field);
        let mut widget: WidgetRow = decoded(row)?;
        widget.box_ = Some(bx);
        let facts: FieldFacts = decoded(field)?;
        let shown = ShownValue { text, checked: None };
        let drawing = widget_drawing(&widget, &facts, &shown)?;
        Some(widget_scene(&drawing, &WidgetPlacement { box_: bx, rotation }))
    }

    /// `getWidgetPainting(widget)`: the painter's drawing of a widget as the
    /// view has it; `None` for one it doesn't draw.
    pub fn get_widget_painting(&self, reference: &Value) -> Option<WidgetPainting> {
        let view = self.view();
        let row = widget_row_of(&view, number_of(reference))?.clone();
        let bx = get(&row, "box").filter(|b| !b.is_null()).or_else(|| get(&row, "rect"));
        let bx = rect_of(bx.unwrap_or(&Value::Null));
        let rotation = get(&row, "rotation").and_then(Value::as_f64);
        self.paint(&row, bx, rotation).map(|scene| WidgetPainting { scene })
    }

    /// `looks.painterIn(row, field)`: how the painter draws `row` of `field`
    /// live, upright in a box: a placed widget and its field, or the ones a
    /// tool would place. `None` for a field it doesn't draw, or a mark in
    /// the box, which only its picture shows. The same painter while the row
    /// and its field are the ones it was made for (`drawings`): the
    /// annotation plugin reads another painter as another drawing, and makes
    /// the lent record again.
    pub(crate) fn painter_in(&self, row: &Rc<Value>, field: &Rc<Value>) -> Painter {
        let Some(facts) = decoded::<FieldFacts>(field) else { return Painter(None) };
        if !paints(facts.family()) || truthy(get(row, "hasMark")) {
            return Painter(None);
        }
        let mut drawings = self.drawings.0.borrow_mut();
        if let Some(kept) = drawings.get(&Rc::as_ptr(row))
            && Weak::ptr_eq(&kept.row, &Rc::downgrade(row))
            && Weak::ptr_eq(&kept.field, &Rc::downgrade(field))
        {
            return kept.painter.clone();
        }
        let me = self.weak();
        let (shown, of) = (Value::clone(row), Value::clone(field));
        let painter = Painter(Some(Rc::new(move |bx: Rect| {
            me.upgrade()
                .and_then(|core| core.paint_in(&shown, &of, bx, Some(0.0)))
                .unwrap_or_default()
        })));
        drawings.retain(|_, kept| kept.row.strong_count() > 0);
        drawings.insert(
            Rc::as_ptr(row),
            Drawing {
                row: Rc::downgrade(row),
                field: Rc::downgrade(field),
                painter: painter.clone(),
            },
        );
        painter
    }

    /// `getTextEditorLayout(widget, text)`: where a text field's editor
    /// shows `text`; `None` for a widget that isn't a text field's.
    pub fn get_text_editor_layout(
        &self,
        reference: &Value,
        text: &str,
    ) -> Option<TextEditorLayout> {
        let view = self.view();
        let number = number_of(reference);
        let row = widget_row_of(&view, number)?;
        let field = field_for_widget(&view, number)?;
        let widget: WidgetRow = decoded(row)?;
        let facts: FieldFacts = decoded(field)?;
        text_editor_layout(&widget, &facts, text)
    }

    /// `getWidgetFontCss(widget)`: a widget's font as CSS, the standard font
    /// the engine falls back to; `None` for a widget that isn't here.
    pub fn get_widget_font_css(&self, reference: &Value) -> Option<Value> {
        let view = self.view();
        let row = widget_row_of(&view, number_of(reference))?;
        let font = row.get("fontFamily").and_then(Value::as_str).unwrap_or("helvetica");
        Some(epdf_annotation_core::font_css::standard_font_css_value(font))
    }
}
