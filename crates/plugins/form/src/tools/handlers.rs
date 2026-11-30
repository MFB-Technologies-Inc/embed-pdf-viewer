//! `tools/handlers.ts`: draw-to-place. Drag a box or just click; the commit
//! creates the field and its widget through `form.create()`, styled from
//! the tool's live defaults. Where the field goes is the annotation core's
//! `gesturePlacement`: the dragged box once the gesture is a drag, else the
//! tool's `clickCreate` box. What follows is the annotation plugin's
//! `afterCreate` setting: select the new widget, and keep the tool or go
//! back to design's resting tool.
//!
//! The palette's early return is kept as the TypeScript has it: with no
//! annotation plugin, a field the view already shows ends the placement
//! before `created` is awaited, so an engine refusal of that create reaches
//! no console line (the TypeScript raises an unhandled rejection; Rust has
//! no such channel, and the refusal goes unobserved). That edge is the Task
//! 14 decision; `tests/behavior.rs` pins all three paths.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use epdf_annotation_core::placement::{
    GestureForm, PlacementFrame, gesture_placement, placed_box_fields,
};
use epdf_annotation_core::record::widget_appearance_of;
use epdf_annotation_core::rect::standing_rect;
use epdf_annotation_core::types::{ClickCreate, ClickPolicy, Placement};
use epdf_geometry::{Point, Rect};
use epdf_kernel::geometry::PageRef;
use epdf_kernel::rt::Promise;
use epdf_plugin_annotation::AnnotationCapability;
use epdf_plugin_interaction::{
    InteractionCapability, InteractionHandler, PointerSample, Tool, sample_point_on,
};
use serde_json::{Map, Value, json};

use crate::controller::Core;
use crate::model::Box;
use crate::tools::definitions::{FormToolDefinition, FormTools};
use crate::value::{get, items};

/// `nextFieldName(kind, taken)`: `text_1`, `text_2`, ..., the first one
/// the form doesn't have.
pub fn next_field_name(kind: &str, taken: &std::collections::HashSet<String>) -> String {
    let mut count = 1;
    while taken.contains(&format!("{kind}_{count}")) {
        count += 1;
    }
    format!("{kind}_{count}")
}

/// `clampToPage(box, page)`: the part of a box on the page; `None` when too
/// little of it is.
pub fn clamp_to_page(bx: Box, page: Box) -> Option<Box> {
    use epdf_geometry::js::{max, min};
    let x = max(page.x, min(bx.x, page.width));
    let y = max(page.y, min(bx.y, page.height));
    let clamped = Box {
        x,
        y,
        width: max(0.0, min(bx.x + bx.width, page.width) - x),
        height: max(0.0, min(bx.y + bx.height, page.height) - y),
    };
    (clamped.width >= 1.0 && clamped.height >= 1.0).then_some(clamped)
}

