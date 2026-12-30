//! The 2026-11-30 catch-up's form surface as JavaScript reaches it through
//! `WasmKernel` (CU-C8): a field's `assignment` (#1166, D-1), `placeholder`
//! (#1173), `lockedBy` (#1168) and `takesImage` (#1177); a fill item's
//! `yours`, placeholder and `image` control and a hit's `imageBox` (#1178);
//! `assign`, `canAssign`, the design assignment and its event, `isDesigning`,
//! `getLayerMode`, `listPurposes`, `validateValues`, `prefill` and the
//! plugin's `setButtonImage`, by name, over a stub engine.

use epdf_web::exports::WasmKernel;
use epdf_web::runtime::reset;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::wasm_bindgen_test;

/// A one-page document whose form has `initials`, an empty required text
/// field anyone fills in with a placeholder (widget 101); `photo`, an image
/// field (widget 102); and `approval`, a text field a signature's FieldMDP
/// lock covers (no widget). Every `apply` is pushed onto `globalThis.applied`;
/// a `forms.setButtonImage` is answered with the photo holding a picture,
/// anything else with no items. The session may do anything.
const STUB_ENGINE: &str = r#"
const page = { kind: 'objectNumber', objectNumber: 1 };
const box = { x: 0, y: 0, width: 600, height: 800 };
const pages = { pageCount: 1, labels: [], namedPages: [], pages: [{
  index: 0, ref: page, label: null, size: { width: 600, height: 800 }, rotation: 0, userUnit: 1,
  tabOrder: null, pdfCropBox: { left: 0, bottom: 0, right: 600, top: 800 },
  boxes: { media: box, crop: box, bleed: box, trim: box, art: box } }] };
const widgetRef = (objectNumber) => ({ kind: 'objectNumber', page, objectNumber });
const base = (objectNumber, name, widgets) => ({
  ref: { kind: 'objectNumber', objectNumber }, name, origin: 'acroform',
  readOnly: false, required: false, noExport: false, alternateName: null, mappingName: null,
  defaultValueEntry: { kind: 'none' }, groupId: null, assignment: { kind: 'unassigned' },
  placeholder: null, lockedBy: null, purpose: null, format: null, createdBy: null,
  createdAt: null, importedBy: null,
  widgets: widgets.map((n) => ({ ref: widgetRef(n), objectNumber: n, page })),
});
const text = (value) => ({ valueEntry: value === '' ? { kind: 'none' } : { kind: 'scalar', value },
  kind: 'text', value, defaultValue: '', maxLength: null, multiline: false, password: false,
  comb: false });
const initials = { ...base(1, 'initials', [101]), ...text(''), required: true,
  assignment: { kind: 'anyone' }, placeholder: 'Your initials' };
const photo = (hasImage) => ({ ...base(2, 'photo', [102]), valueEntry: { kind: 'none' },
  kind: 'pushbutton', hasImage, takesImage: true });
const approval = { ...base(3, 'approval', []), ...text('ok'),
  lockedBy: { signatureIndex: 0, source: 'fieldmdp' } };
const row = (objectNumber, field, fieldKind, y) => ({
  subtype: 'widget', ref: widgetRef(objectNumber), page,
  rect: { x: 10, y, width: 100, height: fieldKind === 'text' ? 24 : 100 },
  hidden: false, noView: false, strokeWidth: 1, borderStyle: 'solid', textAlign: 'left',
  field: { kind: 'objectNumber', objectNumber: field }, fieldKind,
  layout: fieldKind === 'pushbutton' ? 'image' : null,
});
globalThis.applied = [];
return {
  open(input) { return Promise.resolve(JSON.stringify(JSON.parse(input).id)); },
  call(doc, path, pon, args) {
    if (path === 'pages.list') return Promise.resolve(JSON.stringify(pages));
    if (path === 'forms.list') return Promise.resolve(JSON.stringify({
      formKind: 'acroform', needsAppearances: false, calculationOrder: [],
      fields: [initials, photo(false), approval],
      widgets: [row(101, 1, 'text', 20), row(102, 2, 'pushbutton', 300)] }));
    if (path === 'apply') {
      const [request, options] = JSON.parse(args);
      globalThis.applied.push(request.ops);
      const meta = { affectedPages: [], cacheDelta: null, opId: options.opId, undoable: true };
      const op = request.ops[0];
      const items = op.type === 'forms.setButtonImage'
        ? [{ type: op.type, field: photo(op.image !== null), widgets: [], meta }] : [];
      return Promise.resolve(JSON.stringify({ items, meta }));
    }
    return Promise.resolve('{"$undefined":true}');
  },
  has() { return false; },
  capabilities() { return '{}'; },
  security(doc, member) {
    if (member === 'passwordPrompt') return '{"state":"none"}';
    if (member === 'identity' || member === 'current') return 'null';
    if (member === 'effectiveScope') return '["*"]';
    if (member === 'fieldRights') return JSON.stringify({ fill: { all: true },
      sign: { all: true }, setGroup: { all: true, groups: [] } });
    return 'true';
  },
  pageIndex() { return 0; },
  lastServerSequence() { return null; },
  subscribe() { return () => {}; },
  destroy() { return Promise.resolve('{"$undefined":true}'); },
};
"#;

