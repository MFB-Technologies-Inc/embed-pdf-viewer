//! What repeating a form field on more pages is, decided once before the
//! first write (`core/src/transfer/formRepeat.ts` and `planFormRepeat.ts`,
//! #1190).
//!
//! What a page gets follows from what the field holds. A value is one
//! answer, so each page gets one more widget of the same field. A mark is
//! made on each page, so an image field becomes a new field on each. What is
//! repeated is the field as its first page shows it: every widget it has on
//! the page of its first widget. A place is measured as its page is shown,
//! so on a page turned another way a copy stands where the reader sees the
//! original, and reads the same way.
//!
//! The form is read as `forms.list` reads it, in page space, as JSON, the
//! way [`super::plan_form::plan_form_copy`] reads it.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::bundle::PageMap;
use super::form_export::{annotation_key_of, field_matches, field_ref_key};
use super::plan_form::{
    PlannedFieldCopy, checked_field_draft, copy_name_of, field_actions_of, field_draft_of,
    field_name_taken, field_of_rows, flags_of, placement_of,
};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::changes::op::FormRepeatAs;
use crate::features::forms::snapshot::FormFieldRef;
use crate::identity::PageRef;

/// A page as a place is measured on it: its size as stored, and how it is
/// shown turned (`FormRepeatPage`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormRepeatPage {
    pub reference: PageRef,
    pub width: f64,
    pub height: f64,
    /// Degrees clockwise the page is shown turned.
    pub rotation: f64,
}

/// One widget a repeat as boxes adds to the field (`PlannedRepeatWidget`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedRepeatWidget {
    /// The widget it repeats.
    pub source: Value,
    /// Where it goes and how it looks, as `addWidget` takes it, in page
    /// space.
    pub placement: serde_json::Map<String, Value>,
    /// Its flags, as its source has them.
    pub flags: [Option<bool>; 10],
    /// A checkbox's or radio button's on-state name, its source's: widgets
    /// of one value share it to go on together.
    pub on_state: Option<String>,
}

/// `FormRepeatPlan`.
#[derive(Debug, Clone, PartialEq)]
pub struct FormRepeatPlan {
    pub as_: FormRepeatAs,
    /// The field repeated, as the form has it.
    pub field: Value,
    /// The pages that get something, in the order given.
    pub pages: Vec<PageRef>,
    /// As boxes: the new widgets, page by page, in the field's order.
    pub widgets: Vec<PlannedRepeatWidget>,
    /// As boxes: a radio group is told to switch its buttons of one value
    /// together.
    pub unison: bool,
    /// As boxes: the field's dictionary is its widget's too, and the first
    /// new widget splits them.
    pub splits: bool,
    /// As fields: the new fields, page by page.
    pub creates: Vec<PlannedFieldCopy>,
    /// As fields: the calculation order among the creates, by their place
    /// in `creates`.
    pub calculation_order: Vec<usize>,
    /// What is left out, each thing once.
    pub dropped: Vec<Value>,
    /// How many object numbers the repeat takes.
    pub needs: usize,
}

/// How much a repeat may make (`FormRepeatLimits`): as many pages as a
/// bundle has, and as many new widgets and fields as it has items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormRepeatLimits {
    pub pages: u64,
    pub items: u64,
}

/// What [`plan_form_repeats`] reads.
pub struct FormRepeatInput<'a> {
    /// The form's fields, widget rows and calculation order, in page space.
    pub form: &'a Value,
    pub field: &'a FormFieldRef,
    pub pages: &'a [FormRepeatPage],
    /// A page by its ref, for the page the field is repeated from.
    pub page_of: &'a mut dyn FnMut(PageRef) -> Option<FormRepeatPage>,
    pub as_: Option<FormRepeatAs>,
    pub may_script: bool,
    pub limits: Option<FormRepeatLimits>,
}

fn list<'v>(form: &'v Value, key: &str) -> &'v [Value] {
    form[key].as_array().map_or(&[], Vec::as_slice)
}

