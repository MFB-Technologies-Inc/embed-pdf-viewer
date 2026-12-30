//! What a JavaScript app gives the viewer in place of the viewer's own way,
//! and the page's own way: the host's `platform` and `printer`
//! (`createKernel({ platform, printer })`), and the app's `openUri`,
//! `saveFile`, `pickFile`, `alert`, `printer` and `fetch`, which are settings.
//!
//! Each crosses as one `{"$fn": "js:<id>"}`, its pin
//! (`packages/core-wasm/src/app-functions.ts`): one function per value the app
//! gives, so the same value crosses under the same name while the kernel holds
//! it. An object, a platform or a printer, is one pin called with the name of
//! the member it asks for first. The pin turns what crosses into what the app
//! expects: a `{"$file"}` into a `File`, a sheet's picture into a `Blob`.
//!
//! A file on its way in or out is the kernel's
//! [`PlatformFile`](epdf_kernel::platform::PlatformFile). JavaScript hands the
//! `$host` of one it got back as it decodes it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_kernel::app_functions::{AppFunction, AppFunctions};
use epdf_kernel::bytes::release_host;
use epdf_kernel::fetch::HostFetch;
use epdf_kernel::platform::{HostPlatform, PickFileRequest, PickedFile, SaveFile, Unwaited};
use epdf_kernel::print::{HostPrinter, PrintSheet, StageOptions, StagedPrint};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Kernel, Promise};
use plugin_conformance::platform::{app_function, file_to_json, picked, request_to_json, unwaited};
use plugin_conformance::{Answer, Callback, Harness, Outcome};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::fetch::JsFetch;
use crate::runtime::error_to_js;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(prefix: &str, error: &JsValue);
}

/// The pin at `name` of `spec`, held.
pub fn pin_at(spec: &Value, name: &str, h: &Harness) -> Option<Callback> {
    spec.get(name).filter(|pin| pin.get("$fn").is_some()).map(|pin| h.callback(pin))
}

/// An answer as the promise an `async` caller awaits.
fn answered(answer: Answer) -> Promise<Value> {
    match answer {
        Answer::Returns(value) => Promise::resolved(value),
        Answer::Throws(error) => Promise::rejected(error),
        Answer::Promise(promise) => promise,
    }
}

/// What `answer` returned at once. One that threw is reported, and answers
/// nothing: the kernel asks where nothing can fail.
fn at_once(answer: Answer) -> Value {
    match answer {
        Answer::Returns(value) => value,
        Answer::Throws(error) => {
            console_error("[kernel]", &error_to_js(&error));
            Value::Null
        }
        Answer::Promise(_) => Value::Null,
    }
}

// ── the host ──────────────────────────────────────────────────────────────────

/// `createKernel({ platform })`.
pub struct JsPlatform(pub Callback);

impl JsPlatform {
    fn call(&self, member: &str, args: impl IntoIterator<Item = Value>) -> Answer {
        self.0.call(std::iter::once(json!(member)).chain(args).collect())
    }

    /// Whether the host has the optional `member` now.
    fn has(&self, member: &str) -> bool {
        at_once(self.call("has", [json!(member)])) == json!(true)
    }
}

impl HostPlatform for JsPlatform {
    fn address_of(&self, uri: &str) -> Option<String> {
        at_once(self.call("addressOf", [json!(uri)])).as_str().map(str::to_owned)
    }

    fn open_uri(&self, address: &str) -> Option<Unwaited> {
        Some(unwaited(self.call("openUri", [json!(address)])))
    }

    // PERF: a document the kernel saves crosses twice, as text: the engine's bytes come in as
    // base64 in the canonical JSON, and go back out the same way here. Held on the JavaScript
    // side as a `$host`, as a picked file is, they would not cross at all.
    fn save_file(&self) -> Option<SaveFile> {
        let pin = self.0.clone();
        Some(Rc::new(move |file, _| {
            answered(pin.call(vec![json!("saveFile"), file_to_json(&file)])).convert(|_| Ok(()))
        }))
    }

    fn pick_file(&self, request: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
        self.has("pickFile").then(|| picked(self.call("pickFile", [request_to_json(&request)])))
    }

    fn alert(&self, message: &str, _title: Option<&str>) -> Option<Unwaited> {
        // A host without it shows none, which is no error: upstream's says nothing either.
        self.has("alert").then(|| unwaited(self.call("alert", [json!(message)])))
    }
}

// ── the printer ───────────────────────────────────────────────────────────────

/// A `HostPrinter` of JavaScript: the host's, or the app's. Its members are
/// read at each call.
pub struct JsPrinter {
    pin: Callback,
    harness: Harness,
}

impl JsPrinter {
    pub fn new(pin: Callback, harness: &Harness) -> Self {
        JsPrinter { pin, harness: harness.clone() }
    }

