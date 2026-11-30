//! `tools/mark-place.ts`: where a mark goes in a field's box, as the engine
//! draws it: fitted whole and centred in the box's frame, and turned with
//! the frame on a turned field. A signature field takes the whole frame; an
//! image field's picture sits inside its border, as a push button's icon
//! does: the border's width in, twice that for a beveled or an inset border.
//! The armed mark's preview over a field is drawn here, so it lands where
//! the fill will.

use serde_json::{Value, json};

/// `MarkPlace`: a mark's box in a field, fitted, centred, before the
/// field's turn, and that turn.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkPlace {
    pub bx: Value,
    /// The field's turn, degrees clockwise about the middle of `box`.
    pub rot: Value,
}

/// `Math.max` and `Math.min`: NaN wins.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

fn number(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `borderInsetOf(look)`: how far in from the frame an image field's picture
/// sits: its border, doubled when shaded.
fn border_inset_of(look: &Value) -> f64 {
    let style = look.get("borderStyle").and_then(Value::as_str);
    let shaded = matches!(style, Some("beveled" | "inset"));
    let width = js_max(0.0, number(look.get("borderWidth")));
    width * if shaded { 2.0 } else { 1.0 }
}

/// `markPlaceIn(item, size)`: where a mark of `size` (width, height; only
/// the ratio counts) goes in `item`, a signature field's or an image field's
/// box; `None` for a box with no room or a mark of no size.
pub fn mark_place_in(item: &Value, size: (f64, f64)) -> Option<MarkPlace> {
    let bx = item.get("box").cloned().unwrap_or(Value::Null);
    let inset = if item.get("control").and_then(Value::as_str) == Some("image") {
        border_inset_of(item.get("look").unwrap_or(&Value::Null))
    } else {
        0.0
    };
    let (x, y) = (number(bx.get("x")) + inset, number(bx.get("y")) + inset);
    let width = number(bx.get("width")) - 2.0 * inset;
    let height = number(bx.get("height")) - 2.0 * inset;
    let (mark_width, mark_height) = size;
    if width <= 0.0 || height <= 0.0 || mark_width <= 0.0 || mark_height <= 0.0 {
        return None;
    }
    let scale = js_min(width / mark_width, height / mark_height);
    let (fitted_width, fitted_height) = (mark_width * scale, mark_height * scale);
    let n = epdf_kernel::js::number;
    Some(MarkPlace {
        bx: json!({
            "x": n(x + (width - fitted_width) / 2.0),
            "y": n(y + (height - fitted_height) / 2.0),
            "width": n(fitted_width),
            "height": n(fitted_height),
        }),
        rot: item.get("rotation").cloned().unwrap_or(Value::Null),
    })
}
