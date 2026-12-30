//! The order form of `script-origin.integration.test.ts`: three pages, a
//! quantity and a total calculated from it on the first, a note on the third.
//! The engine is a stand-in that keeps the values, and the script engine runs
//! the few words these scripts need (see [`Realm::say`]), since no crate here
//! has JavaScript.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use epdf_acrojs::{
    ScriptBudget, ScriptExecutionError, ScriptExecutionErrorKind, ScriptInput, ScriptOutput,
    ScriptSandbox, ScriptUiEffect,
};
use epdf_geometry::Size;
use epdf_kernel::changes::{ChangeQueue, PendingChange, StagedChange};
use epdf_kernel::geometry::PageRef;
use epdf_kernel::platform::{HostPlatform, PickFileRequest, PickedFile, SaveFile, Unwaited};
use epdf_kernel::print::{HostPrinter, PrintSheet, StageOptions, StagedPrint};
use epdf_kernel::rt::{self, Promise, Resolver};
use epdf_kernel::{AnyPlugin, Error, KernelOptions, Token, Unsubscribe, define};
use epdf_plugin_actions::*;
use epdf_plugin_form::services::cursor::FocusTarget;
use epdf_plugin_form::{FORM, FormCapability, form_plugin};
use epdf_plugin_interaction::{InteractionConfig, interaction_plugin};
use epdf_plugin_stage::{STAGE, StageCapability, stage_plugin};
use plugin_conformance::test_kernel::{Reply, TestKernel, TestSpec};
use serde_json::{Value, json};

/// Another plugin of the app: it sees every change, and undoes one.
static CHANGES: LazyLock<Token<(ChangeQueue, Log<PendingChange>)>> =
    LazyLock::new(|| Token::new("changes"));

type Log<T> = Rc<RefCell<Vec<T>>>;

/// A message or a print the app was asked for, and for whom.
pub type Told = (&'static str, ActionOrigin, ScriptPhase);

fn changes_plugin() -> AnyPlugin {
    define::<Value, Value>("changes")
        .document_scoped()
        .create(&CHANGES, |cx| {
            let queue = cx.changes()?;
            let staged: Log<PendingChange> = Rc::default();
            let log = staged.clone();
            cx.listen(queue.on_staged().on(move |change| {
                log.borrow_mut().push(change.clone());
                Ok(())
            }));
            Ok(((queue, staged), None))
        })
        .build()
}

/// Everything a script can ask for.
pub const ASKS: &str = "alert asked; submit; print; go 1";
/// Everything but another page.
pub const ASKS_HERE: &str = "alert asked; submit; print";
pub const DOUBLES: &str = "value = double quantity";
/// Doubles the quantity, and asks for everything a script can.
pub const CALCULATES: &str = "value = double quantity; alert asked; submit; print; go 1";
pub const CHANGES_QUANTITY: &str = "set quantity = 3";

pub const FIELDS: [&str; 3] = ["quantity", "total", "note"];

pub fn tree(root: Value) -> Value {
    json!({ "root": root, "incomplete": false, "warnings": [] })
}

pub fn script(source: &str) -> Value {
    tree(json!({ "type": "javascript", "subtype": "JavaScript", "script": source, "next": [] }))
}

pub fn reset() -> Value {
    tree(
        json!({ "type": "reset-form", "subtype": "ResetForm", "fields": null, "exclude": false, "next": [] }),
    )
}

pub fn goto(page_index: u32) -> Value {
    let destination = json!({ "kind": "fit", "page": page(page_index) });
    tree(json!({ "type": "goto", "subtype": "GoTo", "destination": destination, "next": [] }))
}

pub fn named(name: &str) -> Value {
    tree(json!({ "type": "named", "subtype": "Named", "name": name, "next": [] }))
}

pub fn submit() -> Value {
    tree(json!({ "type": "submit-form", "subtype": "SubmitForm", "next": [], "payload": {
        "url": "https://example.test/form", "fields": null, "exclude": false,
        "includeNoValueFields": false, "format": "html", "method": "post",
        "submitCoordinates": false, "includeAppendSaves": false, "includeAnnotations": false,
        "canonicalFormat": false, "exclNonUserAnnots": false, "exclFKey": false,
        "embedForm": false } }))
}

fn page(index: u32) -> Value {
    PageRef::new(index + 1).to_json()
}

pub fn field_ref(name: &str) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": at(name) + 1 })
}

