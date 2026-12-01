//! `tools/ghost.ts`: the active tool's ghost, what a click at the pointer
//! would make, painted see-through where it will land. It comes from the
//! very calls the commit makes (`resolveClickPlacement` and `placedShape`, an
//! icon's `iconPlaceAt`, a stamp's `fitStampBox`, whether the stamp is armed
//! or the tool's fixed bytes) and paints through `unmadeItem`, and a stamp as
//! its image. The state holds only the pointer (`ghostAt`); the ghost is
//! derived from it and the tool's live defaults.
//!
//! A lender's tool (a form field tool) paints what the lender paints over the
//! record it will be (`toolPaintOf`): its live drawing, accent, outline and
//! placeholder, through the same render path as a lent record, so the ghost
//! is the field it places, see-through.
//!
//! A sibling plugin whose click takes the armed stamp somewhere else (the
//! signature plugin puts a mark into a field) shows it there with
//! `hoverGhostIn`: the armed stamp's ghost then sits in that box instead of
//! at the pointer, until the sibling gives the pointer back, the stamp is
//! armed again or dropped, or the tool changes.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_annotation_core::geometry::fit_stamp_box;
use epdf_annotation_core::object::Json;
use epdf_annotation_core::placement::{
    GestureForm, PlacementFrame, gesture_placement, is_drag, placed_shape, resolve_click_placement,
};
use epdf_annotation_core::types::{
    ClickCreate, ClickPolicy, Draft, ItemSource, LentScene, Model, Placement, Point, Shape, ViewEnv,
};
use epdf_annotation_core::view::{LentPaint, unmade_item};
use epdf_geometry::Size;
use serde_json::{Value, json};

use crate::controller::Core;
use crate::host_contract::StampPreviewProvider;
use crate::js::{num, page_object_number};
use crate::model::{ForeignPlacement, GhostPointer, set_ghost_at, set_ghost_in, set_placing};
use crate::read::chrome::view_env;
use crate::tools::definitions::{ARMED_STAMP_TOOL_ID, ResolvedTool};
use crate::write::placement::{annotation_of_tool, icon_place_at, is_icon_place_kind};
use crate::write::stamps::{ArmedStamp, StampPayload};

const GHOST_ID: &str = "tool-ghost";
const PLACING_ID: &str = "tool-placing";

/// A stamp's ghost (`ImageGhost`): its members but `preview` in `value`, in
/// the TypeScript's order, and `preview` apart, since it is a function. The
/// TypeScript object prints `preview` last.
#[derive(Clone)]
pub struct ImageGhost {
    pub value: Value,
    /// The stamp's image at a device pixel width, rendered once per size
    /// bucket; `None` when the stamp has no image a browser can paint.
    pub preview: Option<StampPreviewProvider>,
}

type ImageGhostCache = Option<(Rc<GhostPointer>, Rc<StampPayload>, Option<ImageGhost>)>;
type PlacedGhostCache = Option<(Rc<Value>, Rc<ArmedStamp>, Option<ImageGhost>)>;

#[derive(Default)]
pub struct GhostState {
    image: RefCell<ImageGhostCache>,
    /// The ghost in a sibling's box, per place and arm (by identity).
    placed: RefCell<PlacedGhostCache>,
}

/// `stillAClick(draft, placing)`: the gesture in progress is still a click.
fn still_a_click(draft: Option<&Draft>, placing: Option<&ForeignPlacement>) -> bool {
    if let Some(p) = placing
        && is_drag(GestureForm::Box, p.from, p.to)
    {
        return false;
    }
    match draft {
        None => true,
        Some(Draft::CreateRect(d)) => !is_drag(GestureForm::Box, d.from, d.to),
        Some(Draft::CreateLine(d)) => !is_drag(GestureForm::Segment, d.from, d.to),
        Some(_) => false,
    }
}

fn click_create_of(tool: &ResolvedTool) -> Option<ClickCreate> {
    tool.click_create.as_object().map(|o| ClickCreate(o.clone()))
}

impl Core {
    /// `clearGhost()`.
    pub fn clear_ghost(&self) {
        self.update_state(|s| set_ghost_at(s, None));
    }

    /// `hoverGhostIn(place)`: show the armed stamp's ghost in a box instead
    /// of at the pointer (`ImageGhostPlace`: `page`, `box`, `rot`, and `into`
    /// when it names what the stamp goes into); `None` gives it back.
    pub fn hover_ghost_in(&self, place: Option<Rc<Value>>) {
        self.update_state(|s| set_ghost_in(s, place));
    }

