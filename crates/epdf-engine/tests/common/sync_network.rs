//! Devices on the engine, each an open copy of one file, whose local writes
//! reach one another through `doc.sync`
//! (`packages/engine/main/test/helpers/syncNetwork.ts`). Every device of a
//! network shares one [`Host`], as upstream's share one worker. A device is
//! a [`Doc`]: the wire calls a document handle makes, over the engine's own
//! `doc.sync` client ([`LocalDocumentSync`]).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::features::sync::client::{LocalDocumentSync, SyncApplyOptions, SyncChangeInput};
use epdf_engine::host::Host;
use epdf_engine::sync::types::{SyncApplyResult, SyncChange, SyncKey, SyncRecord, SyncSnapshot};
use epdf_engine::sync::{decode_sync_key, encode_sync_key};
use serde_json::{Map, Value, json};

pub const HELLO: &str = "packages/engine/main/test/fixtures/hello_world.pdf";

/// One engine: a host every document of a test opens on.
#[derive(Clone)]
pub struct Engine {
    pub host: Rc<RefCell<Host>>,
}

impl Default for Engine {
    fn default() -> Self {
        Self { host: Rc::new(RefCell::new(Host::new())) }
    }
}

thread_local! {
    static OPENED: RefCell<u64> = const { RefCell::new(0) };
}

/// A fresh document id, unique on the thread.
pub fn fresh_id(label: &str) -> String {
    OPENED.with(|n| {
        *n.borrow_mut() += 1;
        format!("{label}-{}", n.borrow())
    })
}

/// How a document opens (`OpenOptions`).
#[derive(Debug, Clone, Default)]
pub struct OpenOptions {
    pub sync: bool,
    pub user_id: Option<String>,
    /// Shown as; the user id when `None`.
    pub display_name: Option<String>,
    pub scope: Option<Vec<String>>,
    pub prefix: Option<String>,
}

/// Open options as `userId` opens with sync, everything in scope.
pub fn as_user(user_id: &str) -> OpenOptions {
    OpenOptions { sync: true, user_id: Some(user_id.into()), ..OpenOptions::default() }
}

/// What a document opens from.
pub enum Source<'a> {
    Bytes(&'a [u8]),
    /// A layer over `base`, with `layer` its artifact, or a fresh layer.
    Layer {
        base: &'a [u8],
        layer: Option<&'a [u8]>,
    },
}

/// One open document and its `doc.sync`.
pub struct Doc {
    pub engine: Engine,
    pub id: String,
    pub layer_name: Option<String>,
    pub sync: LocalDocumentSync,
    /// Every event published to the document's listeners, in order.
    pub events: Rc<RefCell<Vec<Value>>>,
    closed: bool,
}

impl Engine {
    /// `engine.open(source, options)`.
    pub fn open(
        &self,
        label: &str,
        source: Source<'_>,
        options: &OpenOptions,
    ) -> Result<Doc, EngineError> {
        let id = fresh_id(label);
        let mut request = json!({ "docId": id, "scope": ["*"] });
        if let Some(scope) = &options.scope {
            request["scope"] = json!(scope);
        }
        if let Some(user) = &options.user_id {
            // The claims as the worker takes them (`IdentityClaims`).
            let name = options.display_name.as_ref().unwrap_or(user);
            request["identity"] = json!({ "user_id": user, "display_name": name });
        }
        if options.sync {
            request["sync"] = LocalDocumentSync::open_fields(&epdf_engine::ids::SystemIdSource)?;
        }
        if let Some(prefix) = &options.prefix {
            request["annotationNamePrefix"] = json!(prefix);
        }
        let (payloads, layer_name) = match source {
            Source::Bytes(bytes) => {
                request["kind"] = json!("open.fatMem");
                (vec![bytes.to_vec()], None)
            }
            Source::Layer { base, layer } => {
                request["kind"] = json!("open.layerMemBase");
                request["layerName"] = json!("layer");
                request["baseKey"] = json!(format!("base-{id}"));
                let mut payloads = vec![base.to_vec()];
                match layer {
                    Some(layer) => {
                        request["layer"] = json!({ "kind": "artifact" });
                        payloads.push(layer.to_vec());
                    }
                    None => request["layer"] = json!({ "kind": "fresh" }),
                }
                (payloads, Some("layer".to_owned()))
            }
        };
        let mut doc = Doc {
            engine: self.clone(),
            id: id.clone(),
            layer_name: layer_name.clone(),
            sync: LocalDocumentSync::new(id, layer_name, options.sync),
            events: Rc::default(),
            closed: false,
        };
        doc.raw(request, payloads)?;
        Ok(doc)
    }

