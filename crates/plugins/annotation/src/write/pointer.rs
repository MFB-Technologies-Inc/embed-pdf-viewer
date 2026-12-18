//! `write/pointer.ts`: pointer intents. The gesture samples the interaction
//! handlers forward (edit, marquee, create, hover), each folded into the pure
//! core with this plugin's inputs filled in (page box, chrome geometry,
//! engaged ids, view).

use epdf_annotation_core::engine::measure::{
    DimensionInput, Readout, is_dimension, measurement_readout,
};
use epdf_annotation_core::flags::annot_transformable;
use epdf_annotation_core::object::Json;
use epdf_annotation_core::types::{
    Message, PageRef, Phase as PointerPhase, Point, PointerInput, Target,
};
use epdf_annotation_core::update::defaults_for;
use serde_json::{Map, Value, json};

use crate::controller::Core;
use crate::js::{num, page_object_number};
use crate::read::chrome::HitView;
use crate::services::store::invalid_message;

/// `'down' | 'move' | 'up'`.
pub type Phase = &'static str;

fn inert_json(set: Option<epdf_annotation_core::js::IdSet>) -> Option<Value> {
    set.map(|s| json!({ "$set": s.0 }))
}

/// `viewportForPoint(viewports, point)`: the last viewport whose box holds the point.
fn viewport_for_point(viewports: &[Value], point: Point) -> Option<&Value> {
    viewports.iter().rev().find(|v| {
        let b = &v["bbox"];
        let n = |k: &str| b.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        point.x >= n("x")
            && point.x <= n("x") + n("width")
            && point.y >= n("y")
            && point.y <= n("y") + n("height")
    })
}

impl Core {
    /// `editPointer(phase, page, point, shift, scale, rotation, zoom, touch)`.
    #[allow(clippy::too_many_arguments)]
    pub fn edit_pointer(
        &self,
        phase: &str,
        page: &Value,
        point: Point,
        shift: bool,
        scale: Option<f64>,
        rotation: Option<f64>,
        zoom: Option<f64>,
        touch: Option<bool>,
    ) -> Result<(), epdf_kernel::Error> {
        let number = page_object_number(page);
        // The message is built as `Message::read` reads it from JSON, the
        // chrome's member order included.
        let page_box = self.page_box_of(number);
        let mut chrome = self.chrome_geom_at(scale, Core::grab_boost(touch));
        chrome.seal();
        let inert = self.engaged_ids_on(number);
        let phase = PointerPhase::read(phase).map_err(invalid_message)?;
        let page =
            <Option<PageRef>>::from_json(Some(page)).map_err(|e| invalid_message(e.at("page")))?;
        let input = PointerInput {
            page,
            point,
            shift,
            finish: None,
            page_box,
            chrome: Some(chrome),
            display_rotation: rotation,
            scale: scale.filter(|s| *s != 0.0 && !s.is_nan()),
            zoom,
            upright: None,
            inert,
        };
        self.commit_message(Message::EditPointer { phase, input }, None, None)?;
        Ok(())
    }

    /// `marqueePointer(phase, page, point, shift, scale, rotation, zoom)`.
    #[allow(clippy::too_many_arguments)]
    pub fn marquee_pointer(
        &self,
        phase: &str,
        page: &Value,
        point: Point,
        shift: bool,
        rotation: Option<f64>,
        zoom: Option<f64>,
    ) -> Result<(), epdf_kernel::Error> {
        let number = page_object_number(page);
        let mut input = Map::new();
        input.insert("page".into(), page.clone());
        input.insert("point".into(), point.json());
        input.insert("shift".into(), json!(shift));
        if let Some(b) = self.page_box_of(number) {
            input.insert("pageBox".into(), b.json());
        }
        if let Some(inert) = inert_json(self.engaged_ids_on(number)) {
            input.insert("inert".into(), inert);
        }
        if let Some(z) = zoom {
            input.insert("zoom".into(), num(z));
        }
        if let Some(r) = rotation {
            input.insert("displayRotation".into(), num(r));
        }
        self.commit_json(json!({ "type": "marqueePointer", "phase": phase, "in": input }))?;
        Ok(())
    }