    fn ask(&self, member: &str) -> Value {
        at_once(self.pin.call(vec![json!(member)]))
    }

    fn staged(
        &self,
        member: &str,
        what: Value,
        options: &StageOptions,
    ) -> Promise<Rc<dyn StagedPrint>> {
        let mut stage = json!({ "name": options.name });
        if let Some(signal) = &options.signal {
            if let Some(reason) = signal.reason() {
                stage["aborted"] = json!({ "reason": given_reason(&reason) });
            }
            stage["onAbort"] = on_abort(&self.harness, signal);
        }
        let h = self.harness.clone();
        answered(self.pin.call(vec![json!(member), what, stage])).convert(move |staged| {
            let member = |name: &str| {
                pin_at(staged, name, &h).ok_or_else(|| {
                    Error::named("TypeError", format!("staged.{name} is not a function"))
                })
            };
            let staged = JsStaged { print: member("print")?, destroy: member("destroy")? };
            Ok(Rc::new(staged) as Rc<dyn StagedPrint>)
        })
    }
}

/// What the app aborted a call with: the call's signal aborts with an error
/// that has it as `reason` (`with_call_signal`).
fn given_reason(error: &Error) -> Value {
    error.member("reason").cloned().unwrap_or_else(|| error.to_canonical())
}

/// `signal` as a ref that calls the function it is given once it aborts, with
/// the reason. The listener has no hold on the signal that keeps it: one that
/// never aborts would never let go of either.
fn on_abort(h: &Harness, signal: &AbortSignal) -> Value {
    let (harness, signal) = (h.clone(), signal.clone());
    h.register_fn(Rc::new(move |args: Vec<Value>| {
        let Some(spec) = args.first().filter(|spec| spec.get("$fn").is_some()) else {
            return Outcome::undefined();
        };
        let listener = harness.callback(spec);
        let tell = move |error: &Error| {
            let _ = listener.call(vec![given_reason(error)]);
        };
        match signal.reason() {
            Some(error) => tell(&error),
            None => {
                signal.on_abort(Rc::new(tell));
            }
        }
        Outcome::undefined()
    }))
}

impl HostPrinter for JsPrinter {
    fn needs_tap(&self) -> bool {
        self.ask("needsTap") == json!(true)
    }

    fn stage(
        &self,
        sheets: Vec<PrintSheet>,
        options: StageOptions,
    ) -> Promise<Rc<dyn StagedPrint>> {
        let pages: Vec<_> = sheets
            .iter()
            .map(|s| json!({ "image": s.image, "widthPt": s.width_pt, "heightPt": s.height_pt }))
            .collect();
        // The pin calls it once it has read each picture into a `Blob` of its own.
        let sheets = RefCell::new(sheets);
        let on_read = self.harness.register_fn(Rc::new(move |_| {
            sheets.take().iter().for_each(|sheet| release_host(&sheet.image));
            Outcome::undefined()
        }));
        self.staged("stage", json!({ "pages": pages, "onRead": on_read }), &options)
    }

    fn prints_pdf(&self) -> bool {
        self.ask("printsPdf") == json!(true)
    }

    fn stage_pdf(&self, pdf: Value, options: StageOptions) -> Promise<Rc<dyn StagedPrint>> {
        self.staged("stagePdf", pdf, &options)
    }

    fn followed(&self) -> Option<Rc<dyn HostPrinter>> {
        let now = self.ask("followed");
        now.get("$fn")?;
        Some(Rc::new(JsPrinter::new(self.harness.callback(&now), &self.harness)))
    }
}

struct JsStaged {
    print: Callback,
    destroy: Callback,
}

impl StagedPrint for JsStaged {
    fn print(&self) -> Promise<()> {
        answered(self.print.call(Vec::new())).convert(|_| Ok(()))
    }

    fn dispose(&self) {
        let _ = at_once(self.destroy.call(Vec::new()));
    }
}

// ── the app's functions ───────────────────────────────────────────────────────

/// The settings that hold a function of the app's.
const SETTINGS: [&str; 6] = ["openUri", "saveFile", "pickFile", "alert", "printer", "fetch"];

/// One function JavaScript has given the kernel: its pin's name and its
/// setting (what makes it the same function when it crosses again), and the
/// kernel's value for it in the settings, once the kernel has stored it.
struct JsFunction {
    pin: String,
    setting: &'static str,
    function: AppFunction,
    handle: Option<Value>,
}

/// The functions JavaScript has given this kernel, by pin, so that the same
/// one is the same setting each time it crosses, and reads back as itself.
///
/// The kernel keeps its own table by handle and cannot find a function by its
/// pin, so this one stays beside it, pruned as the kernel's is: after the
/// outermost settings write. A call in progress holds its function itself, so
/// one replaced from inside its own call ends that call.
#[derive(Default)]
pub struct JsFunctions {
    entries: RefCell<Vec<JsFunction>>,
}

