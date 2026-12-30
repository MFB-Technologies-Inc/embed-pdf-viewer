//! The platform in a case: the host's side as a [`HostPlatform`] of scripted callbacks, the
//! app's functions as a case's settings spell them, and the capability a case calls.

use std::any::Any;
use std::rc::Rc;

use epdf_kernel::app_functions::{AppFunction, AppFunctions};
use epdf_kernel::fetch::HostFetch;
use epdf_kernel::geometry::{PageRef, Point};
use epdf_kernel::platform::{
    Alert, HostPlatform, OpenUri, PickFile, PickFileOptions, PickFileRequest, PickFileTool,
    PickedFile, PlatformCapability, PlatformFile, PlatformFunction, SaveFile, Unwaited,
};
use epdf_kernel::rt::Promise;
use epdf_kernel::{AnyPlugin, AnyToken, Error, Kernel, PLATFORM, is_undefined};
use serde_json::{Map, Value, json};

use crate::harness::{Answer, Callback, Harness, HarnessPlugin, Outcome};
use crate::scenario::{ScriptedFetch, answered};

/// A member that is there: neither null nor `undefined`.
fn member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value.get(name).filter(|member| !member.is_null() && !is_undefined(member))
}

fn text(value: &Value, name: &str) -> Option<String> {
    member(value, name).and_then(Value::as_str).map(str::to_owned)
}

/// A file as a trace prints it.
fn file_to_json(file: &PlatformFile) -> Value {
    json!({ "$file": { "name": file.name, "type": file.content_type, "bytes": file.bytes } })
}

/// The file a case spells, or none for a value that is no file.
fn file_from_json(value: &Value) -> Option<PlatformFile> {
    let file = value.get("$file")?;
    Some(PlatformFile {
        name: text(file, "name").unwrap_or_default(),
        content_type: text(file, "type").unwrap_or_default(),
        bytes: file.get("bytes")?.clone(),
    })
}

fn tool_from_json(value: &Value) -> Option<PickFileTool> {
    Some(PickFileTool {
        id: text(value, "id")?,
        page: PageRef::from_json(value.get("page")?)?,
        point: serde_json::from_value::<Point>(value.get("point")?.clone()).ok()?,
    })
}

fn request_to_json(request: &PickFileRequest) -> Value {
    let tool = request.tool.as_ref().map(
        |tool| json!({ "id": tool.id, "page": tool.page.to_json(), "point": json!(tool.point) }),
    );
    json!({
        "documentId": request.document_id,
        "kind": request.kind.as_str(),
        "accept": request.accept,
        "tool": tool,
    })
}

/// A callback's answer where nobody waits for it.
fn unwaited(answer: Answer) -> Unwaited {
    match answer {
        Answer::Returns(_) => Ok(None),
        Answer::Throws(error) => Err(error),
        Answer::Promise(promise) => Ok(Some(promise.convert(|_| Ok(())))),
    }
}

fn picked(answer: Answer) -> Promise<Option<PickedFile>> {
    answered(answer).convert(|file| Ok(file_from_json(file)))
}

// ── the host ──────────────────────────────────────────────────────────────────

/// A case's `platform`. An address its `addresses` lacks must not open.
pub(crate) struct ScriptedPlatform {
    addresses: Value,
    open_uri: Callback,
    save_file: Callback,
    pick_file: Option<Callback>,
    alert: Option<Callback>,
}

impl ScriptedPlatform {
    pub fn new(spec: &Value, h: &Harness) -> Self {
        let given = |name: &str| member(spec, name).map(|callback| h.callback(callback));
        let named = |name: &str| {
            given(name).unwrap_or_else(|| h.callback(&json!({ "$fn": format!("platform.{name}") })))
        };
        ScriptedPlatform {
            addresses: spec.get("addresses").cloned().unwrap_or(Value::Null),
            open_uri: named("openUri"),
            save_file: named("saveFile"),
            pick_file: given("pickFile"),
            alert: given("alert"),
        }
    }
}

impl HostPlatform for ScriptedPlatform {
    fn address_of(&self, uri: &str) -> Option<String> {
        text(&self.addresses, uri)
    }

    fn open_uri(&self, address: &str) -> Result<bool, Error> {
        unwaited(self.open_uri.call(vec![json!(address)])).map(|_| true)
    }

    fn save_file(&self) -> Option<SaveFile> {
        let callback = self.save_file.clone();
        Some(Rc::new(move |file, _| {
            answered(callback.call(vec![file_to_json(&file)])).convert(|_| Ok(()))
        }))
    }

    fn pick_file(&self, request: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
        Some(picked(self.pick_file.as_ref()?.call(vec![request_to_json(&request)])))
    }

    fn alert(&self, message: &str, _title: Option<&str>) -> Result<bool, Error> {
        let Some(callback) = &self.alert else { return Ok(false) };
        unwaited(callback.call(vec![json!(message)])).map(|_| true)
    }
}

// ── the app's functions ───────────────────────────────────────────────────────