fn stub_engine() -> JsValue {
    js_sys::Function::new_no_args(STUB_ENGINE).call0(&JsValue::NULL).unwrap()
}

fn applied() -> Vec<Value> {
    let applied = js_sys::Reflect::get(&js_sys::global(), &"applied".into()).unwrap();
    js_json(&applied)
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|ops| ops.as_array().unwrap().clone())
        .collect()
}

/// A `call_js` that logs `[id, argsJson]` into `log` and answers `undefined`.
fn call_js(log: &js_sys::Array) -> js_sys::Function {
    let make = js_sys::Function::new_with_args(
        "log",
        "return (id, args) => { log.push([id, args]); return undefined; };",
    );
    make.call1(&JsValue::NULL, log).unwrap().into()
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// A JavaScript value as JSON; `undefined` as `null`.
fn js_json(value: &JsValue) -> Value {
    js_sys::JSON::stringify(value).unwrap().as_string().map_or(Value::Null, |text| parse(&text))
}

fn ref_of(capability: &Value, member: &str) -> u32 {
    capability[member]["$ref"].as_u64().unwrap_or_else(|| panic!("{member}: {capability}")) as u32
}

/// Call a member; the outcome as JSON.
fn invoke(kernel: &WasmKernel, form: &Value, member: &str, args: Value) -> Value {
    parse(&kernel.invoke_ref(ref_of(form, member), args.to_string()).unwrap())
}

/// Call a member that answers a promise; what it resolves.
async fn settle(kernel: &WasmKernel, form: &Value, member: &str, args: Value) -> Value {
    let outcome = invoke(kernel, form, member, args);
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("{member}: {outcome}")) as u32;
    js_json(&JsFuture::from(kernel.promise(id).unwrap()).await.unwrap())
}

async fn form_kernel(log: &js_sys::Array) -> (WasmKernel, Value) {
    reset();
    let plugins = json!([
        { "factory": "interaction" },
        { "factory": "form-current", "config": { "validation": "none" } },
    ])
    .to_string();
    let release = js_sys::Function::new_no_args("");
    let kernel =
        WasmKernel::new(&plugins, stub_engine(), call_js(log), release, None, None, None, None)
            .unwrap();
    JsFuture::from(kernel.start()).await.unwrap();
    let documents = parse(&kernel.documents());
    let outcome = parse(
        &kernel.invoke_ref(ref_of(&documents, "open"), r#"[{"id":"doc-1"}]"#.into()).unwrap(),
    );
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("open: {outcome}")) as u32;
    JsFuture::from(kernel.promise(id).unwrap()).await.unwrap();
    let form = parse(&kernel.capability("form".into(), None).unwrap());
    settle(&kernel, &form, "refresh", json!([])).await;
    (kernel, form)
}

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 1 })
}

fn field(object_number: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": object_number })
}

