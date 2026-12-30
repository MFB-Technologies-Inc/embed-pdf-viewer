//! The 2026-12-01 catch-up's browser surface as JavaScript reaches it
//! through `WasmKernel` (CU-C7): the form plugin's `repeat` and `canRepeat`
//! (#1190, D-1) and a checkbox or radio row's `hasValuesList`, and the
//! signature plugin's `sign`, `finish` and `canFinish` (#1187, D-2), by name, over a
//! stub engine.

use epdf_web::exports::WasmKernel;
use epdf_web::runtime::reset;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::wasm_bindgen_test;

/// A three-page document whose form has `name`, a text field on page 1
/// (widget 101); `sign_here`, an unsigned signature field on page 1 (widget
/// 102); and `choice`, a radio group that names its values in a list (`/Opt`,
/// widget 103). Every `apply` is pushed onto `globalThis.applied`; a
/// `forms.repeat` as boxes onto pages 2 and 3 is answered as the engine
/// answers it (widgets 201 and 202), anything else with no items. With
/// `globalThis.signing` set, the engine reads signatures and lists
/// `sign_here` unsigned; without, it has no signature support. With
/// `globalThis.marked` set, `sign_here`'s widget holds a mark. Every engine
/// call's path is pushed onto `globalThis.calls`. A held `apply` records
/// its ops before waiting for `globalThis.answerApply()`. Object-number
/// reservations hand out numbers starting at 20.
const STUB_ENGINE: &str = r#"
const pageRef = (n) => ({ kind: 'objectNumber', objectNumber: n });
const box = { x: 0, y: 0, width: 600, height: 800 };
const pages = { pageCount: 3, labels: [], namedPages: [], pages: [1, 2, 3].map((n, index) => ({
  index, ref: pageRef(n), label: null, size: { width: 600, height: 800 }, rotation: 0, userUnit: 1,
  tabOrder: null, pdfCropBox: { left: 0, bottom: 0, right: 600, top: 800 },
  boxes: { media: box, crop: box, bleed: box, trim: box, art: box } })) };
const widgetRef = (objectNumber, page) => ({ kind: 'objectNumber', page: pageRef(page), objectNumber });
const base = (objectNumber, name, widgets) => ({
  ref: { kind: 'objectNumber', objectNumber }, name, origin: 'acroform',
  readOnly: false, required: false, noExport: false, alternateName: null, mappingName: null,
  defaultValueEntry: { kind: 'none' }, groupId: null, assignment: { kind: 'unassigned' },
  placeholder: null, lockedBy: null, purpose: null, format: null, createdBy: null,
  createdAt: null, importedBy: null,
  widgets: widgets.map(([n, page]) => ({ ref: widgetRef(n, page), objectNumber: n, page: pageRef(page) })),
});
const name = (widgets) => ({ ...base(1, 'name', widgets), valueEntry: { kind: 'none' },
  kind: 'text', value: '', defaultValue: '', maxLength: null, multiline: false, password: false,
  comb: false });
const sign = { ...base(2, 'sign_here', [[102, 1]]), valueEntry: { kind: 'none' }, kind: 'signature' };
const choice = { ...base(3, 'choice', [[103, 1]]), valueEntry: { kind: 'none' }, kind: 'radio',
  value: 'Off', radiosInUnison: false, noToggleToOff: false, hasValuesList: true };