/// The function a setting's `$fn` scripts.
fn app_function(name: &str, callback: Callback, h: &Harness) -> Option<AppFunction> {
    Some(match name {
        "openUri" => {
            let open_uri: OpenUri = Rc::new(move |uri, context| {
                let context = json!({ "documentId": context.document_id });
                unwaited(callback.call(vec![json!(uri), context]))
            });
            AppFunction::OpenUri(open_uri)
        }
        "saveFile" => {
            let save_file: SaveFile = Rc::new(move |file, context| {
                let context =
                    json!({ "documentId": context.document_id, "kind": context.kind.as_str() });
                answered(callback.call(vec![file_to_json(&file), context])).convert(|_| Ok(()))
            });
            AppFunction::SaveFile(save_file)
        }
        "pickFile" => {
            let pick_file: PickFile =
                Rc::new(move |request| picked(callback.call(vec![request_to_json(&request)])));
            AppFunction::PickFile(pick_file)
        }
        "alert" => {
            let alert: Alert = Rc::new(move |message, context| {
                let context = json!({ "documentId": context.document_id, "title": context.title });
                unwaited(callback.call(vec![json!(message), context]))
            });
            AppFunction::Alert(alert)
        }
        "fetch" => {
            AppFunction::Fetch(Rc::new(ScriptedFetch::new(callback, h.clone())) as Rc<dyn HostFetch>)
        }
        _ => return None,
    })
}

/// The functions among a case's settings, by name, and the settings that are none.
fn split_functions(settings: &Value, h: &Harness) -> (Vec<AppFunction>, Map<String, Value>) {
    let mut functions = Vec::new();
    let mut rest = Map::new();
    for (name, value) in settings.as_object().into_iter().flatten() {
        let function = value.get("$fn").map(|_| h.callback(value));
        match function.and_then(|callback| app_function(name, callback, h)) {
            Some(function) => functions.push(function),
            None => {
                rest.insert(name.clone(), value.clone());
            }
        }
    }
    (functions, rest)
}

/// A case's `settings`, as `createKernel` takes them.
pub(crate) fn registered_settings(settings: &Value, h: &Harness) -> (AppFunctions, Value) {
    let (given, rest) = split_functions(settings, h);
    let mut functions = AppFunctions::default();
    for function in given {
        match function {
            AppFunction::OpenUri(open_uri) => functions.open_uri = Some(open_uri),
            AppFunction::SaveFile(save_file) => functions.save_file = Some(save_file),
            AppFunction::PickFile(pick_file) => functions.pick_file = Some(pick_file),
            AppFunction::Alert(alert) => functions.alert = Some(alert),
            AppFunction::Printer(printer) => functions.printer = Some(printer),
            AppFunction::Fetch(fetch) => functions.fetch = Some(fetch),
        }
    }
    (functions, Value::Object(rest))
}

/// The argument of a step's `updateSettings`.
pub(crate) fn settings_change(changes: &Value, kernel: &Kernel, h: &Harness) -> Value {
    if !changes.is_object() {
        return changes.clone();
    }
    let (functions, mut change) = split_functions(changes, h);
    for function in functions {
        change.insert(function.name().to_owned(), kernel.app_function_setting(&function));
    }
    Value::Object(change)
}

// ── the capability ────────────────────────────────────────────────────────────

/// `platform` as the harness drives it.
pub(crate) struct PlatformAdapter;

impl HarnessPlugin for PlatformAdapter {
    fn factories(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn build(&self, _: &str, _: &Value, _: &Harness) -> Result<AnyPlugin, Error> {
        Err(Error::new("platform is built in"))
    }

    fn tokens(&self) -> Vec<AnyToken> {
        vec![PLATFORM.any().clone()]
    }

    fn call(
        &self,
        capability: &Rc<dyn Any>,
        method: &str,
        args: Vec<Value>,
        _: &Harness,
    ) -> Option<Outcome> {
        let platform = capability.downcast_ref::<PlatformCapability>()?;
        let first = args.first().cloned().unwrap_or(Value::Null);
        let options = args.get(1).cloned().unwrap_or(Value::Null);
        let said = first.as_str().unwrap_or_default();
        Some(match method {
            "addressOf" => Outcome::Returned(json!(platform.address_of(said))),
            "openUri" => Outcome::Returned(json!(platform.open_uri(said))),
            "saveFile" => {
                let Some(file) = file_from_json(&first) else {
                    return Some(Outcome::Threw(Error::new("[scenario] saveFile takes a $file")));
                };
                let kind = text(&options, "kind").unwrap_or_default().into();
                Outcome::Promise(
                    platform
                        .save_file(file, kind)
                        .convert(|outcome| Ok(json!({ "status": outcome.as_str() }))),
                )
            }
            "pickFile" => {
                let options = PickFileOptions {
                    kind: text(&first, "kind").unwrap_or_default().into(),
                    accept: text(&first, "accept"),
                    tool: member(&first, "tool").and_then(tool_from_json),
                };
                Outcome::Promise(
                    platform
                        .pick_file(options)
                        .convert(|file| Ok(file.as_ref().map_or(Value::Null, file_to_json))),
                )
            }
            "alert" => {
                platform.alert(said, text(&options, "title").as_deref());
                Outcome::undefined()
            }
            "isReplaced" => {
                let function = match said {
                    "openUri" => PlatformFunction::OpenUri,
                    "saveFile" => PlatformFunction::SaveFile,
                    "pickFile" => PlatformFunction::PickFile,
                    "alert" => PlatformFunction::Alert,
                    other => {
                        let message = format!("[scenario] the platform has no \"{other}\"");
                        return Some(Outcome::Threw(Error::new(message)));
                    }
                };
                Outcome::Returned(json!(platform.is_replaced(function)))
            }
            other => {
                Outcome::Threw(Error::new(format!("[scenario] \"{other}\" is not a function")))
            }
        })
    }

    fn members(&self, capability: &Rc<dyn Any>) -> Option<Vec<&'static str>> {
        capability.downcast_ref::<PlatformCapability>()?;
        Some(vec!["addressOf", "openUri", "saveFile", "pickFile", "alert", "isReplaced"])
    }
}