#[wasm_bindgen_test]
async fn a_field_reads_its_assignment_placeholder_lock_and_image_and_fills_as_such() {
    let log = js_sys::Array::new();
    let (kernel, form) = form_kernel(&log).await;
    let initials = invoke(&kernel, &form, "get", json!([field(1)]))["returned"].clone();
    assert_eq!(initials["assignment"], json!({ "kind": "anyone" }), "{initials}");
    assert_eq!(initials["placeholder"], "Your initials");
    assert_eq!(initials["lockedBy"], Value::Null);
    let photo = invoke(&kernel, &form, "get", json!([field(2)]))["returned"].clone();
    assert_eq!(photo["takesImage"], true, "{photo}");
    let approval = invoke(&kernel, &form, "get", json!([field(3)]))["returned"].clone();
    assert_eq!(approval["lockedBy"], json!({ "signatureIndex": 0, "source": "fieldmdp" }));
    let items = invoke(&kernel, &form, "listWidgets", json!([page()]))["returned"].clone();
    let text = &items[0];
    assert_eq!(text["assignment"], json!({ "kind": "anyone" }), "{items}");
    assert_eq!((&text["yours"], &text["empty"]), (&json!(true), &json!(true)));
    assert_eq!(text["placeholder"], "Your initials");
    assert_eq!(text["placeholderAlign"], "left");
    assert_eq!(text["accent"]["color"], "#0891b2");
    let image = &items[1];
    assert_eq!((&image["control"], &image["hasImage"]), (&json!("image"), &json!(false)));
    let hit = invoke(&kernel, &form, "getWidgetAt", json!([page(), { "x": 50, "y": 350 }]));
    assert_eq!(hit["returned"]["imageBox"], true, "{hit}");
    let hit = invoke(&kernel, &form, "getWidgetAt", json!([page(), { "x": 50, "y": 30 }]));
    assert_eq!(hit["returned"]["imageBox"], false, "{hit}");
}

#[wasm_bindgen_test]
async fn fields_are_assigned_and_the_design_assignment_is_set_and_announced() {
    let log = js_sys::Array::new();
    let (kernel, form) = form_kernel(&log).await;
    let anyone = json!({ "kind": "anyone" });
    assert_eq!(invoke(&kernel, &form, "canAssign", json!([anyone]))["returned"], true);
    assert_eq!(
        invoke(&kernel, &form, "getDesignAssignment", json!([]))["returned"],
        json!({ "kind": "unassigned" })
    );
    invoke(&kernel, &form, "onDesignGroupChanged", json!([{ "$fn": "js:design" }]));
    invoke(&kernel, &form, "setDesignAssignment", json!([anyone]));
    assert_eq!(invoke(&kernel, &form, "getDesignAssignment", json!([]))["returned"], anyone);
    let call: js_sys::Array = log.get(0).into();
    assert_eq!(call.get(0).as_string().unwrap(), "design");
    assert_eq!(
        parse(&call.get(1).as_string().unwrap()),
        json!([{ "groupId": null, "assignment": anyone }])
    );
    let group = json!({ "kind": "group", "groupId": "dana" });
    let assigned = settle(&kernel, &form, "assign", json!([[field(1)], group])).await;
    assert_eq!(assigned["fields"][0]["name"], "initials", "{assigned}");
    assert_eq!(
        applied(),
        [json!({ "type": "forms.update", "field": field(1), "patch": { "assignment": group } })]
    );
}

#[wasm_bindgen_test]
async fn the_layer_mode_purposes_and_value_checks_answer() {
    let log = js_sys::Array::new();
    let (kernel, form) = form_kernel(&log).await;
    assert_eq!(invoke(&kernel, &form, "isDesigning", json!([]))["returned"], false);
    assert_eq!(invoke(&kernel, &form, "getLayerMode", json!([]))["returned"], "fill");
    let purposes = invoke(&kernel, &form, "listPurposes", json!([]))["returned"].clone();
    assert_eq!(purposes.as_array().map(Vec::len), Some(7), "{purposes}");
    assert_eq!(purposes[1]["id"], "email");
    let checked = settle(&kernel, &form, "validateValues", json!([])).await;
    assert_eq!(checked["valid"], false, "{checked}");
    assert_eq!(checked["missing"][0]["name"], "initials");
    assert_eq!(checked["required"][0]["name"], "initials");
    assert_eq!(checked["invalid"], json!([]));
    let prefilled = settle(&kernel, &form, "prefill", json!([])).await;
    assert_eq!(prefilled["applied"], json!([]), "{prefilled}");
}

#[wasm_bindgen_test]
async fn an_image_field_takes_a_picture_through_the_plugin() {
    let log = js_sys::Array::new();
    let (kernel, form) = form_kernel(&log).await;
    let png = json!({ "source": { "$bytes": "iVBORw==" } });
    let result = settle(&kernel, &form, "setButtonImage", json!([field(2), png])).await;
    assert_eq!(result["field"]["hasImage"], true, "{result}");
    assert_eq!(
        applied(),
        [json!({ "type": "forms.setButtonImage", "field": field(2),
            "image": { "$bytes": "iVBORw==" } })]
    );
}