    /// A copy of `bytes`, as an app opens it from its bytes.
    pub fn open_copy(&self, label: &str, bytes: &[u8], user_id: &str) -> Doc {
        self.open(label, Source::Bytes(bytes), &as_user(user_id)).expect("open")
    }
}

impl Doc {
    /// `source` opened with sync as `user`, shown as `name`.
    pub fn opened(engine: &Engine, label: &str, source: Source<'_>, user: &str, name: &str) -> Doc {
        let options = OpenOptions {
            sync: true,
            user_id: Some(user.into()),
            display_name: Some(name.into()),
            ..OpenOptions::default()
        };
        engine.open(label, source, &options).expect("open")
    }

    /// Any call on the document, as its handle makes it: with the sync's
    /// facts, its events published to the document's listeners.
    pub fn raw(
        &mut self,
        request: Value,
        payloads: Vec<Vec<u8>>,
    ) -> Result<(Value, Vec<Vec<u8>>), EngineError> {
        let events = self.events.clone();
        let mut host = self.engine.host.borrow_mut();
        self.sync.call(&mut host, request, payloads, &mut |event| {
            events.borrow_mut().push(event.clone())
        })
    }

    /// [`Self::raw`] under `cancel`.
    pub fn raw_cancel(
        &mut self,
        request: Value,
        payloads: Vec<Vec<u8>>,
        cancel: &epdf_engine::cancel::CancelToken,
    ) -> Result<(Value, Vec<Vec<u8>>), EngineError> {
        let events = self.events.clone();
        let mut host = self.engine.host.borrow_mut();
        self.sync.call_with_cancel(&mut host, request, payloads, cancel, &mut |event| {
            events.borrow_mut().push(event.clone())
        })
    }

    pub fn call(&mut self, request: Value) -> Result<Value, EngineError> {
        self.raw(request, Vec::new()).map(|(result, _)| result)
    }

    /// The first page's ref.
    pub fn first_page(&mut self) -> Value {
        self.call(json!({ "kind": "pages.list" })).expect("pages")["pages"][0]["ref"].clone()
    }

    /// The annotations `page` shows, as its list gives them.
    pub fn list(&mut self, page: &Value) -> Vec<Value> {
        let listed =
            self.call(json!({ "kind": "annotations.list", "pages": [page] })).expect("list");
        listed["annotations"].as_array().cloned().unwrap_or_default()
    }

    /// `page.annotations.create(data, { resources })`: its `{ annotation, meta }`.
    pub fn create_with(
        &mut self,
        page: &Value,
        data: Value,
        resources: &[(&str, &[u8])],
        object_number: Option<u64>,
    ) -> Result<Value, EngineError> {
        let mut request = json!({ "kind": "annotations.create", "page": page, "draft": data });
        let mut payloads = Vec::new();
        if !resources.is_empty() {
            let mut roles = Map::new();
            for (role, bytes) in resources {
                roles.insert((*role).into(), json!({ "payload": payloads.len() }));
                payloads.push(bytes.to_vec());
            }
            request["resources"] = Value::Object(roles);
        }
        if let Some(number) = object_number {
            request["objectNumber"] = json!(number);
        }
        Ok(self.raw(request, payloads)?.0["result"].clone())
    }

    pub fn create(&mut self, page: &Value, data: Value) -> Result<Value, EngineError> {
        self.create_with(page, data, &[], None)
    }