const row = (objectNumber, field, fieldKind, page, y) => ({
  subtype: 'widget', ref: widgetRef(objectNumber, page), page: pageRef(page),
  rect: { x: 10, y, width: 100, height: 24 },
  hidden: false, noView: false, strokeWidth: 1, borderStyle: 'solid', textAlign: 'left',
  field: { kind: 'objectNumber', objectNumber: field }, fieldKind,
  ...(fieldKind === 'signature' && globalThis.marked === true ? { hasMark: true } : {}),
});
globalThis.applied = [];
globalThis.calls = [];
const held = [];
let next = 20;
return {
  open(input) { return Promise.resolve(JSON.stringify(JSON.parse(input).id)); },
  call(doc, path, pon, args) {
    globalThis.calls.push(path);
    if (path === 'pages.list') return Promise.resolve(JSON.stringify(pages));
    if (path === 'signatures.list') return Promise.resolve(JSON.stringify({
      signatures: [{ index: 0, field: { kind: 'objectNumber', objectNumber: 2 },
        fieldName: 'sign_here', signed: false, widget: widgetRef(102, 1) }],
      versions: [], protection: null }));
    if (path === 'forms.list') return Promise.resolve(JSON.stringify({
      formKind: 'acroform', needsAppearances: false, calculationOrder: [],
      fields: [name([[101, 1]]), sign, choice],
      widgets: [row(101, 1, 'text', 1, 20), row(102, 2, 'signature', 1, 100),
        row(103, 3, 'radio', 1, 200)] }));
    if (path === 'objectNumbers.reserve') {
      for (let i = 0; i < JSON.parse(args)[0]; i++) held.push(next++);
      return Promise.resolve('{"$undefined":true}');
    }
    if (path === 'apply') {
      const [request, options] = JSON.parse(args);
      globalThis.applied.push(request.ops);
      const meta = { affectedPages: [], cacheDelta: null, opId: options.opId, undoable: true };
      const op = request.ops[0];
      const items = op.type === 'forms.repeat'
        ? [{ type: op.type, as: 'boxes', fields: [name([[101, 1], [201, 2], [202, 3]])],
            widgets: [row(201, 1, 'text', 2, 20), row(202, 1, 'text', 3, 20)], dropped: [], meta }]
        : [];
      const answer = JSON.stringify({ items, meta });
      if (globalThis.holdApply === true) {
        return new Promise((resolve) => {
          globalThis.answerApply = () => resolve(answer);
          globalThis.applyAsked();
        });
      }
      return Promise.resolve(answer);
    }
    return Promise.resolve('{"$undefined":true}');
  },
  heldObjectNumbers() { return held.length; },
  takeObjectNumber() { return held.length ? held.shift() : null; },
  has(doc, name) { return globalThis.signing === true && name === 'signatures'; },
  capabilities() { return '{}'; },
  security(doc, member) {
    if (member === 'passwordPrompt') return '{"state":"none"}';
    if (member === 'identity' || member === 'current') return 'null';
    if (member === 'effectiveScope') return '["*"]';
    if (member === 'fieldRights') return JSON.stringify({ fill: { all: true },
      sign: { all: true }, setGroup: { all: true, groups: [] } });
    return 'true';
  },
  pageIndex(doc, pon) { return pon - 1; },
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

/// A `call_js` that logs `[id, argsJson]` into `log` and answers `undefined`;
/// while `globalThis.holdKey` is set, it answers a promise that
/// `globalThis.answerKey` settles instead (a key function asking for a PIN).
fn call_js(log: &js_sys::Array) -> js_sys::Function {
    let make = js_sys::Function::new_with_args(
        "log",
        "return (id, args) => { log.push([id, args]); \
         if (globalThis.holdKey === true) \
           return new Promise((resolve) => { globalThis.answerKey = resolve; globalThis.keyAsked(); }); \
         return undefined; };",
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

async fn form_kernel(log: &js_sys::Array) -> (WasmKernel, Value, Value) {
    kernel_with(log, false).await
}

async fn kernel_with(log: &js_sys::Array, signing: bool) -> (WasmKernel, Value, Value) {
    reset();
    let global = js_sys::global();
    js_sys::Reflect::set(&global, &"signing".into(), &signing.into()).unwrap();
    js_sys::Reflect::set(&global, &"marked".into(), &signing.into()).unwrap();
    js_sys::Reflect::set(&global, &"holdKey".into(), &false.into()).unwrap();
    js_sys::Reflect::set(&global, &"holdApply".into(), &false.into()).unwrap();
    let plugins = json!([
        { "factory": "interaction" },
        { "factory": "form-current", "config": { "validation": "none" } },
        { "factory": "signature" },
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
    let signature = parse(&kernel.capability("signature".into(), None).unwrap());
    (kernel, form, signature)
}

fn page(n: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

fn field(object_number: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": object_number })
}

/// What a promise member rejects with: the `$error` the kernel hands back.
async fn rejection(kernel: &WasmKernel, cap: &Value, member: &str, args: Value) -> Value {
    let outcome = invoke(kernel, cap, member, args);
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("{member}: {outcome}")) as u32;
    let error = JsFuture::from(kernel.promise(id).unwrap()).await.expect_err(member);
    js_json(&error)["$error"].clone()
}

#[wasm_bindgen_test]
async fn a_radio_row_reads_has_values_list_and_only_a_field_on_a_page_that_is_no_signature_repeats()
{
    let log = js_sys::Array::new();
    let (kernel, form, _) = form_kernel(&log).await;
    let choice = invoke(&kernel, &form, "get", json!([field(3)]))["returned"].clone();
    assert_eq!(choice["hasValuesList"], true, "{choice}");
    assert_eq!(invoke(&kernel, &form, "canRepeat", json!([field(1)]))["returned"], true);
    assert_eq!(invoke(&kernel, &form, "canRepeat", json!([field(2)]))["returned"], false);
    assert_eq!(invoke(&kernel, &form, "canRepeat", json!([field(99)]))["returned"], false);
    let refused = rejection(&kernel, &form, "repeat", json!([field(2), { "pages": "all" }])).await;
    assert_eq!(refused["code"], "invalid-input", "{refused}");
    assert!(applied().is_empty());
}

#[wasm_bindgen_test]
async fn a_field_repeats_onto_every_page_as_one_forms_repeat_op() {
    let log = js_sys::Array::new();
    let (kernel, form, _) = form_kernel(&log).await;
    let result =
        settle(&kernel, &form, "repeat", json!([field(1), { "pages": "all", "as": "boxes" }]))
            .await;
    assert_eq!(
        applied(),
        [json!({ "type": "forms.repeat", "field": field(1), "pages": "all", "as": "boxes" })]
    );
    assert_eq!(result["fields"][0]["widgets"].as_array().map(Vec::len), Some(3), "{result}");
    assert_eq!(result["widgets"].as_array().map(Vec::len), Some(2), "{result}");
    assert_eq!(result["widgets"][0]["page"], page(2));
    assert_eq!(result["dropped"], json!([]));
    // A page list goes as the pages' refs; `as` left out lets the field say.
    settle(&kernel, &form, "repeat", json!([field(1), { "pages": [page(2), 2] }])).await;
    assert_eq!(
        applied()[1],
        json!({ "type": "forms.repeat", "field": field(1), "pages": [page(2), page(3)] })
    );
    let refused =
        rejection(&kernel, &form, "repeat", json!([field(1), { "pages": "all", "as": "both" }]))
            .await;
    assert_eq!(refused["code"], "invalid-input", "{refused}");
}

#[wasm_bindgen_test]
async fn finish_has_no_field_to_sign_without_the_engines_signatures() {
    let log = js_sys::Array::new();
    let (kernel, _, signature) = form_kernel(&log).await;
    assert_eq!(invoke(&kernel, &signature, "canFinish", json!([]))["returned"], false);
    let refused = rejection(&kernel, &signature, "finish", json!([])).await;
    assert_eq!(refused["code"], "not-found", "{refused}");
    assert!(applied().is_empty());
}

#[wasm_bindgen_test]
async fn finish_picks_the_unsigned_field_and_asks_for_a_key_before_it_writes() {
    let log = js_sys::Array::new();
    let (kernel, _, signature) = kernel_with(&log, true).await;
    settle(&kernel, &signature, "refresh", json!([])).await;
    assert_eq!(invoke(&kernel, &signature, "canFinish", json!([]))["returned"], true);
    let refused = rejection(&kernel, &signature, "finish", json!([{}])).await;
    assert_eq!(refused["code"], "invalid-input", "{refused}");
    assert!(refused["message"].as_str().unwrap_or_default().contains("no key"), "{refused}");
    assert!(applied().is_empty());
}

fn engine_calls() -> Vec<String> {
    let calls = js_sys::Reflect::get(&js_sys::global(), &"calls".into()).unwrap();
    serde_json::from_value(js_json(&calls)).unwrap()
}

/// A promise that resolves when JavaScript calls `globalThis[name]()`.
fn asked(name: &str) -> js_sys::Promise {
    js_sys::Function::new_with_args(
        "name",
        "return new Promise((resolve) => { globalThis[name] = resolve; });",
    )
    .call1(&JsValue::NULL, &name.into())
    .unwrap()
    .unchecked_into()
}

/// Wait for the call to reach a held request.
async fn run_until(asked: &js_sys::Promise, call: &js_sys::Promise) {
    let race = js_sys::Function::new_with_args(
        "asked, call",
        "const early = (outcome) => ({ early: outcome }); \
         return Promise.race([asked, call.then(early, early)]);",
    );
    let ran = race.call2(&JsValue::NULL, asked, call).unwrap();
    let ran = JsFuture::from(js_sys::Promise::from(ran)).await.unwrap();
    assert!(ran.is_undefined(), "call settled before it asked for the reply: {}", js_json(&ran));
}

async fn settled_within_two_seconds(call: &js_sys::Promise) -> Value {
    let settle = js_sys::Function::new_with_args(
        "call",
        "return Promise.race([ \
           call.then((value) => ({ resolved: value }), (error) => ({ rejected: error })), \
           new Promise((resolve) => setTimeout(() => resolve({ pending: true }), 2000)), \
         ]);",
    );
    let settled = settle.call1(&JsValue::NULL, call).unwrap();
    js_json(&JsFuture::from(js_sys::Promise::from(settled)).await.unwrap())
}

fn answer_key() {
    let answer: js_sys::Function =
        js_sys::Reflect::get(&js_sys::global(), &"answerKey".into()).unwrap().into();
    let port = js_sys::JSON::parse(r#"{"kind":"cms","sign":{"$fn":"js:sign"}}"#).unwrap();
    answer.call1(&JsValue::NULL, &port).unwrap();
}

/// The proxy takes a caller's `signal` out of `finish`'s arguments and
/// aborts the returned promise when it fires (`packages/core-wasm/src/proxy.ts`).
/// That abort reaches the plugin's signal: a finish cancelled while its key
/// function is still asking rejects `operation-cancelled` and signs nothing,
/// even when the key arrives afterwards.
#[wasm_bindgen_test]
async fn a_finish_aborted_while_the_key_is_asked_for_seals_nothing() {
    let log = js_sys::Array::new();
    let (kernel, _, signature) = kernel_with(&log, true).await;
    settle(&kernel, &signature, "refresh", json!([])).await;
    assert_eq!(invoke(&kernel, &signature, "canFinish", json!([]))["returned"], true);
    let global = js_sys::global();
    js_sys::Reflect::set(&global, &"holdKey".into(), &true.into()).unwrap();
    let key_asked = asked("keyAsked");
    let from = engine_calls().len();
    let outcome =
        invoke(&kernel, &signature, "finish", json!([{ "signingKey": { "$fn": "js:pin" } }]));
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("finish: {outcome}")) as u32;
    let promise = kernel.promise(id).unwrap();
    run_until(&key_asked, &promise).await;
    kernel.abort_promise(id, None).unwrap();
    answer_key();
    let settled = settled_within_two_seconds(&promise).await;
    let error = settled["rejected"]["$error"].clone();
    assert_eq!(error["code"], "operation-cancelled", "{settled}");
    let calls = engine_calls()[from..].to_vec();
    assert!(
        calls.iter().all(|path| path == "signatures.list" || !path.starts_with("signatures.")),
        "nothing prepared or signed: {calls:?}"
    );
    assert!(applied().is_empty(), "{:?}", applied());
    assert_eq!(invoke(&kernel, &signature, "canFinish", json!([]))["returned"], true);
}

/// A sign cancelled while its key function asks rejects
/// `operation-cancelled` and signs nothing, even when the key arrives.
#[wasm_bindgen_test]
async fn a_sign_aborted_while_the_key_is_asked_for_seals_nothing() {
    let log = js_sys::Array::new();
    let (kernel, _, signature) = kernel_with(&log, true).await;
    settle(&kernel, &signature, "refresh", json!([])).await;
    js_sys::Reflect::set(&js_sys::global(), &"holdKey".into(), &true.into()).unwrap();
    let key_asked = asked("keyAsked");
    let from = engine_calls().len();
    let outcome = invoke(
        &kernel,
        &signature,
        "sign",
        json!([{ "field": field(2), "signingKey": { "$fn": "js:pin" } }]),
    );
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("sign: {outcome}")) as u32;
    let promise = kernel.promise(id).unwrap();
    run_until(&key_asked, &promise).await;
    kernel.abort_promise(id, None).unwrap();
    answer_key();
    let settled = settled_within_two_seconds(&promise).await;
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    let calls = engine_calls()[from..].to_vec();
    assert!(
        calls.iter().all(|path| path == "signatures.list" || !path.starts_with("signatures.")),
        "nothing prepared or signed: {calls:?}"
    );
    assert!(applied().is_empty(), "{:?}", applied());
}

/// Aborts a form call after its operation has reached the engine.
async fn abort_while_engine_answers(member: &str, arguments: Value) -> Value {
    let log = js_sys::Array::new();
    let (kernel, form, _) = form_kernel(&log).await;
    let global = js_sys::global();
    js_sys::Reflect::set(&global, &"holdApply".into(), &true.into()).unwrap();
    let apply_asked = asked("applyAsked");
    let outcome = invoke(&kernel, &form, member, arguments);
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("{member}: {outcome}")) as u32;
    let promise = kernel.promise(id).unwrap();
    run_until(&apply_asked, &promise).await;
    kernel.abort_promise(id, None).unwrap();
    let answer: js_sys::Function =
        js_sys::Reflect::get(&global, &"answerApply".into()).unwrap().into();
    answer.call0(&JsValue::NULL).unwrap();
    settled_within_two_seconds(&promise).await
}

/// A repeat cancelled while the engine answers rejects `operation-cancelled`.
/// The op already went, as in `packages/plugin/form/src/write/fields.ts:380-386`.
#[wasm_bindgen_test]
async fn a_repeat_aborted_while_the_engine_answers_rejects_cancelled() {
    let settled =
        abort_while_engine_answers("repeat", json!([field(1), { "pages": "all", "as": "boxes" }]))
            .await;
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    assert_eq!(applied().len(), 1, "the op still reached the engine");
}

/// Duplicate stages its copy before waiting on the signal
/// (`packages/plugin/form/src/write/fields.ts:319-323`).
#[wasm_bindgen_test]
async fn a_duplicate_aborted_while_the_engine_answers_rejects_cancelled() {
    let settled = abort_while_engine_answers("duplicate", json!([[field(1)], {}])).await;
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    assert_eq!(applied()[0]["type"], "forms.copy");
}

/// Widget duplicate stages its copy before waiting on the signal
/// (`packages/plugin/form/src/write/fields.ts:331-334`).
#[wasm_bindgen_test]
async fn a_widget_duplicate_aborted_while_the_engine_answers_rejects_cancelled() {
    let widget = json!({ "kind": "objectNumber", "page": page(1), "objectNumber": 101 });
    let settled = abort_while_engine_answers("duplicateWidgets", json!([[widget], {}])).await;
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    assert!(!applied().is_empty(), "the copy still reached the engine");
}