    /// `lentPaintOf(tool, page)`: what the lender paints over what `tool`
    /// places on `page`, when the tool is one of its own.
    fn tool_lent_paint(
        &self,
        tool: &ResolvedTool,
        page: &Value,
    ) -> Result<Option<LentPaint>, epdf_kernel::Error> {
        match self.lending.lender() {
            Some(lender) => lender.tool_paint_of(&tool.id, page),
            None => Ok(None),
        }
    }

    /// Whether a click with `tool` places something: an armed stamp, the
    /// tool's fixed stamp bytes, an icon, or its click default.
    fn click_places(&self, tool: &ResolvedTool) -> bool {
        self.stamps.armed.borrow().is_some()
            || tool.source.as_ref().and_then(|s| s.get("kind")).and_then(Value::as_str)
                == Some("bytes")
            || is_icon_place_kind(&tool.subtype)
            || tool.clicks()
    }

    /// `hoverGhostAt(toolId, page, point, displayRotation, zoom)`.
    pub fn hover_ghost_at(
        &self,
        tool_id: &str,
        page: &Value,
        point: Point,
        display_rotation: Option<f64>,
        zoom: Option<f64>,
    ) {
        let tool = self.tool(tool_id);
        let show = tool.as_ref().is_some_and(|t| {
            t.ghost != Value::Bool(false)
                && self.click_places(t)
                && self.size_of(page_object_number(page)).is_some()
        });
        if !show {
            self.clear_ghost();
            return;
        }
        let pointer = Rc::new(GhostPointer {
            tool_id: tool_id.to_string(),
            page: page.clone(),
            point,
            display_rotation,
            zoom,
        });
        self.update_state(|s| set_ghost_at(s, Some(pointer)));
        // A fixed stamp's bytes are read at the first hover; its ghost shows
        // once they are.
        if let Some(tool) = tool {
            let _ = self.read_tool_stamp(&tool);
        }
    }

    /// `clickShape(tool, pointer, model)`: the shape a click with `tool` makes.
    fn click_shape(
        &self,
        tool: &ResolvedTool,
        pointer: &GhostPointer,
        model: &Model,
    ) -> Option<Shape> {
        let page = page_object_number(&pointer.page);
        let size = self.size_of(page)?;
        let annotation = annotation_of_tool(model, tool);
        if is_icon_place_kind(&tool.subtype) {
            let view = view_env(pointer.zoom, pointer.display_rotation);
            let (_, rect) = icon_place_at(&annotation, pointer.point, size, view.as_ref());
            return placed_shape(&annotation, &Placement::boxed(rect, 0.0));
        }
        let policy = click_create_of(tool)?;
        let placement = resolve_click_placement(
            pointer.point,
            &policy,
            &PlacementFrame {
                page_box: self.page_box_of(page),
                upright: Some(tool.upright),
                display_rotation: pointer.display_rotation,
            },
        );
        placed_shape(&annotation, &placement)
    }

    /// `itemsOn(page, model, view)`: what the ghost and a sibling's placement
    /// paint on a page. What the lender throws for its tool's paint, this throws.
    pub(crate) fn ghost_items_on(
        &self,
        page: f64,
        model: &Model,
        view: Option<&ViewEnv>,
    ) -> Result<Vec<(Value, LentScene)>, epdf_kernel::Error> {
        let state = self.state();
        let mut items = Vec::new();
        let ghost_tool = state.ghost_at.as_ref().and_then(|g| self.tool(&g.tool_id));
        if let (Some(ghost_at), Some(tool)) = (&state.ghost_at, &ghost_tool)
            && page_object_number(&ghost_at.page) == page
            && tool.ghost_shows()
            && self.click_stamp(tool).is_none()
            && still_a_click(model.draft(), state.placing.as_deref())
            && let Some(shape) = self.click_shape(tool, ghost_at, model)
        {
            let annotation = annotation_of_tool(model, tool);
            let lent = self.tool_lent_paint(tool, &ghost_at.page)?;
            let item = unmade_item(
                GHOST_ID,
                &annotation,
                &shape,
                ItemSource::Ghost,
                view,
                None,
                lent.as_ref(),
            );
            let mut value = item.json();
            value["ghostOpacity"] = tool.ghost_opacity();
            items.push((value, item.lent_scene));
        }
        if let Some(placing) = &state.placing
            && page_object_number(&placing.page) == page
            && let Some(tool) = self.tool(&placing.tool_id)
            && is_drag(GestureForm::Box, placing.from, placing.to)
        {
            let policy = click_create_of(&tool).map(ClickPolicy::On).unwrap_or(ClickPolicy::Off);
            let placement = gesture_placement(
                GestureForm::Box,
                placing.from,
                placing.to,
                Some(&policy),
                // The box the sibling's commit places: the same call, the
                // same page box, the same turn.
                &PlacementFrame {
                    page_box: self.page_box_of(page),
                    upright: Some(tool.upright),
                    display_rotation: placing.display_rotation,
                },
            );
            let annotation = annotation_of_tool(model, &tool);
            let shape = placement.and_then(|p| placed_shape(&annotation, &p));
            let lent = self.tool_lent_paint(&tool, &placing.page)?;
            if let Some(shape) = shape {
                let item = unmade_item(
                    PLACING_ID,
                    &annotation,
                    &shape,
                    ItemSource::Draft,
                    view,
                    None,
                    lent.as_ref(),
                );
                items.push((item.json(), item.lent_scene));
            }
        }
        Ok(items)
    }