impl JsFunctions {
    /// The function `value` names as `setting`, the one already made for its
    /// pin if there is one; `None` for a value that is no pin.
    fn of(
        &self,
        setting: &'static str,
        value: &Value,
        h: &Harness,
        fetch_url: Option<&js_sys::Function>,
    ) -> Option<AppFunction> {
        let pin = value.get("$fn")?.as_str()?;
        let held = |entry: &&JsFunction| entry.pin == pin && entry.setting == setting;
        if let Some(entry) = self.entries.borrow().iter().find(held) {
            return Some(entry.function.clone());
        }
        let callback = h.callback(value);
        let function = match setting {
            "printer" => AppFunction::Printer(Rc::new(JsPrinter::new(callback, h))),
            "fetch" => AppFunction::Fetch(
                Rc::new(JsFetch::of_app(fetch_url?.clone(), callback)) as Rc<dyn HostFetch>
            ),
            name => app_function(name, callback, h)?,
        };
        self.entries.borrow_mut().push(JsFunction {
            pin: pin.to_owned(),
            setting,
            function: function.clone(),
            handle: None,
        });
        Some(function)
    }

    /// The functions among the registered `settings`, which leave them.
    pub fn registered(
        &self,
        settings: &mut Value,
        h: &Harness,
        fetch_url: Option<&js_sys::Function>,
    ) -> AppFunctions {
        let mut functions = AppFunctions::default();
        for setting in SETTINGS {
            let function = settings.get(setting).and_then(|v| self.of(setting, v, h, fetch_url));
            let Some(function) = function else { continue };
            settings.as_object_mut().map(|members| members.remove(setting));
            match function {
                AppFunction::OpenUri(open_uri) => functions.open_uri = Some(open_uri),
                AppFunction::SaveFile(save_file) => functions.save_file = Some(save_file),
                AppFunction::PickFile(pick_file) => functions.pick_file = Some(pick_file),
                AppFunction::Alert(alert) => functions.alert = Some(alert),
                AppFunction::Printer(printer) => functions.printer = Some(printer),
                AppFunction::Fetch(fetch) => functions.fetch = Some(fetch),
            }
        }
        functions
    }

    /// Note the kernel's value for every function given so far, and answer
    /// them by setting: called once the kernel is there, with what it was
    /// registered with.
    pub fn note_registered(&self, kernel: &Kernel) -> HashMap<&'static str, Value> {
        let mut entries = self.entries.borrow_mut();
        entries
            .iter_mut()
            .map(|entry| {
                let handle = kernel.app_function_setting(&entry.function);
                entry.handle = Some(handle.clone());
                (entry.setting, handle)
            })
            .collect()
    }

    /// Put the kernel's own value in place of each function `changes` gives,
    /// so that one update sets them and any other setting together.
    pub fn enter(
        &self,
        changes: &mut Value,
        kernel: &Kernel,
        h: &Harness,
        fetch_url: Option<&js_sys::Function>,
    ) {
        for setting in SETTINGS {
            let function = changes.get(setting).and_then(|v| self.of(setting, v, h, fetch_url));
            let Some(function) = function else { continue };
            let handle = kernel.app_function_setting(&function);
            let pin = changes[setting]["$fn"].as_str().unwrap_or_default().to_owned();
            for entry in self.entries.borrow_mut().iter_mut() {
                if entry.setting == setting && entry.pin == pin {
                    entry.handle = Some(handle.clone());
                }
            }
            changes[setting] = handle;
        }
    }

    /// `settings` with each of these functions as it crossed in, which
    /// JavaScript reads as the app's own value.
    pub fn app_settings(&self, settings: &Value) -> Option<Value> {
        let entries = self.entries.borrow();
        let mut out = None;
        for entry in entries.iter() {
            if entry.handle.is_some() && settings.get(entry.setting) == entry.handle.as_ref() {
                let own = out.get_or_insert_with(|| settings.clone());
                own[entry.setting] = json!({ "$fn": entry.pin });
            }
        }
        out
    }

    /// Let go of every function neither `current` nor `registered` holds.
    pub fn keep_only(&self, current: &Value, registered: &HashMap<&'static str, Value>) {
        let kept = |entry: &JsFunction| {
            let handle = entry.handle.as_ref();
            handle.is_some()
                && (current.get(entry.setting) == handle || registered.get(entry.setting) == handle)
        };
        let gone: Vec<_> = self.entries.borrow_mut().extract_if(.., |entry| !kept(entry)).collect();
        // Not under the borrow: the last hold on a pin goes with it.
        drop(gone);
    }

    /// How many functions are held, for `debug_counts`.
    pub fn count(&self) -> usize {
        self.entries.borrow().len()
    }
}