/// `placedOnPage(placement, page)`: a placed field's frame and turn, as its
/// widget's placement states them (`placedBoxFields`), kept on the page: the
/// rect the turned frame stands in is cut to the page (`clampToPage`), and
/// the frame follows it. `None` when too little of it is on the page.
pub fn placed_on_page(rect: Box, rot: f64, page: Box) -> Option<(Box, Option<f64>)> {
    // `placedBoxFields`: the box, and the turn, `None` upright.
    let (bx, rotation) = placed_box_fields(
        Rect { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        rot,
    );
    let rect = Box { x: bx.x, y: bx.y, width: bx.width, height: bx.height };
    let turn = rotation.unwrap_or(0.0);
    let standing = |b: Box, deg: f64| {
        let r = standing_rect(Rect { x: b.x, y: b.y, width: b.width, height: b.height }, deg);
        Box { x: r.x, y: r.y, width: r.width, height: r.height }
    };
    let stands = clamp_to_page(standing(rect, turn), page)?;
    // The frame that stands there: the same step back, its sides swapped at
    // a quarter turn.
    Some((standing(stands, turn), (turn != 0.0).then_some(turn)))
}

/// `toolLookOf(tool, annotation)`: how a field placed with `tool` looks:
/// the tool's live defaults when the annotation plugin holds them (the user
/// may have restyled the tool), else the tool table's. The place handler
/// and the tool's ghost both read it.
pub fn tool_look_of(
    tool: &FormToolDefinition,
    annotation: Option<&AnnotationCapability>,
) -> Map<String, Value> {
    let defaults = match annotation {
        Some(annotation) => annotation.tools_get_defaults(&tool.id),
        None => tool.defaults.clone(),
    };
    widget_appearance_of(defaults.as_object().unwrap_or(&Map::new()))
}

/// `toolDraft(tool, name, widget, assignment)`: the field a palette tool
/// places: one widget at `widget`, named like `text_1`, for `assignment`,
/// who the palette places for (the form's design assignment): a group's or
/// anyone's, said as it is, but never anyone's for a field that can't be
/// one. Nobody's names none. What the tool gives its fields (`tool.field`)
/// goes over what its kind starts with.
pub fn tool_draft(
    tool: &FormToolDefinition,
    name: &str,
    widget: Value,
    assignment: &Value,
) -> Value {
    let mut draft = kind_draft(tool, name, widget);
    if let (Some(object), Some(field)) =
        (draft.as_object_mut(), tool.field.as_ref().and_then(Value::as_object))
    {
        for (key, value) in field {
            object.insert(key.clone(), value.clone());
        }
    }
    match assignment.get("kind").and_then(Value::as_str) {
        Some("unassigned") | None => draft,
        Some("anyone") if !places_for_anyone(tool) => draft,
        _ => {
            if let Some(object) = draft.as_object_mut() {
                object.insert("assignment".into(), assignment.clone());
            }
            draft
        }
    }
}

/// `placesForAnyone(tool)`: whether a tool's field may be one anyone fills
/// in: any but a signature field and the day of signing.
pub fn places_for_anyone(tool: &FormToolDefinition) -> bool {
    crate::model::takes_anyone(&tool.field_kind, tool.purpose())
}

/// `kindDraft(tool, name, widget)`: [`tool_draft`]'s field, as the tool's
/// kind starts one.
fn kind_draft(tool: &FormToolDefinition, name: &str, widget: Value) -> Value {
    let with = |key: &'static str, value: Value| crate::value::spread(&widget, [(key, value)]);
    match tool.field_kind.as_str() {
        "radio" => json!({
            "kind": "radio", "name": name, "widgets": [with("exportValue", json!("Choice1"))],
        }),
        "combobox" | "listbox" => json!({
            "kind": tool.field_kind, "name": name, "widgets": [widget],
            "options": [
                { "label": "Option 1", "value": "Option 1" },
                { "label": "Option 2", "value": "Option 2" },
            ],
        }),
        "pushbutton" => {
            // A caption says what a press does. An image field's press takes a
            // picture, and a box that shows its image alone would show no
            // caption: neither gets one.
            let takes_image = tool
                .field
                .as_ref()
                .and_then(|f| f.get("takesImage"))
                .is_some_and(|t| *t == Value::Bool(true));
            let captioned =
                !takes_image && widget.get("layout").and_then(Value::as_str) != Some("image");
            let widget = if captioned { with("caption", json!("Button")) } else { widget.clone() };
            json!({ "kind": "pushbutton", "name": name, "widgets": [widget] })
        }
        kind => json!({ "kind": kind, "name": name, "widgets": [widget] }),
    }
}

struct Gesture {
    page: PageRef,
    start: Point,
    last: Point,
    display_rotation: Option<f64>,
}

/// The `form-place` handler.
pub struct PlaceHandler {
    form: Weak<Core>,
    interaction: InteractionCapability,
    annotation: Option<AnnotationCapability>,
    /// The field tools: the built-in ones unless the document's are given.
    tools: Rc<FormTools>,
    origin: RefCell<Option<Gesture>>,
}

impl PlaceHandler {
    /// `placingTool()`: the active tool, when it is a field tool and the user
    /// may design the form. While fields are placed for anyone, the tools
    /// whose field can't be anyone's are off.
    fn placing_tool(&self) -> Option<FormToolDefinition> {
        let tool = self.tools.get(&self.interaction.get_active_tool_id())?;
        let form = self.form.upgrade()?;
        if !form.can_design() {
            return None;
        }
        let anyone =
            form.get_design_assignment().get("kind").and_then(Value::as_str) == Some("anyone");
        (!(anyone && !places_for_anyone(tool))).then(|| tool.clone())
    }

    fn end_gesture(&self) {
        *self.origin.borrow_mut() = None;
        if let Some(annotation) = &self.annotation {
            annotation.clear_placement_preview();
            annotation.clear_ghost();
        }
    }
}

/// `place(tool, page, placement)`: the placed box (`rect`) and its turn
/// (`rot`).
fn place(
    form: Rc<Core>,
    interaction: InteractionCapability,
    annotation: Option<AnnotationCapability>,
    tool: FormToolDefinition,
    page: PageRef,
    (bx, rot): (Box, f64),
) -> Promise<()> {
    Promise::spawn(async move {
        let page_json = page.to_json();
        let Some((frame, turn)) =
            form.get_page_box(&page_json).and_then(|page_box| placed_on_page(bx, rot, page_box))
        else {
            return Ok(());
        };
        let look = tool_look_of(&tool, annotation.as_ref());
        let taken =
            form.list(None).iter().map(|f| crate::value::string_of(get(f, "name"))).collect();
        let name = next_field_name(&tool.field_kind, &taken);
        let mut widget = Map::new();
        widget.insert("page".into(), page_json.clone());
        widget.insert("box".into(), frame.to_json());
        if let Some(turn) = turn {
            widget.insert("rotation".into(), crate::value::number(turn));
        }
        widget.extend(look);
        // The new field shows at once when the document holds the numbers
        // it takes: then it is selected in the same frame.
        let assignment = form.get_design_assignment();
        let created =
            form.create(tool_draft(&tool, &name, Value::Object(widget), &assignment), None);
        let field = match form.get(&json!({ "kind": "fqn", "name": name })) {
            Some(field) => field,
            None => Rc::new(get(&created.clone().await?, "field").cloned().unwrap_or(Value::Null)),
        };
        // Skip the follow-up when the tool changed meanwhile.
        let Some(annotation) = annotation else { return Ok(()) };
        if interaction.get_active_tool_id() != tool.id {
            return Ok(());
        }
        let settings = annotation.get_settings();
        let policy = settings.get("afterCreate").cloned().unwrap_or(Value::Null);
        let widget = items(&field, "widgets").iter().find(|w| {
            get(w, "page").and_then(|p| get(p, "objectNumber")).and_then(Value::as_f64)
                == Some(f64::from(page.page_object_number))
        });
        if crate::value::truthy(get(&policy, "select"))
            && let Some(reference) =
                widget.and_then(|w| get(w, "ref")).filter(|r| crate::value::truthy(Some(r)))
        {
            annotation.selection_set(std::slice::from_ref(reference));
        }
        // Back to design's resting tool, not the default pointer: that one
        // fills, which would end design and drop the new field's selection.
        if get(&policy, "tool").and_then(Value::as_str) == Some("default") {
            interaction.activate_tool("form-edit")?;
        }
        created.await?;
        Ok(())
    })
}

impl InteractionHandler for PlaceHandler {
    fn id(&self) -> &str {
        "form-place"
    }

    /// Above the annotation edit handler (100): while a palette tool is
    /// active, a drag on empty page means "place a field".
    fn priority(&self) -> f64 {
        95.0
    }

    fn enabled_for(&self, tool: &Tool) -> bool {
        tool.enables("form-place")
    }

    fn on_hover(&self, sample: &PointerSample) {
        let Some(annotation) = &self.annotation else { return };
        let tool = match &sample.page {
            Some(_) if !self.interaction.has_cursor_claim() => self.placing_tool(),
            _ => None,
        };
        match (&sample.page, tool) {
            (Some(hit), Some(tool)) => {
                annotation.hover_ghost_at(
                    &tool.id,
                    &hit.page.to_json(),
                    hit.point,
                    hit.rotation.map(|r| r.0),
                    hit.zoom,
                );
            }
            _ => annotation.clear_ghost(),
        }
    }

    fn on_pointer_down(&self, sample: &PointerSample) -> bool {
        // No capture without a page, a known palette tool, or design
        // permission: declining lets editing, panning or selection take it.
        let Some(hit) = &sample.page else { return false };
        if self.placing_tool().is_none() {
            return false;
        }
        *self.origin.borrow_mut() = Some(Gesture {
            page: hit.page,
            start: hit.point,
            last: hit.point,
            display_rotation: hit.rotation.map(|r| r.0),
        });
        true
    }

    fn on_pointer_move(&self, sample: &PointerSample) {
        let (page, start, display_rotation) = {
            let mut origin = self.origin.borrow_mut();
            let Some(gesture) = origin.as_mut() else { return };
            let Some(point) = sample_point_on(sample, gesture.page) else { return };
            gesture.last = point;
            (gesture.page, gesture.start, gesture.display_rotation)
        };
        if let Some(annotation) = &self.annotation {
            let point = self.origin.borrow().as_ref().map(|g| g.last).unwrap_or(start);
            annotation.preview_placement(
                &self.interaction.get_active_tool_id(),
                &page.to_json(),
                start,
                point,
                display_rotation,
            );
        }
    }

    fn on_pointer_up(&self, sample: &PointerSample) {
        let Some(gesture) = self.origin.borrow_mut().take() else { return };
        self.end_gesture();
        let Some(tool) = self.tools.get(&self.interaction.get_active_tool_id()).cloned() else {
            return;
        };
        // The up sample is the final point; a release over the gap falls
        // back to the last resolved point.
        let end = sample_point_on(sample, gesture.page).unwrap_or(gesture.last);
        let Some(form) = self.form.upgrade() else { return };
        let page_box = form.get_page_box(&gesture.page.to_json()).map(|b| Rect {
            x: b.x,
            y: b.y,
            width: b.width,
            height: b.height,
        });
        let mut click = Map::new();
        click.insert("width".into(), json!(tool.click_create.0));
        click.insert("height".into(), json!(tool.click_create.1));
        let policy = ClickPolicy::On(ClickCreate(click));
        // Whether the tool places upright: the annotation plugin's tool says,
        // else the tool table.
        let upright = self
            .annotation
            .as_ref()
            .and_then(|a| a.get_resolved_tool(&tool.id))
            .map_or(tool.upright, |t| t.upright);
        let frame = PlacementFrame {
            page_box,
            upright: Some(upright),
            display_rotation: gesture.display_rotation,
        };
        let placement =
            gesture_placement(GestureForm::Box, gesture.start, end, Some(&policy), &frame);
        let Some(Placement::Box(placed)) = placement else { return };
        let bx = Box {
            x: placed.rect.x,
            y: placed.rect.y,
            width: placed.rect.width,
            height: placed.rect.height,
        };
        let placing = place(
            form,
            self.interaction.clone(),
            self.annotation.clone(),
            tool,
            gesture.page,
            (bx, placed.rot),
        );
        epdf_kernel::rt::spawn(async move {
            if let Err(error) = placing.reaction().await {
                crate::console::error("[form] placing the field failed:", error.to_canonical());
            }
        });
    }

    /// Aborted (a second finger, a system cancel): nothing is placed.
    fn on_pointer_cancel(&self, _sample: &PointerSample) {
        self.end_gesture();
    }
}

/// `createPlaceHandler(form, interaction, annotation, tools)`.
pub fn create_place_handler(
    form: &Core,
    interaction: InteractionCapability,
    annotation: Option<AnnotationCapability>,
    tools: Rc<FormTools>,
) -> Rc<PlaceHandler> {
    Rc::new(PlaceHandler {
        form: form.weak(),
        interaction,
        annotation,
        tools,
        origin: RefCell::new(None),
    })
}
