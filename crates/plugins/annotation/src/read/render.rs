//! `read/render.ts`: what a page paints. The vector items (drafts, previews
//! and the tool's ghost ride the same pipeline), the editable text items, the
//! navigable link areas, and the baked-appearance seam (epoch and pictures).
//! The engine's pictures come through the render plugin, which shares and
//! keeps them. A stamp this session placed shows the preview it was placed
//! with until the engine's picture of it exists, and an annotation an undo
//! brings back the picture it had.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use epdf_annotation_core::flags::viewable;
use epdf_annotation_core::object::Json;
use epdf_annotation_core::plane::is_substrate_only;
use epdf_annotation_core::record::{group_of, shape_of};
use epdf_annotation_core::types::{LentScene, Model, ModelAnnotation, Shape, Source, ViewEnv};
use epdf_annotation_core::view::page_items;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_plugin_render::{AppearanceFamily, AppearanceItem, AppearancesOptions, RENDER};
use serde_json::{Map, Value, json};

use crate::controller::Core;
use crate::host_contract::StampPreviewProvider;
use crate::js::{key_or_none, num, page_number, page_object_number};
use crate::model::{ForeignPlacement, GhostPointer};
use crate::read::chrome::core_page;
use crate::text_item::{TextItemFonts, build_text_item, build_text_items};

type ItemsKey =
    (Rc<Model>, Option<Rc<GhostPointer>>, Option<Rc<ForeignPlacement>>, Option<(f64, f64)>);

/// A page's items as `listPageItems` gives them, and each one's lent scene
/// beside it, in the same order: the function the JSON prints as
/// `{"$function": true}`.
type PageItems = (Rc<Value>, Rc<Vec<LentScene>>);

#[derive(Default)]
pub struct RenderState {
    items: RefCell<HashMap<String, (ItemsKey, PageItems)>>,
    texts: RefCell<HashMap<String, (Rc<Model>, Option<(f64, f64)>, Rc<Value>)>>,
    links: RefCell<HashMap<String, (Rc<Model>, Rc<Value>)>>,
    /// The engine's part of each page's epoch, per page model. Kept only
    /// while no lender is set: which records are lent is the lender's
    /// answer, asked once per record, and a memo would ask it less often.
    epochs: RefCell<HashMap<String, (Rc<Model>, Rc<EngineEpoch>)>>,
}

