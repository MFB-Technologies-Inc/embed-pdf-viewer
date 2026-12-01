//! Text the predictor reads and writes: font faces (`annotation/fontFaces.ts`),
//! the rich text DTO helpers (`dto/RichText.ts`), a note's standard review
//! states (`annotation/comments.ts`) and a link's action tree
//! (`dto/PdfLinkTarget.ts`).

use serde_json::Value;

use super::facts::STANDARD_FONTS;
use crate::json::{self, Object, num};

/// A standard font's face (`STANDARD_FACES`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandardFace {
    pub family: &'static str,
    pub weight: f64,
    pub italic: bool,
}

/// `STANDARD_FACES[name]`.
pub fn standard_face(name: &str) -> Option<StandardFace> {
    let (family, weight, italic) = match name {
        "courier" => ("Courier", 400.0, false),
        "courier-bold" => ("Courier", 700.0, false),
        "courier-bold-oblique" => ("Courier", 700.0, true),
        "courier-oblique" => ("Courier", 400.0, true),
        "helvetica" => ("Helvetica", 400.0, false),
        "helvetica-bold" => ("Helvetica", 700.0, false),
        "helvetica-bold-oblique" => ("Helvetica", 700.0, true),
        "helvetica-oblique" => ("Helvetica", 400.0, true),
        "times-roman" => ("Times", 400.0, false),
        "times-bold" => ("Times", 700.0, false),
        "times-bold-italic" => ("Times", 700.0, true),
        "times-italic" => ("Times", 400.0, true),
        "symbol" => ("Symbol", 400.0, false),
        "zapf-dingbats" => ("ZapfDingbats", 400.0, false),
        _ => return None,
    };
    Some(StandardFace { family, weight, italic })
}

/// `isStandardFontName(font)`.
pub fn is_standard_font_name(font: &str) -> bool {
    STANDARD_FONTS.contains(&font)
}

/// The face a font name asks for (`FaceRequest`).
#[derive(Clone, Debug, PartialEq)]
pub struct FaceRequest {
    pub family: String,
    pub weight: Option<f64>,
    pub italic: Option<bool>,
}

/// A registered font's identity, as `engine.fonts` describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct FontIdentity {
    pub family_name: String,
    pub weight: f64,
    pub italic: bool,
}

/// Looks up a registered font by its key (`DescribeFont`).
pub type DescribeFont<'a> = &'a dyn Fn(&str) -> Option<FontIdentity>;

/// `faceForFreeTextFont(font, describe)`.
pub fn face_for_free_text_font(font: &str, describe: Option<DescribeFont>) -> FaceRequest {
    if let Some(face) = standard_face(font) {
        return FaceRequest {
            family: face.family.into(),
            weight: Some(face.weight),
            italic: Some(face.italic),
        };
    }
    if let Some(registered) = describe.and_then(|d| d(font)) {
        return FaceRequest {
            family: registered.family_name,
            weight: Some(registered.weight),
            italic: Some(registered.italic),
        };
    }
    FaceRequest { family: font.into(), weight: None, italic: None }
}

/// `DEFAULT_RICH_TEXT_BODY`.
pub fn default_rich_text_body() -> Object {
    json::object([
        ("family", Value::String("Helvetica".into())),
        ("weight", num(400.0)),
        ("italic", Value::Bool(false)),
        ("size", num(12.0)),
        ("color", Value::String("#000000".into())),
        ("decoration", Value::Array(Vec::new())),
        ("script", Value::String("normal".into())),
        ("letterSpacing", num(0.0)),
        ("horizontalScale", num(1.0)),
        ("align", Value::String("left".into())),
        ("dir", Value::String("ltr".into())),
    ])
}