fn at(name: &str) -> usize {
    FIELDS.iter().position(|field| *field == name).unwrap_or_else(|| panic!("no field {name}"))
}

fn page_of(name: &str) -> u32 {
    if name == "note" { 2 } else { 0 }
}

pub fn widget_ref(name: &str) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": at(name) + 101, "page": page(page_of(name)) })
}

/// What the PDF holds.
#[derive(Clone)]
pub struct Pdf {
    /// The document's start-up script.
    pub start_up: Option<String>,
    pub open_action: Value,
    pub open_destination: Value,
    pub will_save: Value,
    /// The first page's `/O`.
    pub page: Value,
    /// Each field's actions, beside the total's calculation.
    pub quantity: Value,
    pub total: Value,
    pub note: Value,
    /// What the total's calculation runs.
    pub calculation: String,
    /// The first page's mark; page 3 has one named `mark`.
    pub first_mark: &'static str,
}

impl Default for Pdf {
    fn default() -> Self {
        Pdf {
            start_up: None,
            open_action: Value::Null,
            open_destination: Value::Null,
            will_save: Value::Null,
            page: Value::Null,
            quantity: json!({}),
            total: json!({}),
            note: json!({}),
            calculation: CALCULATES.into(),
            first_mark: "mark",
        }
    }
}

/// How the app shows it.
#[derive(Default)]
pub struct App {
    /// The page the app chose before the document showed.
    pub page: Option<u32>,
    /// The window isn't the one the user is in.
    pub elsewhere: bool,
    /// The quantity the app fills in before the document shows.
    pub early: Option<&'static str>,
    pub config: ActionsConfig,
    /// The app shows messages and prints itself, and is told for whom.
    pub adapter: bool,
    pub without_stage: bool,
    /// The document may be read and not filled in.
    pub read_only: bool,
    /// The script engine isn't there until [`Shown::start_scripts`].
    pub slow_scripts: bool,
}

/// What the user got.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub submitted: usize,
    pub printed: usize,
    pub messages: Vec<String>,
}

pub fn once() -> Asked {
    Asked { submitted: 1, printed: 1, messages: vec!["asked".into()] }
}

pub fn message(text: &str) -> Asked {
    Asked { messages: vec![text.into()], ..Default::default() }
}

pub fn policy(rows: Value) -> ActionsConfig {
    ActionsConfig {
        policy: Some(serde_json::from_value(rows).expect("a policy")),
        ..Default::default()
    }
}

pub fn row(decision: &str) -> Value {
    json!({ "user": decision, "hover": decision, "lifecycle": decision })
}

// ── the script engine ─────────────────────────────────────────────────────────

struct Realm {
    /// A start-up script defined the function `thrice`.
    defined: Cell<bool>,
    broken: Cell<bool>,
    runs: Rc<RefCell<Vec<String>>>,
}

impl Realm {
    fn number(input: &ScriptInput, name: &str) -> f64 {
        let field = input.fields.iter().find(|field| field.name == name).expect("a field");
        let text = field.value.as_ref().map(epdf_acrojs::js::string_of).unwrap_or_default();
        text.parse().unwrap_or(0.0)
    }

    /// The page an expression names.
    fn page(input: &ScriptInput, words: &str) -> Value {
        let own = |name: Option<&Value>| {
            let own = input.fields.iter().find(|field| Some(&field.field_ref) == name);
            own.and_then(|field| field.pages.clone()).map_or(
                Value::Null,
                |pages| match &pages[..] {
                    [page] => json!(page),
                    pages => json!(pages),
                },
            )
        };
        match words {
            "the shown page" => json!(input.document.page_number),
            "my page" => own(input.event.target.as_ref()),
            "no page" => Value::Null,
            _ => match words.strip_prefix("page of ") {
                Some(name) => own(Some(&field_ref(name))),
                None => json!(words.parse::<f64>().expect("a page")),
            },
        }
    }