    /// `page.annotations.update(ref, patch, { resources })`.
    pub fn update_with(
        &mut self,
        reference: &Value,
        patch: Value,
        resources: &[(&str, &[u8])],
    ) -> Result<Value, EngineError> {
        let mut request = json!({ "kind": "annotations.update", "ref": reference, "patch": patch });
        let mut payloads = Vec::new();
        if !resources.is_empty() {
            let mut roles = Map::new();
            for (role, bytes) in resources {
                roles.insert((*role).into(), json!({ "payload": payloads.len() }));
                payloads.push(bytes.to_vec());
            }
            request["resources"] = Value::Object(roles);
        }
        Ok(self.raw(request, payloads)?.0["result"].clone())
    }

    pub fn update(&mut self, reference: &Value, patch: Value) -> Result<Value, EngineError> {
        self.update_with(reference, patch, &[])
    }

    pub fn delete(&mut self, reference: &Value) -> Result<Value, EngineError> {
        Ok(self.call(json!({ "kind": "annotations.delete", "ref": reference }))?["result"].clone())
    }

    /// `doc.apply(change)`: the change's result.
    pub fn apply(&mut self, change: Value) -> Result<Value, EngineError> {
        Ok(self.call(json!({ "kind": "document.apply", "change": change }))?["result"].clone())
    }

    /// `doc.apply({ undoOf })`.
    pub fn undo(&mut self, op_id: &str) -> Result<Value, EngineError> {
        self.apply(json!({ "undoOf": op_id }))
    }

    /// `doc.download()`: the document as an incremental save.
    pub fn download(&mut self) -> Vec<u8> {
        let (_, mut payloads) = self
            .raw(json!({ "kind": "document.saveBuffer", "mode": "incremental" }), Vec::new())
            .expect("save");
        payloads.remove(0)
    }

    /// `doc.downloadLayer()`: the layer as an artifact.
    pub fn download_layer(&mut self) -> Vec<u8> {
        let (_, mut payloads) = self
            .raw(json!({ "kind": "document.saveLayerBuffer" }), Vec::new())
            .expect("save layer");
        payloads.remove(0)
    }

    /// `doc.version()`.
    pub fn version(&mut self) -> Value {
        self.call(json!({ "kind": "document.version" })).expect("version")["version"].clone()
    }