/// The field as its first page shows it: its widgets on the page of its
/// first one, in its order (`templateOf`).
fn template_of<'v>(form: &'v Value, field: &Value) -> Vec<&'v Value> {
    let rows = list(form, "widgets");
    let found: Vec<&Value> = field["widgets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|widget| annotation_key_of(widget.get("ref")?))
        .filter_map(|key| {
            rows.iter().rev().find(|row| annotation_key_of(&row["ref"]).as_deref() == Some(&key))
        })
        .collect();
    let Some(first) = found.first() else { return Vec::new() };
    let home = first["page"]["objectNumber"].clone();
    found.into_iter().filter(|row| row["page"]["objectNumber"] == home).collect()
}

/// What a page gets when a repeat isn't told (`formRepeatDefaultOf`): a
/// field per page for an image field, whose mark is made on each page, and
/// one more widget of the field for every other kind, whose value is one
/// answer.
pub fn form_repeat_default_of(field: &Value) -> FormRepeatAs {
    if field["kind"] == "pushbutton" && field["takesImage"] == true {
        FormRepeatAs::Fields
    } else {
        FormRepeatAs::Boxes
    }
}

/// Why a field can't be repeated (`formRepeatRefusalOf`), or `None` when it
/// can.
pub fn form_repeat_refusal_of(form: &Value, field: &Value) -> Option<&'static str> {
    match field["kind"].as_str() {
        Some("signature") => Some("a signature field shows in one place: a signer signs once"),
        Some("unknown") => Some("a field of a kind the engine does not model"),
        _ if template_of(form, field).is_empty() => Some("the field shows on no page"),
        _ => None,
    }
}

fn quarter_turn(degrees: f64) -> f64 {
    ((degrees % 360.0) + 360.0) % 360.0
}

/// A page-space box, `{ x, y, width, height }` from the top-left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PageBox {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// A rect on `page` as stored, to where it shows once the page is turned as
/// it is shown (`shownOn`).
fn shown_on(page: &FormRepeatPage, rect: PageBox) -> PageBox {
    let PageBox { x, y, width, height } = rect;
    let (pw, ph) = (page.width, page.height);
    match quarter_turn(page.rotation) as i64 {
        90 => PageBox { x: ph - y - height, y: x, width: height, height: width },
        180 => PageBox { x: pw - x - width, y: ph - y - height, width, height },
        270 => PageBox { x: y, y: pw - x - width, width: height, height: width },
        _ => rect,
    }
}

/// A rect as `page` shows it, to where it is on the page as stored
/// (`storedOn`).
fn stored_on(page: &FormRepeatPage, rect: PageBox) -> PageBox {
    let PageBox { x, y, width, height } = rect;
    let (pw, ph) = (page.width, page.height);
    match quarter_turn(page.rotation) as i64 {
        90 => PageBox { x: y, y: ph - x - width, width: height, height: width },
        180 => PageBox { x: pw - x - width, y: ph - y - height, width, height },
        270 => PageBox { x: pw - y - height, y: x, width: height, height: width },
        _ => rect,
    }
}

/// Where a widget that stands at `rect`, turned `rotation`, on `from`
/// stands on `to` (`formRepeatPlaceOf`): the same place from the top-left
/// corner of the page as it is shown, read the same way. Two pages of one
/// size shown the same way give the same rect and turn, exactly. A place
/// past the edge of a smaller page is moved in to stand on it, and cut to
/// the page where it is larger than it.
fn form_repeat_place_of(
    rect: PageBox,
    rotation: f64,
    from: &FormRepeatPage,
    to: &FormRepeatPage,
) -> (PageBox, f64) {
    let same_frame = quarter_turn(from.rotation) == quarter_turn(to.rotation)
        && from.width == to.width
        && from.height == to.height;
    let rect = if same_frame { rect } else { stored_on(to, shown_on(from, rect)) };
    let width = rect.width.min(to.width);
    let height = rect.height.min(to.height);
    (
        PageBox {
            // Moved the least it takes to stand on the page.
            x: rect.x.max(0.0).min((to.width - width).max(0.0)),
            y: rect.y.max(0.0).min((to.height - height).max(0.0)),
            width,
            height,
        },
        quarter_turn(rotation + from.rotation - to.rotation),
    )
}