    /// What `set x = ...` writes.
    fn value(&self, input: &ScriptInput, words: &str) -> Result<String, String> {
        if let Some(name) = words.strip_prefix("double ") {
            return Ok((2.0 * Self::number(input, name)).to_string());
        }
        if let Some(name) = words.strip_prefix("thrice ") {
            let known = self.defined.get().then(|| (3.0 * Self::number(input, name)).to_string());
            return known.ok_or_else(|| "thrice is not defined".into());
        }
        if let Some(page) = words.strip_prefix("mark on ") {
            let page = Self::page(input, page);
            let mark = input
                .annots
                .iter()
                .flatten()
                .find(|mark| page.as_f64() == Some(mark.page) && mark.name == "mark");
            return Ok(mark.map_or("none".into(), |mark| mark.contents.clone()));
        }
        if words.contains("page") {
            return Ok(epdf_acrojs::js::string_of(&Self::page(input, words)));
        }
        Ok(words.into())
    }

    /// Runs statements joined by `;`: `alert T`, `submit`, `print`, `go N` (or
    /// `go +1`), `focus F`, `hide F`, `show F`, `set F = E`, `value = E`,
    /// `refuse`, `define`, `tell` and `hang if F = T`. In an alert `{page}` is
    /// `this.pageNum`.
    fn say(&self, source: &str, input: &ScriptInput) -> ScriptOutput {
        self.runs.borrow_mut().push(source.into());
        let mut out = ScriptOutput::empty();
        out.event.value = input.event.value.clone().unwrap_or(json!(""));
        out.event.change = input.event.change.clone().unwrap_or_default();
        let alert = |message: String| ScriptUiEffect::Alert { message, icon: 0.0, title: None };
        let shown = input.document.page_number;
        for line in source.split([';', '\n']).map(str::trim).filter(|line| !line.is_empty()) {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "alert" => {
                    out.ui_effects.push(alert(rest.replace("{page}", &shown.to_string())));
                }
                "print" => out.ui_effects.push(ScriptUiEffect::Print),
                "submit" => out.ui_effects.push(ScriptUiEffect::SubmitForm {
                    url: Some("https://example.test/form".into()),
                    field_names: None,
                    include_empty: false,
                    format: Some("xfdf".into()),
                    method: None,
                }),
                "go" => {
                    let by: f64 = rest.parse().expect("a page");
                    let relative = rest.starts_with(['+', '-']);
                    let page_index = if relative { shown + by } else { by };
                    out.ui_effects.push(ScriptUiEffect::GoToPage { page_index });
                }
                "focus" => out.ui_effects.push(ScriptUiEffect::FocusField { field: rest.into() }),
                "hide" | "show" => {
                    let display = if word == "hide" { "hidden" } else { "visible" };
                    out.form_effects.push(
                        json!({ "kind": "setDisplay", "ref": field_ref(rest), "display": display }),
                    );
                }
                "value" | "set" => {
                    let (name, words) = rest.split_once("= ").expect("a value");
                    // As the prelude does: a calculation writes its own field.
                    let written = match word {
                        "value" => input.event.target.clone().expect("a field"),
                        _ => field_ref(name.trim()),
                    };
                    match self.value(input, words) {
                        Ok(value) => out.form_effects.push(json!({ "kind": "setValue",
                            "ref": written, "value": { "value": value } })),
                        Err(message) => {
                            out.error = Some(ScriptExecutionError {
                                kind: ScriptExecutionErrorKind::Exception,
                                message,
                                stack: None,
                            });
                            return out;
                        }
                    }
                }
                "refuse" => out.event.rc = false,
                "define" => self.defined.set(true),
                "tell" => {
                    let says = if self.defined.get() { "works" } else { "broken" };
                    out.ui_effects.push(alert(says.into()));
                }
                "hang" => {
                    let (name, value) =
                        rest.strip_prefix("if ").and_then(|rest| rest.split_once(" = ")).unwrap();
                    let held = input.fields.iter().find(|field| field.name == name).unwrap();
                    if held.value == Some(json!(value)) {
                        self.broken.set(true);
                        out = ScriptOutput::empty();
                        out.error = Some(ScriptExecutionError {
                            kind: ScriptExecutionErrorKind::Budget,
                            message: "ran out of time".into(),
                            stack: None,
                        });
                        return out;
                    }
                }
                _ => panic!("no such word: {line}"),
            }
        }
        out
    }
}