    /// `doc.annotations.export()` of every annotation: its resources.
    pub fn export_resources(&mut self) -> BTreeMap<String, Vec<u8>> {
        let (result, payloads) = self
            .raw(json!({ "kind": "annotations.export", "selection": {} }), Vec::new())
            .expect("export");
        let mut found = BTreeMap::new();
        let resources = result["bundle"]["resources"].as_object().cloned().unwrap_or_default();
        for (id, slot) in resources {
            let index = slot["payload"].as_u64().expect("a payload") as usize;
            found.insert(id, payloads[index].clone());
        }
        found
    }

    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        let kind = if self.layer_name.is_some() { "layer.close" } else { "close" };
        let _ = self.call(json!({ "kind": kind }));
    }

    // ── doc.sync ─────────────────────────────────────────────────────────

    /// Every change `doc` sends from now on. Adding the handler starts the
    /// sync.
    pub fn listen(&mut self) -> Rc<RefCell<Vec<SyncChange>>> {
        let sent: Rc<RefCell<Vec<SyncChange>>> = Rc::default();
        let into = sent.clone();
        self.sync
            .on_change(Box::new(move |change| into.borrow_mut().push(change.clone())))
            .expect("onChange");
        sent
    }

    pub fn snapshot(&mut self) -> Result<SyncSnapshot, EngineError> {
        let mut host = self.engine.host.borrow_mut();
        self.sync.snapshot(&mut host)
    }

    pub fn apply_change(&mut self, change: &SyncChange) -> Result<SyncApplyResult, EngineError> {
        self.apply_input(&SyncChangeInput::Change(change.clone()), &SyncApplyOptions::default())
    }

    pub fn apply_snapshot(
        &mut self,
        snapshot: &SyncSnapshot,
    ) -> Result<SyncApplyResult, EngineError> {
        self.apply_input(&SyncChangeInput::Snapshot(snapshot.clone()), &SyncApplyOptions::default())
    }

    pub fn apply_input(
        &mut self,
        input: &SyncChangeInput,
        options: &SyncApplyOptions,
    ) -> Result<SyncApplyResult, EngineError> {
        let events = self.events.clone();
        let mut host = self.engine.host.borrow_mut();
        self.sync
            .apply(&mut host, input, options, &mut |event| events.borrow_mut().push(event.clone()))
    }

    pub fn key_of(&mut self, reference: &Value) -> Result<Option<SyncKey>, EngineError> {
        let mut host = self.engine.host.borrow_mut();
        self.sync.key_of(&mut host, reference)
    }

    pub fn ref_of(&mut self, key: &SyncKey) -> Result<Option<Value>, EngineError> {
        let mut host = self.engine.host.borrow_mut();
        self.sync.ref_of(&mut host, key)
    }

    /// The key the document shows `reference` under.
    pub fn key_text(&mut self, reference: &Value) -> String {
        let key = self
            .key_of(reference)
            .expect("keyOf")
            .unwrap_or_else(|| panic!("no key for {reference}"));
        encode_sync_key(&key)
    }

    /// The annotation the document shows under `key`.
    pub fn ref_at(&mut self, page: &Value, key: &str) -> Value {
        for annotation in self.list(page) {
            if self.key_text(&annotation["ref"]) == key {
                return annotation["ref"].clone();
            }
        }
        panic!("nothing shows under {key}");
    }

    /// The annotations named `nm`, first.
    pub fn ref_named(&mut self, page: &Value, nm: &str) -> Value {
        self.list(page)
            .into_iter()
            .find(|annotation| annotation["nm"] == nm)
            .unwrap_or_else(|| panic!("no annotation named {nm}"))["ref"]
            .clone()
    }

    /// A page's annotations by key, each ref (its own, its links) named by
    /// its key (`annotationsByKey`).
    pub fn annotations_by_key(&mut self, page: &Value) -> BTreeMap<String, Value> {
        let mut by_key = BTreeMap::new();
        for annotation in self.list(page) {
            let key = self.key_text(&annotation["ref"]);
            assert!(!by_key.contains_key(&key), "two annotations under {key}");
            let keyed = self.keyed_refs(&annotation);
            by_key.insert(key, keyed);
        }
        by_key
    }

    fn keyed_refs(&mut self, value: &Value) -> Value {
        match value {
            Value::Array(items) => {
                Value::Array(items.iter().map(|item| self.keyed_refs(item)).collect())
            }
            Value::Object(map) => {
                let kind = map.get("kind").and_then(Value::as_str);
                if matches!(kind, Some("objectNumber" | "baseIndex"))
                    && map.get("page").is_some_and(|p| !p.is_null())
                {
                    return match self.key_of(value).expect("keyOf") {
                        Some(key) => json!({ "key": encode_sync_key(&key) }),
                        None => json!({ "ref": "without a key" }),
                    };
                }
                Value::Object(
                    map.iter().map(|(name, item)| (name.clone(), self.keyed_refs(item))).collect(),
                )
            }
            other => other.clone(),
        }
    }

    /// What the device shows under `key`, by its key; `None` for nothing.
    pub fn shown_at(&mut self, page: &Value, key: &str) -> Option<Value> {
        self.annotations_by_key(page).remove(key)
    }

    pub fn contents_at(&mut self, page: &Value, key: &str) -> Option<Value> {
        self.shown_at(page, key).and_then(|shown| shown.get("contents").cloned())
    }

    /// Compare the visible records with an independent read of the PDF
    /// (`expectVisibleRecords`).
    pub fn expect_visible_records(&mut self, page: &Value) {
        let mut values: BTreeMap<String, Value> = BTreeMap::new();
        let mut keys: BTreeMap<String, SyncKey> = BTreeMap::new();
        let mut visible: BTreeMap<String, Value> = BTreeMap::new();
        for annotation in self.list(page) {
            let key = self
                .key_of(&annotation["ref"])
                .expect("keyOf")
                .expect("a visible annotation has no sync key");
            let reference = ref_text(&annotation["ref"]);
            values.insert(reference.clone(), annotation.clone());
            keys.insert(reference, key.clone());
            let text = encode_sync_key(&key);
            assert!(!visible.contains_key(&text), "two annotations share {text}");
            visible.insert(text, annotation);
        }
        for record in self.snapshot().expect("snapshot").records {
            let key = encode_sync_key(record.key().expect("a key"));
            let Some(annotation) = visible.get(&key) else { continue };
            let projected = epdf_engine::sync::project_sync_annotation(
                annotation.as_object().expect("an object"),
                &|reference| {
                    keys.get(&ref_text(&serde_json::to_value(reference).unwrap())).cloned()
                },
                &|reference| {
                    values
                        .get(&ref_text(&serde_json::to_value(reference).unwrap()))
                        .and_then(|v| v.as_object().cloned())
                },
            );
            let data = record.data().cloned().map(Value::Object).unwrap_or(Value::Null);
            assert_semantic_eq(&data, &Value::Object(projected), &key);
        }
    }
}