/// Whether the field's dictionary is its only widget's too, which adding a
/// widget splits (`isMerged`).
fn is_merged(field: &Value) -> bool {
    field["ref"]["kind"] == "objectNumber"
        && field["widgets"].as_array().into_iter().flatten().any(|widget| {
            widget["objectNumber"].as_f64().is_some()
                && widget["objectNumber"].as_f64() == field["ref"]["objectNumber"].as_f64()
        })
}

/// `PayloadTooLarge` when `value` is past the limit named `limit`, as a
/// bundle past it is refused (`assertWithin`).
fn assert_within(
    limits: Option<FormRepeatLimits>,
    limit: &str,
    value: u64,
) -> Result<(), EngineError> {
    let Some(limits) = limits else { return Ok(()) };
    let max = if limit == "pages" { limits.pages } else { limits.items };
    if value <= max {
        return Ok(());
    }
    Err(EngineError::with_message(
        EngineErrorCode::PayloadTooLarge,
        format!("repeat: past the {limit} limit: {value} > {max}"),
    )
    .with_details(json!({ "limit": limit, "max": max, "value": value })))
}

/// What a repeat would reach (`FormRepeatScope`).
struct Scope<'v> {
    as_: FormRepeatAs,
    field: &'v Value,
    template: Vec<&'v Value>,
    from: FormRepeatPage,
    targets: Vec<FormRepeatPage>,
}

/// `formRepeatScopeOf`: the refusals and the limits, and the pages that get
/// something, counted without building any of it.
fn scope_of<'v>(input: &mut FormRepeatInput<'v>) -> Result<Scope<'v>, EngineError> {
    let form = input.form;
    let field = list(form, "fields")
        .iter()
        .find(|candidate| field_matches(candidate, input.field))
        .ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::NotFound,
                format!("repeat: no form field {}", field_ref_key(input.field)),
            )
        })?;
    let as_ = input.as_.unwrap_or_else(|| form_repeat_default_of(field));
    if let Some(refusal) = form_repeat_refusal_of(form, field) {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("repeat: {refusal}"),
        )
        .with_details(json!({ "field": "field" })));
    }
    let template = template_of(form, field);
    let home: PageRef = serde_json::from_value(template[0]["page"].clone()).map_err(|e| {
        EngineError::with_message(EngineErrorCode::Unknown, format!("a widget row's page: {e}"))
    })?;
    let from = (input.page_of)(home).ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::NotFound,
            format!("repeat: no page {}", home.object_number().get()),
        )
    })?;
    // As boxes a page the field shows on has it already; as fields only its
    // own page does.
    let mut shown: HashSet<u64> = match as_ {
        FormRepeatAs::Boxes => field["widgets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|widget| widget["page"]["objectNumber"].as_u64())
            .collect(),
        FormRepeatAs::Fields => HashSet::from([u64::from(home.object_number().get())]),
    };
    let mut targets = Vec::new();
    for page in input.pages {
        if shown.insert(u64::from(page.reference.object_number().get())) {
            targets.push(*page);
        }
    }
    let per_page = match as_ {
        FormRepeatAs::Boxes => template.len(),
        FormRepeatAs::Fields => 1 + template.len(),
    };
    assert_within(input.limits, "pages", targets.len() as u64)?;
    assert_within(input.limits, "items", (targets.len() * per_page) as u64)?;
    Ok(Scope { as_, field, template, from, targets })
}