impl ScriptSandbox for Realm {
    fn destroyed(&self) -> bool {
        self.broken.get()
    }
    fn boot(
        &self,
        sources: &[String],
        input: &ScriptInput,
        _: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        Ok(self.say(&sources.join(";"), input))
    }
    fn run(
        &self,
        source: &str,
        input: &ScriptInput,
        _: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        Ok(self.say(source, input))
    }
    fn destroy(&self) {}
}

// ── the engine ────────────────────────────────────────────────────────────────

/// Every field's value, which are hidden, and the ones a write changed.
type Replaced = ([String; 3], [bool; 3], Vec<usize>);

/// The form as the engine holds it.
struct Stored {
    pdf: Pdf,
    values: [String; 3],
    hidden: [bool; 3],
    refusals: usize,
    writes: usize,
    /// What a write replaced, by its id, for its undo.
    before: HashMap<String, Replaced>,
}

impl Stored {
    fn field(&self, n: usize) -> Value {
        let name = FIELDS[n];
        let mut actions = [&self.pdf.quantity, &self.pdf.total, &self.pdf.note][n].clone();
        if name == "total" {
            actions["calculate"] = script(&self.pdf.calculation);
        }
        let widget = widget_ref(name);
        json!({
            "ref": field_ref(name), "name": name, "origin": "acroform", "readOnly": false,
            "required": false, "noExport": false, "alternateName": null, "mappingName": null,
            "valueEntry": { "kind": "scalar", "value": self.values[n] },
            "defaultValueEntry": { "kind": "scalar", "value": "4" },
            "groupId": null, "assignment": { "kind": "unassigned" }, "lockedBy": null,
            "purpose": null, "placeholder": null, "createdBy": null, "createdAt": null,
            "filledBy": null, "filledByName": null, "filledAt": null, "importedBy": null,
            "widgets": [{ "ref": widget, "objectNumber": widget["objectNumber"], "page": widget["page"] }],
            "kind": "text", "value": self.values[n], "defaultValue": "4", "maxLength": null,
            "multiline": false, "password": false, "comb": false, "format": null,
            "actions": actions,
        })
    }

    fn widget(&self, n: usize) -> Value {
        let widget = widget_ref(FIELDS[n]);
        let rect = json!({ "x": 20, "y": ([280, 330, 280][n]), "width": 200, "height": 20 });
        json!({
            "subtype": "widget", "ref": widget, "page": widget["page"], "rect": rect, "box": rect,
            "hidden": self.hidden[n], "noView": false, "print": true, "field": field_ref(FIELDS[n]),
            "fieldKind": "text", "actions": self.field(n)["actions"], "rotation": 0,
            "strokeWidth": 1, "borderStyle": "solid", "textAlign": "left",
        })
    }

    fn snapshot(&self) -> Value {
        json!({
            "formKind": "acroform", "needsAppearances": false,
            "fields": (0..3).map(|n| self.field(n)).collect::<Vec<_>>(),
            "widgets": (0..3).map(|n| self.widget(n)).collect::<Vec<_>>(),
            "calculationOrder": [field_ref("total")],
        })
    }