impl Drop for Doc {
    fn drop(&mut self) {
        if let Ok(mut host) = self.engine.host.try_borrow_mut() {
            if self.closed {
                return;
            }
            self.closed = true;
            let kind = if self.layer_name.is_some() { "layer.close" } else { "close" };
            let mut request = json!({ "kind": kind, "docId": self.id });
            if let Some(layer) = &self.layer_name {
                request["layerName"] = json!(layer);
            }
            host.fill_envelope(&mut request);
            let _ = host.call(&request.to_string(), Vec::new());
        }
    }
}

/// An annotation ref as text, to key maps by.
pub fn ref_text(reference: &Value) -> String {
    let page = reference["page"]["objectNumber"].as_u64().unwrap_or_default();
    match reference["kind"].as_str() {
        Some("objectNumber") => format!("o{page}:{}", reference["objectNumber"]),
        _ => format!("b{page}:{}", reference["baseIndex"]),
    }
}

/// Equal as the engine judges a write that changes nothing
/// (`semanticEqual`); a deep compare names what differs.
pub fn assert_semantic_eq(actual: &Value, expected: &Value, label: &str) {
    if !epdf_engine::features::annotation::write::appearance::semantic_equal(
        Some(actual),
        Some(expected),
    ) {
        assert_eq!(actual, expected, "{label}");
    }
}

/// A snapshot in one order: records by key, resources by id.
pub fn sorted_snapshot(snapshot: &SyncSnapshot) -> Value {
    let mut records: Vec<&SyncRecord> = snapshot.records.iter().collect();
    records.sort_by_key(|record| encode_sync_key(record.key().expect("a key")));
    let resources: BTreeMap<&String, &Vec<u8>> = snapshot.resources.iter().collect();
    json!({
        "base": serde_json::to_value(&snapshot.base).unwrap(),
        "records": records.iter().map(|r| r.as_value().clone()).collect::<Vec<_>>(),
        "resources": resources,
    })
}

/// The devices show the same annotations and hold the same records.
pub fn expect_same(docs: &mut [&mut Doc], page: &Value, context: &str) {
    let (first, rest) = docs.split_first_mut().expect("a device");
    let shown = Value::Object(first.annotations_by_key(page).into_iter().collect());
    let records = sorted_snapshot(&first.snapshot().expect("snapshot"));
    for (index, doc) in rest.iter_mut().enumerate() {
        let theirs = Value::Object(doc.annotations_by_key(page).into_iter().collect());
        let their_records = sorted_snapshot(&doc.snapshot().expect("snapshot"));
        let label = format!("{context}, device {}", index + 1);
        assert_semantic_eq(&theirs, &shown, &label);
        assert_semantic_eq(&their_records, &records, &label);
    }
}