/// What repeating `field`, a field of `form` (in page space), on `pages`
/// makes: each page once, in the order given (`planFormRepeats`, then
/// `planFormRepeat`'s check of each create).
///
/// As boxes, a page the field already shows on is left as it is, so
/// repeating again reaches only the pages that are new. Each new widget has
/// the look, the flags, the actions and, for a checkbox or a radio button,
/// the value of the one it repeats; a radio group is told to switch its
/// buttons of one value together (`radiosInUnison`). As fields, each page
/// but the field's own gets a new field with those widgets, as a copy makes
/// one: the field's settings and scripts under the next free name, and no
/// value.
///
/// Each script, submit or link is left out when `may_script` is false, and
/// so is each action a write can't make; `dropped` lists each once.
/// `NotFound` for a field the form doesn't have, or a page `page_of`
/// doesn't; `InvalidArg` for a field that can't be repeated, or a new field
/// not valid for its kind; `PayloadTooLarge` past `limits`.
pub fn plan_form_repeat(mut input: FormRepeatInput<'_>) -> Result<FormRepeatPlan, EngineError> {
    let may_script = input.may_script;
    let form = input.form;
    let Scope { as_, field, template, from, targets } = scope_of(&mut input)?;
    let mut plan = FormRepeatPlan {
        as_,
        field: field.clone(),
        pages: targets.iter().map(|page| page.reference).collect(),
        widgets: Vec::new(),
        unison: false,
        splits: false,
        creates: Vec::new(),
        calculation_order: Vec::new(),
        dropped: Vec::new(),
        needs: 0,
    };
    if targets.is_empty() {
        return Ok(plan);
    }

    let mut dropped = Vec::new();
    // Each widget's look, read once: every page gets the same.
    let source = match as_ {
        FormRepeatAs::Fields => field_of_rows(field, &template),
        FormRepeatAs::Boxes => field.clone(),
    };
    let identity = PageMap::identity();
    let looks: Vec<(&Value, serde_json::Map<String, Value>, PageBox, f64)> = template
        .iter()
        .map(|row| {
            let mut look = match placement_of(&source, row, &identity, may_script, &mut dropped) {
                Value::Object(look) => look,
                _ => serde_json::Map::new(),
            };
            for key in ["rect", "box", "rotation"] {
                look.remove(key);
            }
            let rect = &row["rect"];
            let place = PageBox {
                x: rect["x"].as_f64().unwrap_or(0.0),
                y: rect["y"].as_f64().unwrap_or(0.0),
                width: rect["width"].as_f64().unwrap_or(0.0),
                height: rect["height"].as_f64().unwrap_or(0.0),
            };
            (*row, look, place, row["rotation"].as_f64().unwrap_or(0.0))
        })
        .collect();
    let placements_on = |page: &FormRepeatPage| -> Vec<serde_json::Map<String, Value>> {
        looks
            .iter()
            .map(|(_, look, place, rotation)| {
                let (rect, rotation) = form_repeat_place_of(*place, *rotation, &from, page);
                let mut placement = look.clone();
                placement.insert("page".into(), json!(page.reference));
                placement.insert(
                    "rect".into(),
                    json!({ "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height }),
                );
                if rotation != 0.0 {
                    placement.insert("rotation".into(), json!(rotation));
                }
                placement
            })
            .collect()
    };

    if as_ == FormRepeatAs::Boxes {
        let toggle = matches!(field["kind"].as_str(), Some("checkbox" | "radio"));
        let on_state_of = |source: &Value| -> Option<String> {
            if !toggle {
                return None;
            }
            let key = annotation_key_of(source)?;
            field["widgets"]
                .as_array()?
                .iter()
                .rev()
                .find(|widget| {
                    widget.get("ref").and_then(annotation_key_of).as_deref() == Some(&key)
                })
                .and_then(|widget| widget["onState"].as_str())
                .filter(|state| !state.is_empty())
                .map(str::to_owned)
        };
        for page in &targets {
            for (at, placement) in placements_on(page).into_iter().enumerate() {
                let row = looks[at].0;
                plan.widgets.push(PlannedRepeatWidget {
                    source: row["ref"].clone(),
                    placement,
                    flags: flags_of(row),
                    on_state: on_state_of(&row["ref"]),
                });
            }
        }
        plan.unison = field["kind"] == "radio" && field["radiosInUnison"] != true;
        plan.splits = is_merged(field);
        plan.needs = plan.widgets.len() + usize::from(plan.splits);
        plan.dropped = dropped;
        return Ok(plan);
    }

    let mut names: HashSet<String> = list(form, "fields")
        .iter()
        .filter_map(|candidate| candidate["name"].as_str().map(str::to_owned))
        .collect();
    let actions = field_actions_of(&source, may_script, &mut dropped);
    let flags: Vec<[Option<bool>; 10]> = looks.iter().map(|(row, ..)| flags_of(row)).collect();
    let copied: Vec<Value> = looks.iter().map(|(row, ..)| row["ref"].clone()).collect();
    // Each name is the next free one after the last, which is the next free
    // one after the field's.
    let mut name = source["name"].as_str().unwrap_or_default().to_owned();
    for page in &targets {
        name = copy_name_of(&name, |candidate| field_name_taken(&names, candidate));
        names.insert(name.clone());
        let widgets = placements_on(page).into_iter().map(Value::Object).collect();
        let draft = field_draft_of(&source, &name, actions.clone(), widgets, "repeat: the field")?;
        plan.creates.push(PlannedFieldCopy {
            source: 0,
            draft,
            flags: flags.clone(),
            value: None,
            widgets: copied.clone(),
        });
    }
    let calculates = list(form, "calculationOrder").iter().any(|reference| {
        serde_json::from_value::<FormFieldRef>(reference.clone())
            .is_ok_and(|reference| field_matches(field, &reference))
    });
    if calculates {
        plan.calculation_order = plan
            .creates
            .iter()
            .enumerate()
            .filter(|(_, create)| {
                create.draft.get("actions").is_some_and(|a| a.get("calculate").is_some())
            })
            .map(|(at, _)| at)
            .collect();
    }
    plan.needs = plan.creates.len() * (1 + template.len());
    plan.dropped = dropped;
    // Each new field checked against the create schema, as a copy's are.
    for create in &plan.creates {
        checked_field_draft(&create.draft, "repeat: the field", None)?;
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    //! `core/test/transfer/formRepeat.test.ts`, the places.

    use super::*;
    use crate::identity::PageObjectNumber;

    fn page(object_number: u32, width: f64, height: f64, rotation: f64) -> FormRepeatPage {
        FormRepeatPage {
            reference: PageRef::new(PageObjectNumber::new(object_number).unwrap()),
            width,
            height,
            rotation,
        }
    }

    #[test]
    fn a_place_on_a_page_turned_a_quarter_stands_where_the_reader_sees_it() {
        let from = page(3, 300.0, 300.0, 0.0);
        let to = page(5, 300.0, 300.0, 90.0);
        let (rect, rotation) = form_repeat_place_of(
            PageBox { x: 40.0, y: 60.0, width: 100.0, height: 20.0 },
            0.0,
            &from,
            &to,
        );
        assert_eq!(rect, PageBox { x: 60.0, y: 160.0, width: 20.0, height: 100.0 });
        assert_eq!(rotation, 270.0);
    }

    #[test]
    fn a_place_past_the_edge_of_a_smaller_page_is_moved_in() {
        let from = page(3, 300.0, 300.0, 0.0);
        let to = page(6, 200.0, 150.0, 0.0);
        let (rect, _) = form_repeat_place_of(
            PageBox { x: 190.0, y: 270.0, width: 100.0, height: 20.0 },
            0.0,
            &from,
            &to,
        );
        assert_eq!(rect, PageBox { x: 100.0, y: 130.0, width: 100.0, height: 20.0 });
    }
}