    /// `apply({ ops } | { undoOf }, { opId })`.
    fn apply(&mut self, change: &Value, id: &str) -> Result<Reply, Error> {
        if self.refusals > 0 {
            self.refusals -= 1;
            return Err(Error::new("refused"));
        }
        self.writes += 1;
        let number = |reference: &Value| reference["objectNumber"].as_u64().unwrap() as usize - 1;
        let mut changed = Vec::new();
        let was = (self.values.clone(), self.hidden);
        if let Some(undone) = change["undoOf"].as_str() {
            let (values, hidden, fields) = self.before.remove(undone).expect("a write to undo");
            (self.values, self.hidden, changed) = (values, hidden, fields);
        }
        for op in change["ops"].as_array().into_iter().flatten() {
            match op["type"].as_str().unwrap() {
                "forms.setValue" => {
                    let n = number(&op["field"]);
                    self.values[n] = op["value"]["value"].as_str().unwrap().into();
                    changed.push(n);
                }
                "forms.reset" => {
                    for n in op["fields"].as_array().unwrap().iter().map(number) {
                        self.values[n] = "4".into();
                        changed.push(n);
                    }
                }
                "forms.setDisplay" => {
                    let n = number(&op["field"]);
                    self.hidden[n] = op["display"] == "hidden";
                    changed.push(n);
                }
                other => panic!("no such write: {other}"),
            }
        }
        changed.sort_unstable();
        changed.dedup();
        self.before.insert(id.into(), (was.0, was.1, changed.clone()));
        let facts: Vec<(Value, Value)> =
            changed.iter().map(|n| (self.field(*n), self.widget(*n))).collect();
        let meta = |fields: &[(Value, Value)]| {
            let widgets: Vec<&Value> =
                fields.iter().map(|(field, _)| &field["widgets"][0]).collect();
            json!({ "affectedPages": [], "cacheDelta": null, "opId": id, "undoable": true,
                "changedFields": fields.iter().map(|(field, _)| &field["ref"]).collect::<Vec<_>>(),
                "changedWidgets": widgets, "redrawnWidgets": widgets })
        };
        let own = |kind: &str, fact: &(Value, Value)| {
            json!({ "type": kind, "field": fact.0, "widgets": [fact.1],
                "meta": meta(std::slice::from_ref(fact)), "origin": { "kind": "local" } })
        };
        Ok(Reply {
            value: json!({ "meta": meta(&facts),
                "items": facts.iter().map(|fact| own("forms.setValue", fact)).collect::<Vec<_>>() }),
            events: facts.iter().map(|fact| own("forms.valueSet", fact)).collect(),
        })
    }
}

// ── the viewer ────────────────────────────────────────────────────────────────

struct Host(Rc<RefCell<Asked>>);

impl HostPlatform for Host {
    fn address_of(&self, _: &str) -> Option<String> {
        None
    }
    fn open_uri(&self, _: &str) -> Option<Unwaited> {
        None
    }
    fn save_file(&self) -> Option<SaveFile> {
        None
    }
    fn pick_file(&self, _: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
        None
    }
    fn alert(&self, message: &str, _: Option<&str>) -> Option<Unwaited> {
        self.0.borrow_mut().messages.push(message.into());
        Some(Ok(None))
    }
}

struct Printer(Rc<RefCell<Asked>>);
struct Staged(Rc<RefCell<Asked>>);

impl StagedPrint for Staged {
    fn print(&self) -> Promise<()> {
        self.0.borrow_mut().printed += 1;
        Promise::resolved(())
    }
    fn dispose(&self) {}
}

impl HostPrinter for Printer {
    fn stage(&self, _: Vec<PrintSheet>, _: StageOptions) -> Promise<Rc<dyn StagedPrint>> {
        Promise::resolved(Rc::new(Staged(self.0.clone())) as Rc<dyn StagedPrint>)
    }
}

/// The boxes' controls, as a browser has them: the cursor leaves one as it
/// goes into another, and only a window that has the keyboard says so at once.
pub struct Controls {
    form: FormCapability,
    inside: Cell<Option<&'static str>>,
    keyboard: Cell<bool>,
    unsaid: RefCell<Vec<(&'static str, PdfAnnotationEventKind)>>,
}

impl Controls {
    fn tell(&self, name: &str, event: PdfAnnotationEventKind) {
        self.form.notify_widget_event(&field_ref(name), &widget_ref(name), event).expect("told");
    }

    fn say(&self, name: &'static str, event: PdfAnnotationEventKind) {
        if self.keyboard.get() {
            self.tell(name, event);
        } else {
            self.unsaid.borrow_mut().push((name, event));
        }
    }

    fn leave(&self) {
        if let Some(left) = self.inside.take() {
            self.say(left, PdfAnnotationEventKind::Blur);
        }
    }