/// The record under `key`, if the records hold one.
pub fn record_at<'a>(records: &'a [SyncRecord], key: &str) -> Option<&'a SyncRecord> {
    records.iter().find(|record| record.key().map(encode_sync_key).as_deref() == Some(key))
}

/// A record as JSON.
pub fn json_of(record: Option<&SyncRecord>) -> Value {
    record.map(|r: &SyncRecord| r.as_value().clone()).unwrap_or(Value::Null)
}

/// `iconRect(x, y)`: a note icon's box.
pub fn icon_rect(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y, "width": 20.0, "height": 20.0 })
}

pub fn decode(key: &str) -> SyncKey {
    decode_sync_key(key).expect("a key")
}

/// The code of an error, as text.
pub fn code_of(error: &EngineError) -> EngineErrorCode {
    error.code
}

/// The file the sync tests open, and the key of each annotation it holds
/// (`SyncFile`).
pub struct SyncFile {
    pub bytes: Vec<u8>,
    pub page: Value,
    /// A note named `file-note`.
    pub note: String,
    /// The note's popup, with no name.
    pub note_popup: String,
    /// A reply to the note, named `file-reply`.
    pub reply: String,
    /// A square with no name.
    pub square: String,
}

/// A PDF of `objects`, one per number from 1, the first the catalog
/// (`miniPdf.pdf`).
pub fn mini_pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Root 1 0 R /Size {} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// Make the file the sync tests open: a note with a popup and a reply, and
/// a square, on its first page (`syncFile`).
pub fn sync_file(engine: &Engine) -> SyncFile {
    sync_file_turned(engine, 0)
}

/// [`sync_file`] on a page turned by `rotation`: a nonzero crop origin
/// exposes page and file space errors even after the turn.
pub fn sync_file_turned(engine: &Engine, rotation: u32) -> SyncFile {
    let source = if rotation == 0 {
        test_support::fixture(HELLO)
    } else {
        mini_pdf(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 720 920] /CropBox [30 45 650 850] /Resources << >> >>",
        ])
    };
    let mut doc =
        engine.open("sync-file", Source::Bytes(&source), &as_user("author")).expect("open");
    let page = doc.first_page();
    let note = doc
        .create(&page, json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "contents": "note", "nm": "file-note" }))
        .expect("note");
    doc.create(
        &page,
        json!({ "subtype": "popup", "rect": { "x": 330, "y": 300, "width": 150, "height": 80 },
        "parent": note["annotation"]["ref"], "nm": null }),
    )
    .expect("popup");
    doc.create(
        &page,
        json!({ "subtype": "text", "rect": icon_rect(300.0, 300.0), "contents": "reply",
        "reply": { "to": note["annotation"]["ref"] }, "nm": "file-reply" }),
    )
    .expect("reply");
    doc.create(&page, json!({ "subtype": "square", "rect": { "x": 60, "y": 60, "width": 80, "height": 40 }, "nm": null }))
        .expect("square");
    // The devices must start from the turned PDF. Turning a live copy
    // pauses exchange.
    if rotation != 0 {
        doc.apply(
            json!({ "ops": [{ "type": "pages.rotate", "pages": [page], "rotation": rotation }] }),
        )
        .expect("rotate");
    }
    let bytes = doc.download();
    doc.close();

    let mut copy = engine.open_copy("sync-file", &bytes, "user");
    let layout = copy.call(json!({ "kind": "pages.list" })).expect("pages")["pages"][0].clone();
    assert_eq!(layout["rotation"], json!(rotation), "{layout}");
    if rotation != 0 {
        assert_eq!(
            layout["pdfCropBox"],
            json!({ "left": 30.0, "bottom": 45.0, "right": 650.0, "top": 850.0 })
        );
    }
    let annotations = copy.list(&page);
    let mut of = |find: &dyn Fn(&Value) -> bool| {
        let found = annotations.iter().find(|a| find(a)).expect("an annotation")["ref"].clone();
        copy.key_text(&found)
    };
    let file = SyncFile {
        bytes: bytes.clone(),
        page: page.clone(),
        note: of(&|a| a["subtype"] == "text" && a["nm"] == "file-note"),
        note_popup: of(&|a| a["subtype"] == "popup"),
        reply: of(&|a| a["subtype"] == "text" && a["nm"] == "file-reply"),
        square: of(&|a| a["subtype"] == "square"),
    };
    copy.close();
    file
}