/// `richTextPlainText(doc)`: runs joined, paragraphs joined by `\n`, every
/// line break spelled `\n`.
pub fn rich_text_plain_text(paragraphs: &[Value]) -> String {
    let joined = paragraphs
        .iter()
        .map(|p| {
            p.get("runs")
                .and_then(Value::as_array)
                .map(|runs| {
                    runs.iter()
                        .map(|r| r.get("text").and_then(Value::as_str).unwrap_or(""))
                        .collect::<String>()
                })
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("\n");
    to_line_breaks(&joined, "\n")
}

/// `toLineBreaks(text, lineBreak)`: every line break (`\r\n`, `\r` or `\n`)
/// spelled `line_break`.
pub fn to_line_breaks(text: &str, line_break: &str) -> String {
    split_lines(text).join(line_break)
}

/// `text.split(/\r\n|\r|\n/)`.
pub fn split_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' => {
                out.push(&text[start..i]);
                i += if bytes.get(i + 1) == Some(&b'\n') { 2 } else { 1 };
                start = i;
            }
            b'\n' => {
                out.push(&text[start..i]);
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    out.push(&text[start..]);
    out
}

/// `richTextParagraphsFromPlainText(text)`: one paragraph per line, one run each.
pub fn rich_text_paragraphs_from_plain_text(text: &str) -> Vec<Value> {
    split_lines(text)
        .into_iter()
        .map(|line| {
            let run = json::object([("text", Value::String(line.into()))]);
            Value::Object(json::object([("runs", Value::Array(vec![Value::Object(run)]))]))
        })
        .collect()
}

/// `standardStateModelOf(state)`.
pub fn standard_state_model_of(state: &str) -> Option<&'static str> {
    match state {
        "accepted" | "rejected" | "cancelled" | "completed" | "none" => Some("review"),
        "marked" | "unmarked" => Some("marked"),
        _ => None,
    }
}

/// `actionTreeOf(target)`: a writable link target as the `/A` tree a read
/// gives, through `actionReadOf` (`PdfAction.ts`): the node's own members, then
/// the `subtype` the engine writes and `next`.
pub fn action_tree_of(target: &Object) -> Value {
    let kind = json::get_str(target, "kind").unwrap_or("");
    let root = match kind {
        "uri" => json::object([
            ("type", Value::String("uri".into())),
            ("uri", target.get("uri").cloned().unwrap_or(Value::Null)),
            ("isMap", Value::Bool(false)),
            ("subtype", Value::String("URI".into())),
            ("next", Value::Array(Vec::new())),
        ]),
        "goto" => json::object([
            ("type", Value::String("goto".into())),
            ("destination", target.get("destination").cloned().unwrap_or(Value::Null)),
            ("subtype", Value::String("GoTo".into())),
            ("next", Value::Array(Vec::new())),
        ]),
        _ => json::object([
            ("type", Value::String("named".into())),
            ("name", target.get("name").cloned().unwrap_or(Value::Null)),
            ("subtype", Value::String("Named".into())),
            ("next", Value::Array(Vec::new())),
        ]),
    };
    Value::Object(json::object([
        ("root", Value::Object(root)),
        ("incomplete", Value::Bool(false)),
        ("warnings", Value::Array(Vec::new())),
    ]))
}

/// `WIDGET_ACTION_EVENTS`: every event a widget's actions run on.
const WIDGET_ACTION_EVENTS: [&str; 11] = [
    "activate",
    "cursorEnter",
    "cursorExit",
    "mouseDown",
    "mouseUp",
    "focus",
    "blur",
    "pageOpen",
    "pageClose",
    "pageVisible",
    "pageInvisible",
];