    fn enter(&self, name: &'static str) {
        if self.inside.get() == Some(name) {
            return;
        }
        self.leave();
        self.inside.set(Some(name));
        self.say(name, PdfAnnotationEventKind::Focus);
    }
}

pub struct Shown {
    pub kernel: TestKernel,
    pub form: FormCapability,
    pub actions: ActionsCapability,
    stage: Option<StageCapability>,
    pub controls: Rc<Controls>,
    asked: Rc<RefCell<Asked>>,
    /// For whom each message and print was, when the app shows them itself.
    pub told: Log<Told>,
    pub opened: Rc<RefCell<Vec<ActionTriggerResult>>>,
    pub reported: Rc<RefCell<Vec<ActionDiagnosticCode>>>,
    /// Every script that ran, the start-up scripts included.
    pub runs: Rc<RefCell<Vec<String>>>,
    stored: Rc<RefCell<Stored>>,
    start: Resolver<()>,
}

/// Opens the form and shows it.
pub fn show(pdf: Pdf, app: App) -> Shown {
    rt::reset();
    let opens = pdf.page.clone();
    let pages: Vec<Value> = (0..3)
        .map(|index| {
            let size = json!({ "x": 0, "y": 0, "width": 600, "height": 800 });
            json!({ "index": index, "ref": page(index), "label": null,
                "size": { "width": 600, "height": 800 }, "rotation": 0, "userUnit": 1,
                "tabOrder": null, "boxes": { "media": size, "crop": size },
                "actions": { "open": if index == 0 { opens.clone() } else { Value::Null } } })
        })
        .collect();
    let values = ["1", "1", "1"].map(String::from);
    let stored = Rc::new(RefCell::new(Stored {
        pdf: pdf.clone(),
        values,
        hidden: [false; 3],
        refusals: 0,
        writes: 0,
        before: HashMap::new(),
    }));
    let (listed, applied) = (stored.clone(), stored.clone());
    let marks = pdf.first_mark;
    let allows = match app.read_only {
        true => json!(["doc.open", "doc.actions.read", "doc.forms.read", "doc.annotate.read"]),
        false => json!("*"),
    };
    let spec = TestSpec::new(json!({ "documents": {
        "a": { "id": "a", "security": { "allows": allows }, "pages": pages } } }))
    .respond("actions.get", move |_| {
        let scripts: Vec<Value> = pdf
            .start_up
            .iter()
            .map(|source| json!({ "name": "start", "action": script(source) }))
            .collect();
        Ok(Reply::value(json!({ "nameTreeScripts": scripts, "openAction": pdf.open_action,
            "openDestination": pdf.open_destination, "willSave": pdf.will_save })))
    })
    .respond("forms.list", move |_| Ok(Reply::value(listed.borrow().snapshot())))
    .respond("apply", move |args| {
        let id = args[1]["opId"].as_str().expect("a write has an id");
        applied.borrow_mut().apply(&args[0], id)
    })
    .respond_page("page.render.image", |_, _| Ok(Reply::value(json!({ "$bytes": "" }))))
    .respond_page("page.annotations.list", move |number, _| {
        let mark = |name: &str| {
            json!({ "subtype": "square", "nm": name, "contents": format!("on page {number}"),
                "ref": { "kind": "objectNumber", "objectNumber": 200 + number, "page": PageRef::new(number).to_json() },
                "page": PageRef::new(number).to_json(),
                "rect": { "x": 100, "y": 400, "width": 100, "height": 100 } })
        };
        let listed = match number {
            1 => vec![mark(marks)],
            3 => vec![mark("mark")],
            _ => vec![],
        };
        Ok(Reply::value(json!({ "annotations": listed })))
    });

    let asked: Rc<RefCell<Asked>> = Rc::default();
    let runs: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = runs.clone();
    let (waits, start) = Promise::<()>::pending();
    if !app.slow_scripts {
        start.resolve(());
    }
    let config = ActionsConfig {
        javascript: Some(JavaScriptConfig {
            enabled: Some(true),
            sandbox_factory: Some(Rc::new(move || {
                let realm = Rc::new(Realm {
                    defined: Cell::new(false),
                    broken: Cell::new(false),
                    runs: seen.clone(),
                }) as Rc<dyn ScriptSandbox>;
                let waits = waits.clone();
                Promise::spawn(async move {
                    waits.await?;
                    Ok(realm)
                })
            })),
            ..Default::default()
        }),
        ..app.config
    };
    let quiet = config.open_sequence == Some(OpenSequence::Off);
    let mut plugins =
        vec![interaction_plugin(InteractionConfig::default()), actions_plugin(config)];
    if !app.without_stage {
        plugins.push(stage_plugin(Default::default()));
    }
    plugins.push(form_plugin(None));
    plugins.push(changes_plugin());
    let options = if app.adapter {
        KernelOptions::default()
    } else {
        KernelOptions {
            platform: Some(Rc::new(Host(asked.clone()))),
            printer: Some(Rc::new(Printer(asked.clone()))),
            ..Default::default()
        }
    };
    let kernel = TestKernel::open_with(plugins, spec, options).expect("kernel");
    let form = kernel.capability(&FORM).expect("the form");
    let actions = kernel.capability(&ACTIONS).expect("the actions");
    let stage = (!app.without_stage).then(|| kernel.capability(&STAGE).expect("the stage"));
    let _ = form.refresh(None);
    rt::run_until_stalled();

    let told: Log<Told> = Rc::default();
    if app.adapter {
        let (alerts, prints) = (told.clone(), told.clone());
        let _ = actions.set_ui_adapter(Some(Rc::new(ActionUiAdapter {
            alert: Some(Rc::new(move |_, options| {
                alerts.borrow_mut().push(("alert", options.origin, options.phase));
                Ok(())
            })),
            print: Some(Rc::new(move |context| {
                let context = context.expect("a script's print");
                prints.borrow_mut().push(("print", context.origin, context.phase));
                Ok(())
            })),
            ..Default::default()
        })));
    }
    let submits = asked.clone();
    let _ = form.on_submitted(move |_| {
        submits.borrow_mut().submitted += 1;
        Ok(())
    });
    let opened: Rc<RefCell<Vec<ActionTriggerResult>>> = Rc::default();
    let log = opened.clone();
    let _ = actions.on_open_sequence_completed(move |event| {
        log.borrow_mut().push(event.result.clone());
        Ok(())
    });
    let reported: Rc<RefCell<Vec<ActionDiagnosticCode>>> = Rc::default();
    let log = reported.clone();
    let _ = actions.on_diagnostic_reported(move |event| {
        log.borrow_mut().push(event.code);
        Ok(())
    });
    let controls = Rc::new(Controls {
        form: form.clone(),
        inside: Cell::new(None),
        keyboard: Cell::new(true),
        unsaid: RefCell::default(),
    });
    let shown = Shown {
        kernel,
        form,
        actions,
        stage,
        controls,
        asked,
        told,
        opened,
        reported,
        runs,
        stored,
        start,
    };
    shown.draw("quantity");
    shown.draw("total");
    shown.controls.keyboard.set(!app.elsewhere);
    if let Some(page) = app.page {
        shown.go(page);
    }
    if let Some(value) = app.early {
        shown.fill("quantity", value).expect("filled in");
    }
    if let Some(stage) = &shown.stage {
        stage.set_viewport_size(Size { width: 800.0, height: 600.0 }).expect("a viewport");
        let _ = stage.update_settings(
            serde_json::from_value(json!({ "scrollBehavior": "instant" })).unwrap(),
        );
        rt::run_until_stalled();
        assert_eq!(shown.opened.borrow().len(), usize::from(!quiet), "the opening");
    }
    shown
}

impl Shown {
    pub fn stage(&self) -> &StageCapability {
        self.stage.as_ref().expect("a stage")
    }