/// One change on its way from one device to another (`SyncMessage`).
#[derive(Debug, Clone)]
pub struct SyncMessage {
    pub from: usize,
    pub to: usize,
    pub change: SyncChange,
}

/// A small seeded generator (mulberry32): a failing run names its seed.
#[derive(Debug, Clone)]
pub struct Random {
    pub seed: u32,
    state: u32,
}

impl Random {
    pub fn new(seed: u32) -> Self {
        Self { seed, state: seed }
    }

    pub fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    pub fn int(&mut self, below: usize) -> usize {
        (self.next() * below as f64).floor() as usize
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }

    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.int(items.len())].clone()
    }
}

/// Whether a device checks who sent the records it applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Trusted,
    Checked,
}

/// Devices whose changes wait for each other device until a test delivers
/// them, in any order, some of them twice (`SyncNetwork`).
pub struct SyncNetwork {
    pub devices: Vec<Doc>,
    pub page: Value,
    /// Changes not yet delivered, oldest first.
    pub pending: Rc<RefCell<Vec<SyncMessage>>>,
    /// Each device's `onChange` output, in order.
    pub sent: Vec<Rc<RefCell<Vec<SyncChange>>>>,
    pub mode: Delivery,
}

/// `identityOf`: device `index`'s user.
pub fn identity_of(index: usize) -> (String, String) {
    (format!("user-{index}"), format!("User {index}"))
}

impl SyncNetwork {
    /// `count` devices, each with the file as `bytes` holds it, each its own
    /// user.
    pub fn open(engine: &Engine, bytes: &[u8], page: &Value, count: usize, mode: Delivery) -> Self {
        let pending: Rc<RefCell<Vec<SyncMessage>>> = Rc::default();
        let mut devices = Vec::new();
        let mut sent = Vec::new();
        for from in 0..count {
            let (user, name) = identity_of(from);
            let mut doc = Doc::opened(engine, "sync-device", Source::Bytes(bytes), &user, &name);
            let mine: Rc<RefCell<Vec<SyncChange>>> = Rc::default();
            let (into, waiting) = (mine.clone(), pending.clone());
            doc.sync
                .on_change(Box::new(move |change| {
                    into.borrow_mut().push(change.clone());
                    for to in 0..count {
                        if to != from {
                            waiting.borrow_mut().push(SyncMessage {
                                from,
                                to,
                                change: change.clone(),
                            });
                        }
                    }
                }))
                .expect("onChange");
            devices.push(doc);
            sent.push(mine);
        }
        Self { devices, page: page.clone(), pending, sent, mode }
    }

    /// A local write on device `index`: what it returns, and the changes its
    /// `onChange` sent for it.
    pub fn edit<T>(
        &mut self,
        index: usize,
        write: impl FnOnce(&mut Doc, &Value) -> T,
    ) -> (T, Vec<SyncChange>) {
        let before = self.sent[index].borrow().len();
        let page = self.page.clone();
        let device = &mut self.devices[index];
        let result = write(device, &page);
        device.expect_visible_records(&page);
        let changes = self.sent[index].borrow()[before..].to_vec();
        (result, changes)
    }

    /// The author a checked delivery from device `from` carries.
    pub fn author_of(&self, from: usize) -> SyncApplyOptions {
        match self.mode {
            Delivery::Trusted => SyncApplyOptions::default(),
            Delivery::Checked => {
                let (user, name) = identity_of(from);
                SyncApplyOptions {
                    author: Some(
                        json!({ "identity": { "userId": user, "displayName": name }, "scope": ["*"] }),
                    ),
                    ..SyncApplyOptions::default()
                }
            }
        }
    }