    /// `createPointer(tool, phase, page, point, finish, displayRotation)`.
    pub fn create_pointer(
        &self,
        tool: &str,
        phase: &str,
        page: &Value,
        point: Point,
        finish: bool,
        display_rotation: Option<f64>,
    ) -> Result<(), epdf_kernel::Error> {
        let number = page_object_number(page);
        let resolved = self.tool(tool);
        let allowed = if resolved.as_ref().is_some_and(|t| t.capture) {
            self.security().is_some_and(|s| s.allows("doc.annotate.modify"))
        } else {
            self.can_create()
        };
        if !allowed {
            return Ok(());
        }
        let laid_out = self.size_of(number).is_some();
        let cache = self.viewports_of(number);
        // A pen that groups strokes keeps each one in the draft for this long.
        let group_strokes_ms = resolved.as_ref().map_or(0.0, |t| t.group_strokes_ms());
        let model = self.model();
        let preset = resolved.as_ref().map_or_else(|| tool.to_string(), |t| t.preset.clone());
        let continuing = match model.draft() {
            Some(epdf_annotation_core::types::Draft::CreateDistance(d)) => {
                d.page.object_number == number && d.preset == preset
            }
            Some(epdf_annotation_core::types::Draft::CreatePoly(d)) => {
                d.page.object_number == number && d.preset.as_deref() == Some(preset.as_str())
            }
            _ => false,
        };
        // `defaultsFor(store.model(), …)`: the model read again, as the
        // TypeScript reads it (a lender is asked for its records per read).
        let own = match &resolved {
            Some(t) => defaults_for(&self.model(), &t.preset),
            None => Map::new(),
        };
        let intent = own.get("intent").and_then(Value::as_str).map(str::to_string);
        let dimension =
            resolved.as_ref().is_some_and(|t| is_dimension(&t.subtype, intent.as_deref()));
        let has_viewports = cache.as_ref().is_some_and(|c| c.0.is_some());
        if dimension && phase == "down" && !continuing && (!laid_out || !has_viewports) {
            return Ok(());
        }
        let viewport = match (&cache, laid_out) {
            (Some((Some(viewports), _)), true) => viewport_for_point(viewports, point).cloned(),
            _ => None,
        };
        let scale = match &viewport {
            Some(v) => Some(
                v.get("measure")
                    .cloned()
                    .filter(|m| !epdf_kernel::is_undefined(m))
                    .unwrap_or(Value::Null),
            ),
            None => cache.as_ref().map(|c| c.1.clone()),
        };
        let caption_enabled =
            own.get("captionEnabled").filter(|v| !v.is_null()).cloned().unwrap_or(json!(true));
        let measure = if dimension && laid_out && cache.is_some() {
            let scale = scale.clone().unwrap_or(Value::Null);
            Some(if intent.as_deref() == Some("line-dimension") {
                json!({
                    "intent": intent,
                    "measure": scale,
                    "captionEnabled": caption_enabled,
                    "captionPosition": own.get("captionPosition").filter(|v| !v.is_null()).cloned().unwrap_or(json!("inline")),
                    "captionOffset": null,
                    "leader": own.get("leader").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Null),
                    "contents": "",
                })
            } else {
                json!({ "intent": intent, "measure": scale, "captionEnabled": caption_enabled, "contents": "" })
            })
        } else {
            None
        };
        if let (Some(m), Some(t)) = (&measure, &resolved)
            && phase == "down"
            && !continuing
        {
            let probe = json!({
                "subtype": t.subtype,
                "intent": m["intent"],
                "measure": m["measure"],
                "linePoints": { "start": { "x": 0, "y": 0 }, "end": { "x": 1, "y": 0 } },
                "vertices": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }],
            });
            let probe = probe.as_object().cloned().unwrap_or_default();
            if matches!(measurement_readout(&DimensionInput::of(&probe)), Readout::Unavailable(_)) {
                return Ok(());
            }
        }
        let mut input = Map::new();
        input.insert("page".into(), page.clone());
        input.insert("point".into(), point.json());
        input.insert("shift".into(), json!(false));
        input.insert("finish".into(), json!(finish));
        if let Some(b) = self.page_box_of(number) {
            input.insert("pageBox".into(), b.json());
        }
        if let Some(r) = display_rotation {
            input.insert("displayRotation".into(), num(r));
        }
        if let Some(t) = &resolved {
            input.insert("upright".into(), json!(t.upright));
        }
        let mut message = Map::new();
        message.insert("type".into(), json!("createPointer"));
        if let Some(m) = measure {
            message.insert("measure".into(), m);
        }
        if resolved.as_ref().is_some_and(|t| t.capture) {
            message.insert("capture".into(), json!(tool));
        }
        message.insert("phase".into(), json!(phase));
        message.insert(
            "subtype".into(),
            json!(resolved.as_ref().map_or(tool, |t| t.subtype.as_str())),
        );
        message.insert("preset".into(), json!(preset));
        if intent.as_deref() == Some("ink-highlight") {
            message.insert("intent".into(), json!("ink-highlight"));
        }
        if let Some(t) = &resolved {
            message.insert("clickCreate".into(), t.click_create.clone());
            if let Some(f) = &t.flags {
                message.insert("flags".into(), Value::Object(f.clone()));
            }
            message.insert("deferInkCommit".into(), json!(group_strokes_ms > 0.0));
            if let Some(straighten) = t.ink.as_ref().and_then(|i| i.get("straighten")) {
                message.insert("straightenInk".into(), straighten.clone());
            }
        } else {
            message.insert("deferInkCommit".into(), json!(false));
        }
        message.insert("in".into(), Value::Object(input));
        let tool_id = resolved.as_ref().map(|t| t.id.clone());
        let committed = self.commit(
            Value::Object(message),
            Some(self.after_create_shape(tool_id.clone())),
            None,
        )?;
        self.after_create_done(tool_id.as_deref(), &committed.effects);
        // The pen's stroke was held back: the next one may join the same drawing.
        if phase == "up" && group_strokes_ms > 0.0 {
            self.wait_for_next_stroke(tool_id, group_strokes_ms);
        }
        Ok(())
    }

    /// The ink eraser's sample on `page`, its gesture's page. The press
    /// works out which ink the eraser may cut and empty, and its width from
    /// the active eraser tool's `strokeWidth`; the release writes the cuts.
    /// Nothing happens without the right to change annotations.
    pub(crate) fn erase_pointer(
        &self,
        phase: &str,
        page: &Value,
        point: Point,
        zoom: Option<f64>,
        rotation: Option<f64>,
    ) -> Result<(), epdf_kernel::Error> {
        if !self.can_modify() {
            return Ok(());
        }
        let phase = PointerPhase::read(phase).map_err(invalid_message)?;
        let page_ref =
            <Option<PageRef>>::from_json(Some(page)).map_err(|e| invalid_message(e.at("page")))?;
        let tool = self.active_tool().filter(|t| t.enables("annotation-erase"));
        let preset = tool.map_or_else(|| "ink-eraser".to_string(), |t| t.preset.clone());
        let (mut targets, mut deletable) = (Vec::new(), Vec::new());
        let mut width = f64::NAN;
        if phase == PointerPhase::Down {
            let number = page_object_number(page);
            let engaged = self.engaged_ids_on(number);
            let model = self.model();
            // `can_delete` walks the page's records for each ink (`blockers_of`),
            // so this is quadratic in the page's annotations; it runs once per
            // gesture, on the press.
            for id in model.order.iter() {
                let Some(record) = model.by_id.get(id) else { continue };
                if record.page_number() != Some(number)
                    || record.subtype() != "ink"
                    || !annot_transformable(&**record)
                    || engaged.as_ref().is_some_and(|e| e.has(id))
                {
                    continue;
                }
                targets.push(id.clone());
                let reference = record.annotation.get("ref").cloned().unwrap_or(Value::Null);
                if self.can_delete(&reference) {
                    deletable.push(id.clone());
                }
            }
            width = defaults_for(&model, &preset)
                .get("strokeWidth")
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN);
        }
        let input = PointerInput {
            page: page_ref,
            point,
            shift: false,
            finish: None,
            page_box: None,
            chrome: None,
            display_rotation: rotation,
            scale: None,
            zoom,
            upright: None,
            inert: None,
        };
        let message = Message::ErasePointer { phase, preset, width, targets, deletable, input };
        self.commit_message(message, None, None)?;
        Ok(())
    }

    /// `hoverAt(at)`: the reducer sees enter/leave transitions only; the
    /// E/X feed hangs off this seam alone.
    pub fn hover_at(&self, at: Option<(&Value, Point, HitView)>) -> Result<(), epdf_kernel::Error> {
        let model = self.model();
        let mut id: Option<String> = None;
        if let Some((page, point, view)) = at
            && let Target::Annot(t) = self.hit_at(page, point, view, 1.0, None)
        {
            id = Some(t.id);
        }
        if model.hovered != id {
            self.hover_feed_hover(id.as_deref());
            self.commit_json(json!({ "type": "hover", "id": id }))?;
        }
        Ok(())
    }
}