    pub fn go(&self, page: u32) {
        self.stage().go_to_page(page as usize, None);
        rt::run_until_stalled();
    }

    pub fn page(&self) -> usize {
        self.stage().get_current_page_index()
    }

    /// Draws a field's box: its control comes in.
    pub fn draw(&self, name: &'static str) -> Unsubscribe {
        let controls = Rc::downgrade(&self.controls);
        let off = self.form.attach_focus_target(
            &widget_ref(name),
            FocusTarget::new(move |_| {
                if let Some(controls) = controls.upgrade() {
                    controls.enter(name);
                }
            }),
        );
        rt::run_until_stalled();
        off
    }

    /// The user puts the cursor in a field.
    pub fn enter(&self, name: &'static str) {
        self.controls.enter(name);
        rt::run_until_stalled();
    }

    /// The cursor leaves the field it's in: the user takes it out, or the box
    /// goes from the page.
    pub fn leave(&self) {
        self.controls.leave();
        rt::advance(0.0);
        rt::run_until_stalled();
    }

    /// The user comes to the window the viewer is in: what happened there is
    /// said now.
    pub fn come_to_window(&self) {
        self.controls.keyboard.set(true);
        for (name, event) in self.controls.unsaid.take() {
            self.controls.tell(name, event);
        }
        rt::run_until_stalled();
    }