    /// Deliver the waiting change at `at`, and leave it waiting again when
    /// `again`.
    pub fn deliver(&mut self, at: usize, again: bool) -> Result<SyncApplyResult, EngineError> {
        let message = if again {
            self.pending.borrow()[at].clone()
        } else {
            self.pending.borrow_mut().remove(at)
        };
        self.deliver_message(&message)
    }

    /// Deliver `message`, wherever it waits.
    pub fn deliver_message(
        &mut self,
        message: &SyncMessage,
    ) -> Result<SyncApplyResult, EngineError> {
        let options = self.author_of(message.from);
        let page = self.page.clone();
        let device = &mut self.devices[message.to];
        let result =
            device.apply_input(&SyncChangeInput::Change(message.change.clone()), &options)?;
        device.expect_visible_records(&page);
        Ok(result)
    }

    /// Take every waiting change, oldest first.
    pub fn take_pending(&mut self) -> Vec<SyncMessage> {
        std::mem::take(&mut *self.pending.borrow_mut())
    }

    /// Deliver every change, in an order `random` picks, some twice when
    /// `repeat` says.
    pub fn deliver_all(&mut self, random: &mut Random, repeat: f64) {
        loop {
            let waiting = self.pending.borrow().len();
            if waiting == 0 {
                break;
            }
            let at = random.int(waiting);
            let again = random.chance(repeat);
            self.deliver(at, again).expect("deliver");
        }
    }

    /// Every device shows the same annotations and has the same records.
    pub fn expect_converged(&mut self, context: &str) {
        let page = self.page.clone();
        for device in &mut self.devices {
            device.expect_visible_records(&page);
        }
        let mut docs: Vec<&mut Doc> = self.devices.iter_mut().collect();
        expect_same(&mut docs, &page, context);
    }

    /// What device `index` shows under `key`.
    pub fn shown(&mut self, index: usize, key: &str) -> Option<Value> {
        let page = self.page.clone();
        self.devices[index].shown_at(&page, key)
    }
}

/// A 1x1 red PNG (`tinyPng` is one, written another way).
pub fn tiny_png() -> Vec<u8> {
    make_png(1, 1, [255, 0, 0, 255])
}

/// A minimal valid PNG of one colour (`makePng`).
pub fn make_png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let crc_table: Vec<u32> = (0..256u32)
        .map(|n| {
            let mut c = n;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            c
        })
        .collect();
    let crc32 = |bytes: &[u8]| {
        let mut c = 0xffff_ffffu32;
        for byte in bytes {
            c = crc_table[((c ^ u32::from(*byte)) & 0xff) as usize] ^ (c >> 8);
        }
        c ^ 0xffff_ffff
    };
    let chunk = |kind: &[u8; 4], data: &[u8]| {
        let mut out = Vec::with_capacity(12 + data.len());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[4..]);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut raw = Vec::new();
    for _ in 0..height {
        raw.push(0);
        for _ in 0..width {
            raw.extend_from_slice(&rgba);
        }
    }
    let mut png = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    png.extend(chunk(b"IHDR", &ihdr));
    png.extend(chunk(b"IDAT", &zlib_stored(&raw)));
    png.extend(chunk(b"IEND", &[]));
    png
}

/// `bytes` as a zlib stream of stored blocks: valid, uncompressed.
fn zlib_stored(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> =
        if bytes.is_empty() { vec![&[]] } else { bytes.chunks(65_535).collect() };
    for (index, chunk) in chunks.iter().enumerate() {
        out.push(u8::from(index + 1 == chunks.len()));
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in bytes {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

/// `sha256-<hex>` of `bytes`.
pub fn resource_id(bytes: &[u8]) -> String {
    epdf_engine::features::transfer::bundle::resource_id_of(bytes).expect("sha256")
}