fn opt_ptr<T>(a: &Option<Rc<T>>, b: &Option<Rc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn view_key(view: Option<&ViewEnv>) -> Option<(f64, f64)> {
    view.map(|v| (v.zoom, v.rotation))
}

fn page_key(page: f64) -> String {
    epdf_annotation_core::js::number_to_string(page)
}

/// What a page's pictures depend on.
struct Epoch {
    engine: Vec<AppearanceItem>,
    placed: String,
    lent: String,
}

/// The part of a page's epoch its model decides while no record is lent:
/// the annotations the engine draws, and the records it hasn't written,
/// whose pictures are looked up per read.
struct EngineEpoch {
    engine: Vec<AppearanceItem>,
    /// `engine` as the epoch prints it.
    drawn: Rc<str>,
    unconfirmed: Vec<Rc<ModelAnnotation>>,
}

/// The baked records the page shows a picture of, in the model's order.
fn baked_on(model: &Model, number: f64) -> impl Iterator<Item = &Rc<ModelAnnotation>> {
    model.order.iter().filter_map(move |id| {
        let record = model.by_id.get(id)?;
        (record.page_number() == Some(number)
            && record.source == Source::Baked
            && !is_substrate_only(&record.annotation))
        .then_some(record)
    })
}

fn appearance_item(record: &ModelAnnotation) -> AppearanceItem {
    AppearanceItem {
        reference: record.annotation.get("ref").cloned().unwrap_or(Value::Null),
        version: record.picture_version.unwrap_or(0.0),
    }
}

/// The engine's items as the epoch prints them: `key@version`, sorted.
fn drawn_of(engine: &[AppearanceItem]) -> String {
    let mut drawn: Vec<String> = engine
        .iter()
        .map(|item| {
            format!(
                "{}@{}",
                key_or_none(&item.reference),
                epdf_annotation_core::js::number_to_string(item.version)
            )
        })
        .collect();
    drawn.sort();
    drawn.join("|")
}

impl Core {
    /// `listPageItems(page, view)`. It throws what a lender throws for its
    /// tool's ghost (`toolPaintOf`).
    pub fn list_page_items(
        &self,
        page: &Value,
        view: Option<ViewEnv>,
    ) -> Result<Rc<Value>, epdf_kernel::Error> {
        Ok(self.page_items_with_scenes(page, view)?.0)
    }

    /// `listPageItems(page, view)` and each item's `lentScene`, in the same
    /// order: what a host that hands the items to JavaScript calls when the
    /// renderer calls an item's `lentScene()`. The same objects as
    /// `list_page_items` while nothing they depend on changes.
    pub fn page_items_with_scenes(
        &self,
        page: &Value,
        view: Option<ViewEnv>,
    ) -> Result<(Rc<Value>, Rc<Vec<LentScene>>), epdf_kernel::Error> {
        let number = page_object_number(page);
        let model = self.page_model(number);
        let state = self.state();
        let ghost_at = state.ghost_at.clone().filter(|g| page_object_number(&g.page) == number);
        let placing = state.placing.clone().filter(|p| page_object_number(&p.page) == number);
        let key: ItemsKey = (model.clone(), ghost_at, placing, view_key(view.as_ref()));
        if let Some((k, v)) = self.render.items.borrow().get(&page_key(number))
            && Rc::ptr_eq(&k.0, &key.0)
            && opt_ptr(&k.1, &key.1)
            && opt_ptr(&k.2, &key.2)
            && k.3 == key.3
        {
            return Ok(v.clone());
        }
        let made = page_items(&model, &core_page(page), view.as_ref());
        let mut scenes: Vec<LentScene> = made.iter().map(|item| item.lent_scene.clone()).collect();
        let mut items: Vec<Value> = made.iter().map(Json::json).collect();
        for (item, scene) in self.ghost_items_on(number, &model, view.as_ref())? {
            items.push(item);
            scenes.push(scene);
        }
        let made = (Rc::new(Value::Array(items)), Rc::new(scenes));
        self.render.items.borrow_mut().insert(page_key(number), (key, made.clone()));
        Ok(made)
    }

    /// `listTextItems(page, view)`.
    pub fn list_text_items(&self, page: &Value, view: Option<ViewEnv>) -> Rc<Value> {
        let number = page_object_number(page);
        let model = self.page_model(number);
        if let Some((m, vk, v)) = self.render.texts.borrow().get(&page_key(number))
            && Rc::ptr_eq(m, &model)
            && *vk == view_key(view.as_ref())
        {
            return v.clone();
        }
        let lookup = self.fonts();
        let fonts = TextItemFonts { lookup: lookup.as_deref() };
        let items = Rc::new(Value::Array(build_text_items(
            &model,
            &core_page(page),
            view.as_ref(),
            Some(fonts),
        )));
        self.render
            .texts
            .borrow_mut()
            .insert(page_key(number), (model, view_key(view.as_ref()), items.clone()));
        items
    }

    /// `getTextItem(ref, view)`: one free text's item in every state, saved
    /// and idle included; `None` for one that isn't a free text here.
    pub fn get_text_item(&self, reference: &Value, view: Option<ViewEnv>) -> Option<Value> {
        let model = self.page_model(page_object_number(reference.get("page")?));
        let lookup = self.fonts();
        let fonts = TextItemFonts { lookup: lookup.as_deref() };
        let key = epdf_annotation_core::record::annotation_key(reference)?;
        build_text_item(&model, &key, view.as_ref(), Some(fonts))
    }

    /// `listLinkItems(page)`: standalone links and attached-link segments.
    pub fn list_link_items(&self, page: &Value) -> Rc<Value> {
        let number = page_object_number(page);
        let model = self.page_model(number);
        if let Some((m, v)) = self.render.links.borrow().get(&page_key(number))
            && Rc::ptr_eq(m, &model)
        {
            return v.clone();
        }
        let mut items: Vec<Value> = Vec::new();
        for id in model.order.iter() {
            let Some(record) = model.by_id.get(id) else { continue };
            let annotation = &record.annotation;
            if record.page_number() != Some(number)
                || annotation.get("subtype").and_then(Value::as_str) != Some("link")
            {
                continue;
            }
            if !viewable(annotation, false) {
                continue;
            }
            let target =
                annotation.get("target").filter(|t| !t.is_null() && !epdf_kernel::is_undefined(t));
            let Shape::Box(geometry) = shape_of(annotation) else { continue };
            let Some(target) = target else { continue };
            let actions = annotation.get("actions").filter(|a| a.is_object());
            let activate = actions
                .and_then(|a| a.get("activate"))
                .filter(|a| !a.is_null() && !epdf_kernel::is_undefined(a));
            let reference = annotation.get("ref").filter(|r| !r.is_null());
            let root = |name: &str| {
                actions
                    .and_then(|a| a.get(name))
                    .and_then(|e| e.get("root"))
                    .is_some_and(|r| epdf_annotation_core::json::truthy(Some(r)))
            };
            let (enter, exit) = (root("cursorEnter"), root("cursorExit"));
            let mut item = Map::new();
            item.insert("id".into(), json!(id));
            item.insert("bounds".into(), geometry.box_.json());
            item.insert("target".into(), target.clone());
            item.insert("attached".into(), json!(group_of(annotation).is_some()));
            if let Some(a) = activate {
                item.insert("activate".into(), a.clone());
            }
            if let Some(r) = reference {
                item.insert("ref".into(), r.clone());
            }
            if enter || exit {
                item.insert("hoverEvents".into(), json!({ "enter": enter, "exit": exit }));
            }
            items.push(Value::Object(item));
        }
        let value = Rc::new(Value::Array(items));
        self.render.links.borrow_mut().insert(page_key(number), (model, value.clone()));
        value
    }

    /// `originalsOf(id)`: the annotations a copy the engine hasn't written
    /// stands in for, nearest first: the one it copies, then, while that one
    /// is such a copy too, the one behind it, and last the source noted when
    /// the copy was staged, which still holds once the engine wrote a copy in
    /// between.
    fn originals_of(&self, id: &str) -> Vec<Value> {
        let view = self.records.view();
        let byk = crate::sync::records::by_key(&view);
        let mut originals: Vec<Value> = Vec::new();
        let mut seen: HashSet<String> = HashSet::from([id.to_string()]);
        let mut next = byk.get(id).and_then(crate::sync::records::copy_of).cloned();
        while let Some(original) = next {
            let key = key_or_none(&original);
            if !seen.insert(key.clone()) {
                break;
            }
            originals.push(original);
            next = byk.get(&key).and_then(crate::sync::records::copy_of).cloned();
        }
        if let Some(noted) = self.copy_source_of(id)
            && !seen.contains(&key_or_none(&noted))
        {
            originals.push(noted);
        }
        originals
    }

    /// `previewOf(record)`: the preview a record the engine hasn't written
    /// shows: the one it was placed with (a stamp this session placed), or,
    /// for a copy of a stamp that is still being placed, that stamp's.
    fn preview_or_original(&self, record: &ModelAnnotation) -> Option<StampPreviewProvider> {
        let own = self.look_of(record);
        if own.is_some() || record.unconfirmed != Some(true) {
            return own;
        }
        for original in self.originals_of(&record.id) {
            let page = page_number(&original).unwrap_or(f64::NAN);
            let model = self.page_model(page);
            let look =
                model.by_id.get(&key_or_none(&original)).and_then(|placed| self.look_of(placed));
            if look.is_some() {
                return look;
            }
        }
        None
    }

    /// `keptOf(record)`: the pictures a record the engine hasn't written
    /// shows when it has no live drawing: the engine's last pictures of it,
    /// kept a while after it left its page (an undo brings it back), or, for
    /// a copy, the ones of the annotation it copies, where the copy is.
    fn kept_of(&self, record: &ModelAnnotation) -> Vec<Value> {
        let Ok(Some(render)) = self.cx.try_get(&RENDER) else { return Vec::new() };
        let family = if self.lending.owns(&record.id) {
            AppearanceFamily::Widgets
        } else {
            AppearanceFamily::Annotations
        };
        let reference = record.annotation.get("ref").cloned().unwrap_or(Value::Null);
        let as_json = |pictures: &[_]| -> Vec<Value> {
            pictures.iter().map(|p| serde_json::to_value(p).unwrap_or(Value::Null)).collect()
        };
        let own = render.get_kept_appearances(family, &reference);
        if !own.is_empty() {
            return as_json(&own);
        }
        for original in self.originals_of(&record.id) {
            let kept = render.get_kept_appearances(AppearanceFamily::Annotations, &original);
            if !kept.is_empty() {
                return as_json(&kept)
                    .into_iter()
                    .map(|mut each| {
                        each["ref"] = reference.clone();
                        if let Some(ap_box) = &record.ap_box {
                            each["rect"] = ap_box.json();
                        }
                        each
                    })
                    .collect();
            }
        }
        Vec::new()
    }

    fn epoch_of(&self, page: &Value) -> Epoch {
        let number = page_object_number(page);
        let model = self.page_model(number);
        if self.lending.lender().is_none() {
            let base = self.engine_epoch(number, &model);
            return Epoch {
                engine: base.engine.clone(),
                placed: self.placed_of(&base.unconfirmed),
                lent: String::new(),
            };
        }
        let mut engine = Vec::new();
        let mut placed: Vec<String> = Vec::new();
        let mut lent_shown = false;
        for record in baked_on(&model, number) {
            if record.unconfirmed == Some(true) {
                if let Some(shown) = self.placed_one(record) {
                    placed.push(shown);
                }
                continue;
            }
            if self.lending.owns(&record.id) {
                lent_shown = true;
                continue;
            }
            engine.push(appearance_item(record));
        }
        placed.sort();
        let lent = match (lent_shown, self.lending.lender()) {
            (true, Some(lender)) => format!("lent:{}", lender.picture_epoch(page)),
            _ => String::new(),
        };
        Epoch { engine, placed: placed.join("|"), lent }
    }

    /// The engine's part of the page's epoch while no lender is set, so no
    /// record is lent, kept per page model.
    fn engine_epoch(&self, number: f64, model: &Rc<Model>) -> Rc<EngineEpoch> {
        if let Some((m, base)) = self.render.epochs.borrow().get(&page_key(number))
            && Rc::ptr_eq(m, model)
        {
            return base.clone();
        }
        let mut engine = Vec::new();
        let mut unconfirmed = Vec::new();
        for record in baked_on(model, number) {
            if record.unconfirmed == Some(true) {
                unconfirmed.push(record.clone());
            } else {
                engine.push(appearance_item(record));
            }
        }
        let drawn = drawn_of(&engine).into();
        let base = Rc::new(EngineEpoch { engine, drawn, unconfirmed });
        self.render.epochs.borrow_mut().insert(page_key(number), (model.clone(), base.clone()));
        base
    }

    /// How an unconfirmed record shows: the preview it was placed with, or
    /// the pictures kept of it or of its original.
    fn placed_one(&self, record: &ModelAnnotation) -> Option<String> {
        if self.preview_or_original(record).is_some() {
            Some(format!("{}@placed", record.id))
        } else if !self.kept_of(record).is_empty() {
            Some(format!("{}@kept", record.id))
        } else {
            None
        }
    }

    fn placed_of(&self, unconfirmed: &[Rc<ModelAnnotation>]) -> String {
        let mut placed: Vec<String> =
            unconfirmed.iter().filter_map(|record| self.placed_one(record)).collect();
        placed.sort();
        placed.join("|")
    }

    /// `getAppearanceEpoch(page)`. While no lender is set, a page with no
    /// unconfirmed record answers the kept print of its engine part.
    pub fn get_appearance_epoch(&self, page: &Value) -> Rc<str> {
        let number = page_object_number(page);
        let (drawn, placed, lent) = if self.lending.lender().is_none() {
            let base = self.engine_epoch(number, &self.page_model(number));
            if base.unconfirmed.is_empty() {
                return base.drawn.clone();
            }
            (base.drawn.to_string(), self.placed_of(&base.unconfirmed), String::new())
        } else {
            let epoch = self.epoch_of(page);
            (drawn_of(&epoch.engine), epoch.placed, epoch.lent)
        };
        [drawn, placed, lent]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("|")
            .into()
    }

    /// `renderAppearances(page, scale, signal)`: every picture the page's
    /// annotations show at rest.
    pub fn render_appearances(
        &self,
        page: &Value,
        scale: f64,
        signal: Option<AbortSignal>,
    ) -> Promise<Vec<Value>> {
        let epoch = self.epoch_of(page);
        let theirs = self.engine_pictures(page, scale, epoch.engine, signal.clone());
        let lent = self.lent_pictures(page, scale, signal);
        let placed = self.own_pictures(page, scale);
        let all = crate::promise::all(vec![theirs, lent, placed]);
        Promise::spawn(async move { Ok(all.await?.into_iter().flatten().collect()) })
    }

    fn lent_pictures(
        &self,
        page: &Value,
        scale: f64,
        signal: Option<AbortSignal>,
    ) -> Promise<Vec<Value>> {
        let Some(lender) = self.lending.lender() else { return Promise::resolved(Vec::new()) };
        let model = self.page_model(page_object_number(page));
        let lends = model.order.iter().any(|id| {
            self.lending.owns(id)
                && model.by_id.get(id).is_some_and(|r| r.unconfirmed != Some(true))
        });
        if !lends {
            return Promise::resolved(Vec::new());
        }
        let pictures = lender.render_appearances(page, scale, signal);
        Promise::spawn(async move { Ok(pictures.await.unwrap_or_default()) })
    }

    fn engine_pictures(
        &self,
        page: &Value,
        scale: f64,
        items: Vec<AppearanceItem>,
        signal: Option<AbortSignal>,
    ) -> Promise<Vec<Value>> {
        let render = self.cx.try_get(&RENDER).ok().flatten();
        let (Some(render), Some(_)) = (render, self.doc()) else {
            return Promise::resolved(Vec::new());
        };
        if items.is_empty() {
            return Promise::resolved(Vec::new());
        }
        let Some(page_ref) = epdf_kernel::geometry::PageRef::from_json(page) else {
            return Promise::resolved(Vec::new());
        };
        let pictures = render.render_appearances(
            page_ref,
            AppearancesOptions { family: AppearanceFamily::Annotations, scale, items, signal },
        );
        Promise::spawn(async move {
            Ok(match pictures.await {
                Ok(list) => {
                    list.iter().map(|p| serde_json::to_value(p).unwrap_or(Value::Null)).collect()
                }
                Err(_) => Vec::new(),
            })
        })
    }

    fn own_pictures(&self, page: &Value, scale: f64) -> Promise<Vec<Value>> {
        let model = self.page_model(page_object_number(page));
        let mut parts: Vec<Promise<Vec<Value>>> = Vec::new();
        for id in model.order.iter() {
            let Some(record) = model.by_id.get(id).cloned() else { continue };
            if record.unconfirmed != Some(true) {
                parts.push(Promise::resolved(Vec::new()));
                continue;
            }
            let version = record.picture_version.unwrap_or(0.0);
            let reference = record.annotation.get("ref").cloned().unwrap_or(Value::Null);
            let Some(look) = self.preview_or_original(&record) else {
                let kept: Vec<Value> = self
                    .kept_of(&record)
                    .into_iter()
                    .map(|mut kept| {
                        kept["version"] = num(version);
                        kept
                    })
                    .collect();
                parts.push(Promise::resolved(kept));
                continue;
            };
            let Some(rect) = record.ap_box else {
                parts.push(Promise::resolved(Vec::new()));
                continue;
            };
            let preview = look(rect.width * scale);
            parts.push(Promise::spawn(async move {
                let Some(preview) = preview.await? else { return Ok(Vec::new()) };
                let mime = preview.get("mimeType").and_then(Value::as_str).unwrap_or("image/png").to_string();
                Ok(vec![json!({
                    "ref": reference,
                    "mode": "normal",
                    "state": null,
                    "rect": rect.json(),
                    // `imageSourceOfBytes(bytes, contentType)`: an `ImageSource` whose
                    // `blob()` and `objectUrl()` read these bytes.
                    "image": { "$imageBytes": { "bytes": preview.get("bytes").cloned().unwrap_or(Value::Null), "contentType": mime } },
                    "version": num(version),
                })])
            }));
        }
        let all = crate::promise::all(parts);
        Promise::spawn(async move { Ok(all.await?.into_iter().flatten().collect()) })
    }
}