    /// The field the cursor is in.
    pub fn cursor(&self) -> Option<String> {
        Some(self.form.get_focused_field()?["name"].as_str()?.into())
    }

    pub fn value(&self, name: &str) -> String {
        let field = self.form.get(&field_ref(name)).expect("the field");
        field["valueEntry"]["value"].as_str().expect("a value").into()
    }

    /// What the engine holds.
    pub fn stored(&self, name: &str) -> String {
        self.stored.borrow().values[at(name)].clone()
    }

    pub fn writes(&self) -> usize {
        self.stored.borrow().writes
    }

    pub fn refuse_next(&self) {
        self.stored.borrow_mut().refusals = 1;
    }

    /// The changes made so far, first to last.
    pub fn changes(&self) -> Vec<PendingChange> {
        self.kernel.capability(&CHANGES).expect("the changes").1.borrow().clone()
    }

    /// Undoes a change, as the history plugin does; undoing the undo redoes it.
    pub fn undo(&self, change: &PendingChange) -> PendingChange {
        let (queue, _) = self.kernel.capability(&CHANGES).expect("the changes");
        let undo = StagedChange::undo(json!({}), change.op_id().into(), change.undo());
        let undone = queue.stage(undo).expect("staged");
        rt::run_until_stalled();
        undone
    }

    /// Another plugin writes a value, which sends what the form still holds.
    pub fn write_elsewhere(&self, name: &str, value: &str) {
        let (queue, _) = self.kernel.capability(&CHANGES).expect("the changes");
        let op = json!({ "type": "forms.setValue", "field": field_ref(name), "value": { "value": value } });
        queue.stage(StagedChange::ops(json!({}), vec![op])).expect("staged");
        rt::run_until_stalled();
    }

    pub fn start_scripts(&self) {
        self.start.resolve(());
        rt::run_until_stalled();
    }

    pub fn fill(&self, name: &str, value: &str) -> Result<Value, Error> {
        let written = self.form.set_value(field_ref(name), json!({ "value": value }), None);
        rt::run_until_stalled();
        written.peek().expect("written")
    }

    pub fn click(&self, name: &str) -> Value {
        let clicked = self.form.activate_widget(widget_ref(name), None);
        rt::run_until_stalled();
        clicked.peek().expect("clicked").expect("a result").to_json()
    }

    pub fn dispatch(&self, trigger: Value) {
        let _ = self.actions.dispatch(serde_json::from_value(trigger).expect("a trigger"), None);
        rt::run_until_stalled();
    }

    pub fn pointer(&self, name: &str, event: &str) {
        let annotation = widget_ref(name);
        self.dispatch(json!({ "type": "annotation", "event": event, "page": annotation["page"],
            "annotation": annotation }));
    }

    pub fn hover(&self, name: &str) {
        self.pointer(name, "cursorEnter");
    }

    pub fn asked(&self) -> Asked {
        rt::run_until_stalled();
        self.asked.borrow().clone()
    }

    pub fn told(&self) -> Vec<Told> {
        rt::run_until_stalled();
        self.told.borrow().clone()
    }

    pub fn reset_told(&self) {
        self.told.borrow_mut().clear();
    }
}