    /// `getImageGhost(page)`: a stamp's ghost: the image a click would place
    /// (the armed stamp, or the tool's fixed bytes) in the box it would place
    /// it in, or the armed stamp in the box a sibling's click would put it in
    /// (`ghostIn`). The same object while nothing it depends on changes.
    pub fn get_image_ghost(&self, page: &Value) -> Option<ImageGhost> {
        let state = self.state();
        if !still_a_click(self.model().draft(), state.placing.as_deref()) {
            return None;
        }
        let number = page_object_number(page);
        if let Some(ghost_in) = state.ghost_in.clone() {
            let armed = self.stamps.armed.borrow().clone()?;
            if page_object_number(ghost_in.get("page").unwrap_or(&Value::Null)) != number {
                return None;
            }
            // A sibling gives the same place again for a new arm that fits
            // the same box.
            if let Some((place, at_arm, ghost)) = &*self.ghost.placed.borrow()
                && Rc::ptr_eq(place, &ghost_in)
                && Rc::ptr_eq(at_arm, &armed)
            {
                return ghost.clone();
            }
            // `{ ...ghostIn, opacity: tool.ghost.opacity, preview }` when the
            // stamp tool shows a ghost.
            let ghost = self.tool(ARMED_STAMP_TOOL_ID).filter(|t| t.ghost_shows()).map(|tool| {
                let mut value = (*ghost_in).clone();
                if let Some(object) = value.as_object_mut() {
                    object.insert("opacity".into(), tool.ghost_opacity());
                }
                ImageGhost { value, preview: armed.payload.preview.clone() }
            });
            *self.ghost.placed.borrow_mut() = Some((ghost_in, armed, ghost.clone()));
            return ghost;
        }
        let ghost_at = state.ghost_at.clone()?;
        if page_object_number(&ghost_at.page) != number {
            return None;
        }
        let tool = self.tool(&ghost_at.tool_id)?;
        let stamp = self.click_stamp(&tool)?;
        if let Some((g, s, ghost)) = &*self.ghost.image.borrow()
            && Rc::ptr_eq(g, &ghost_at)
            && Rc::ptr_eq(s, &stamp)
        {
            return ghost.clone();
        }
        let size = self.size_of(number);
        let rot = self.upright_rot_for(ghost_at.display_rotation);
        let ghost = match (tool.ghost_shows(), size) {
            (true, Some(size)) => Some(ImageGhost {
                value: json!({
                    "page": page,
                    "box": fit_stamp_box(
                        ghost_at.point,
                        Size { width: stamp.width, height: stamp.height },
                        Size { width: size.0, height: size.1 },
                        rot,
                    ).json(),
                    "rot": num(rot),
                    "opacity": tool.ghost_opacity(),
                }),
                preview: stamp.preview.clone(),
            }),
            _ => None,
        };
        *self.ghost.image.borrow_mut() = Some((ghost_at, stamp, ghost.clone()));
        ghost
    }

    /// `previewPlacement(toolId, page, from, to, displayRotation)`: the
    /// page's view at the press is what an upright tool lays its drag out by.
    pub fn preview_placement(
        &self,
        tool_id: &str,
        page: &Value,
        from: Point,
        to: Point,
        display_rotation: Option<f64>,
    ) {
        let placing = Rc::new(ForeignPlacement {
            tool_id: tool_id.to_string(),
            page: page.clone(),
            from,
            to,
            display_rotation,
        });
        self.update_state(|s| set_placing(s, Some(placing)));
    }

    /// `clearPlacementPreview()`.
    pub fn clear_placement_preview(&self) {
        self.update_state(|s| set_placing(s, None));
    }
}