/// `nodeReadOf(action)`: a written action as a read gives it. A submit's
/// URL, fields and flags go into its `payload`, every flag the write left
/// out at its default (`decodeSubmitFormFlags(encodeSubmitFormFlags(action))`),
/// as `epdf-engine`'s `features/actions/write.rs` `node_read_of` reads it.
pub fn node_read_of(action: &Value) -> Value {
    let kind = action.get("type").and_then(Value::as_str).unwrap_or("");
    let subtype = match kind {
        "javascript" => "JavaScript",
        "goto" => "GoTo",
        "uri" => "URI",
        "named" => "Named",
        "hide" => "Hide",
        "reset-form" => "ResetForm",
        "submit-form" => "SubmitForm",
        _ => "",
    };
    let member = |key: &str| action.get(key).cloned().unwrap_or(Value::Null);
    let mut node = serde_json::Map::new();
    node.insert("type".into(), serde_json::json!(kind));
    match kind {
        "javascript" => {
            node.insert("script".into(), member("script"));
        }
        "goto" => {
            node.insert("destination".into(), member("destination"));
        }
        "uri" => {
            node.insert("uri".into(), member("uri"));
            node.insert("isMap".into(), serde_json::json!(false));
        }
        "named" => {
            node.insert("name".into(), member("name"));
        }
        "hide" => {
            node.insert("targets".into(), member("targets"));
            node.insert("hide".into(), member("hide"));
        }
        "reset-form" => {
            node.insert("fields".into(), member("fields"));
            node.insert("exclude".into(), member("exclude"));
        }
        "submit-form" => {
            let mut payload = serde_json::Map::new();
            payload.insert("url".into(), member("url"));
            payload.insert("fields".into(), member("fields"));
            payload.extend(submit_flags_read_of(action));
            node.insert("payload".into(), Value::Object(payload));
        }
        _ => {
            for (key, value) in action.as_object().into_iter().flatten() {
                if key != "type" && key != "next" {
                    node.insert(key.clone(), value.clone());
                }
            }
        }
    }
    node.insert("subtype".into(), serde_json::json!(subtype));
    node.insert(
        "next".into(),
        Value::Array(
            action
                .get("next")
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(node_read_of)
                .collect(),
        ),
    );
    Value::Object(node)
}

/// `decodeSubmitFormFlags(encodeSubmitFormFlags(flags))`: a write's named
/// flags as a read gives them back. A flag the write left out (or set to a
/// falsy value) is off, a format other than `html`, `xfdf` or `pdf` is
/// `fdf`, and `get` holds only for `html` and `pdf`.
fn submit_flags_read_of(flags: &Value) -> serde_json::Map<String, Value> {
    let on = |key: &str| json::truthy(flags.get(key));
    let format = flags
        .get("format")
        .and_then(Value::as_str)
        .filter(|f| matches!(*f, "pdf" | "xfdf" | "html"))
        .unwrap_or("fdf");
    let get = flags.get("method").and_then(Value::as_str) == Some("get")
        && matches!(format, "html" | "pdf");
    json::object([
        ("exclude", Value::Bool(on("exclude"))),
        ("includeNoValueFields", Value::Bool(on("includeNoValueFields"))),
        ("format", Value::String(format.into())),
        ("method", Value::String(if get { "get" } else { "post" }.into())),
        ("submitCoordinates", Value::Bool(on("submitCoordinates"))),
        ("includeAppendSaves", Value::Bool(on("includeAppendSaves"))),
        ("includeAnnotations", Value::Bool(on("includeAnnotations"))),
        ("canonicalFormat", Value::Bool(on("canonicalFormat"))),
        ("exclNonUserAnnots", Value::Bool(on("exclNonUserAnnots"))),
        ("exclFKey", Value::Bool(on("exclFKey"))),
        ("embedForm", Value::Bool(on("embedForm"))),
    ])
}

/// `widgetActionsAfter(current, patch)`: a widget's actions after a write of
/// `patch`, as a read gives them. An action sets its event's tree, `null`
/// removes it, an event left out keeps what the widget has, a read's own
/// tree is never written; `null` when no event is left.
pub fn widget_actions_after(current: Option<&Value>, patch: &Value) -> Value {
    if patch.is_null() {
        return Value::Null;
    }
    let mut after = current.and_then(Value::as_object).cloned().unwrap_or_default();
    let mut changed = false;
    for event in WIDGET_ACTION_EVENTS {
        let Some(written) = patch.get(event).filter(|w| !json::undefined(Some(w))) else {
            continue;
        };
        if written.is_null() {
            if after.shift_remove(event).is_some() {
                changed = true;
            }
        } else if written.get("root").is_none() {
            after.insert(
                event.into(),
                serde_json::json!({ "root": node_read_of(written), "incomplete": false, "warnings": [] }),
            );
            changed = true;
        }
    }
    let result = if changed {
        after
    } else {
        current.and_then(Value::as_object).cloned().unwrap_or_default()
    };
    if result.is_empty() { Value::Null } else { Value::Object(result) }
}
