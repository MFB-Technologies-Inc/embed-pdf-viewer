//! The conformance adapter: how `crates/plugin-conformance` builds this
//! plugin and its test drivers from a vector and calls them by name
//! (`tooling/plugin-conformance/src/suites/form-current-fixtures.ts`,
//! `form-live-fixtures.ts` and `form-script-fixtures.ts`):
//!
//! - `form-current` is `formPlugin(config)`;
//! - `form-live-diagnostics` logs the plugin's `console.error` lines that
//!   start `[form]` as the callback `console.error`, and
//!   `form-script-diagnostics` its `console.warn` lines as `console.warn`;
//! - `form-actions-current` is the actions plugin with a scripted sandbox,
//!   as `actions-current` builds it;
//! - `form-scripts-current` drives a [`FormScriptingController`] over a
//!   realm the actions plugin mints for the document, on first use.
//!
//! One driver is not faithful: `resolveSubmitDataset`'s `diagnose`
//! callback can't throw out of `buildSubmitEntries`, as it can in the
//! TypeScript, because the actions plugin's resolver takes a `diagnose` that
//! returns nothing (`epdf-plugin-actions` `host_contract.rs:249`). A throwing callback is dropped here; the three vector
//! calls all pass one that doesn't throw.

pub mod functions;

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_acrojs::java_script_program_from_action_tree;
use epdf_kernel::rt::Promise;
use epdf_kernel::{
    AnyPlugin, AnyToken, Ctx, Error, Token, Unsubscribe, define, is_undefined, undefined,
};
use epdf_plugin_actions::{
    ACTIONS, DetachedScriptRealm, FormFocusRules, PdfAnnotationEventKind, ScriptDocument,
    ScriptRealmTarget, StartedBy,
};
use plugin_conformance::{Answer, Harness, HarnessPlugin, Outcome, TextMemo, with_call_signal};
use serde_json::{Value, json};

use crate::FORM;
use crate::controller::FormCapability;
use crate::form_plugin;
use crate::model::ShownWidget;
use crate::scripting::controller::{
    FormScriptingController, FormScriptingControllerOptions, TransactionBody, TransactionPort,
};

pub use functions::functions;

/// The adapter.
pub struct Form;

/// `listWidgets`' and `listShownWidgets`' answers as printed: once per
/// list, one text per page.
#[derive(Default)]
pub(crate) struct Printed {
    widgets: RefCell<HashMap<String, Rc<TextMemo<Vec<Value>>>>>,
    shown: RefCell<HashMap<String, Rc<TextMemo<Vec<ShownWidget>>>>>,
}

impl Printed {
    fn widgets(&self, page: &Value, items: &Rc<Vec<Value>>) -> Rc<str> {
        let memo = self.widgets.borrow_mut().entry(page.to_string()).or_default().clone();
        memo.get_or_print(items)
    }

    fn shown(&self, page: &Value, shown: &Rc<Vec<ShownWidget>>) -> Rc<str> {
        let memo = self.shown.borrow_mut().entry(page.to_string()).or_default().clone();
        memo.get_or_print(shown)
    }
}

/// The composed api's member order (`composeApi` over the controller's slices).
const MEMBERS: &[&str] = &[
    "getSettings",
    "updateSettings",
    "resetSettings",
    "onSettingsChanged",
    "getSnapshot",
    "getStatus",
    "getFormKind",
    "refresh",
    "get",
    "getFieldForWidget",
    "getWidget",
    "getWidgets",
    "list",
    "getValue",
    "getSelectedField",
    "listSelectedFields",
    "validate",
    "exportValues",
    "listWidgets",
    "listShownWidgets",
    "getAppearanceEpoch",
    "renderAppearances",
    "getWidgetPainting",
    "getTextEditorLayout",
    "getWidgetFontCss",
    "ensureLoaded",
    "getWidgetAt",
    "getPageBox",
    "getWidgetAnchor",
    "isWidgetFocused",
    "getFieldSettings",
    "validateValues",
    "setValue",
    "setValues",
    "importValues",
    "draftText",
    "commitDraftText",
    "discardDraftText",
    "commitDraftTexts",
    "prefill",
    "setSigningDate",
    "validateConfirmed",
    "setButtonImage",
    "reset",
    "resetFormAction",
    "create",
    "addWidget",
    "duplicate",
    "duplicateWidgets",
    "repeat",
    "moveToGroup",
    "assign",
    "update",
    "reorderCalculations",
    "delete",
    "removeWidget",
    "updateWidget",
    "deleteWidget",
    "repair",
    "listGroups",
    "setGroups",
    "getDesignGroup",
    "getDesignAssignment",
    "setDesignGroup",
    "setDesignAssignment",
    "canSetGroup",
    "canAssign",
    "export",
    "import",
    "activateWidget",
    "notifyWidgetEvent",
    "resolveSubmitDataset",
    "commitScriptFormEffects",
    "focus",
    "focusForScript",
    "focusNext",
    "getFocusedField",
    "onFocusChanged",
    "moveInGroup",
    "attachFocusTarget",
    "canRead",
    "canFill",
    "canDesign",
    "canRepeat",
    "isDesigning",
    "getLayerMode",
    "whenSynced",
    "listPurposes",
    "canRestoreAttribution",
    "canWriteScripts",
    "onValueChanged",
    "onFieldCreated",
    "onFieldUpdated",
    "onFieldDeleted",
    "onValidationRejected",
    "onSubmitted",
    "onResynced",
    "onDesignGroupChanged",
    "onGroupsChanged",
];

fn arg(args: &[Value], i: usize) -> Option<&Value> {
    args.get(i).filter(|v| !is_undefined(v))
}

/// What started a script or an action: an argument the TypeScript requires.
fn started_by(args: &[Value], i: usize) -> Result<StartedBy, Error> {
    epdf_kernel::js::from_value(&value(args, i))
}

fn value(args: &[Value], i: usize) -> Value {
    arg(args, i).cloned().unwrap_or(Value::Null)
}

fn or_null(value: Option<Value>) -> Value {
    value.unwrap_or(Value::Null)
}

/// A shared value as the trace prints it.
fn owned(value: Rc<Value>) -> Value {
    Rc::unwrap_or_clone(value)
}

fn number(args: &[Value], i: usize) -> f64 {
    arg(args, i).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `OperationOptions` with its `signal` taken out: what the engine call takes.
fn without_signal(options: &Value) -> Value {
    let mut out = options.as_object().cloned().unwrap_or_default();
    out.shift_remove("signal");
    Value::Object(out)
}

/// The map `importValues` fills in. The browser's proxy sends its entries,
/// `[name, value]` or `[name, null, true]` for `undefined` (`importEntries` in
/// `packages/core-wasm/src/literal-keys.ts`), so that no name reads as a mark
/// of the wire. A vector holds the map itself, always an object.
fn import_map(given: Value) -> Result<Value, Error> {
    let Value::Array(entries) = given else { return Ok(given) };
    let map: Option<_> = entries
        .iter()
        .map(|entry| match entry.as_array()?.as_slice() {
            [Value::String(name), value] => Some((name.clone(), value.clone())),
            [Value::String(name), Value::Null, Value::Bool(true)] => {
                Some((name.clone(), undefined()))
            }
            _ => None,
        })
        .collect();
    map.map(Value::Object).ok_or_else(|| Error::new("[harness] an importValues entry"))
}

fn not_a_function(method: &str) -> Outcome {
    Outcome::Threw(Error::new(format!("[scenario] \"{method}\" is not a function")))
}

fn unsubscribe_ref(h: &Harness, un: Unsubscribe) -> Outcome {
    Outcome::Returned(h.register_fn(Rc::new(move |_| {
        un.call();
        Outcome::undefined()
    })))
}

/// An event hook: subscribe a scripted callback, return its unsubscribe.
fn hook(
    h: &Harness,
    spec: Option<&Value>,
    subscribe: impl FnOnce(Box<dyn Fn(&Value) -> Result<(), Error>>) -> Unsubscribe,
) -> Outcome {
    let callback = h.callback(spec.unwrap_or(&Value::Null));
    let off = subscribe(Box::new(move |event: &Value| match callback.call(vec![event.clone()]) {
        Answer::Throws(error) => Err(error),
        _ => Ok(()),
    }));
    unsubscribe_ref(h, off)
}

/// A typed promise as the JSON a trace records, in the same turn.
fn json_promise<T: serde::Serialize + Clone + 'static>(promise: Promise<T>) -> Outcome {
    Outcome::Promise(promise.convert(|v| Ok(epdf_kernel::js::to_value(v))))
}

fn call_form(
    cap: &FormCapability,
    method: &str,
    args: &[Value],
    h: &Harness,
) -> Result<Outcome, Error> {
    Ok(match method {
        "focus" => Outcome::Returned(json!(cap.focus(&value(args, 0), arg(args, 1)))),
        "focusForScript" => {
            let may = h.callback(&value(args, 2)["mayMoveView"]);
            let rules = FormFocusRules {
                may_move_view: Rc::new(move || match may.call(Vec::new()) {
                    Answer::Returns(answer) => crate::value::truthy(Some(&answer)),
                    _ => false,
                }),
            };
            let by = started_by(args, 1)?;
            Outcome::Returned(json!(cap.focus_for_script(&value(args, 0), &by, &rules)))
        }
        "focusNext" => Outcome::Returned(json!(cap.focus_next(arg(args, 0)))),
        "getFocusedField" => Outcome::Returned(or_null(cap.get_focused_field().map(owned))),
        "moveInGroup" => Outcome::Returned(json!(cap.move_in_group(
            &value(args, 0),
            arg(args, 1).and_then(Value::as_bool).unwrap_or(false)
        ))),
        "onFocusChanged" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |listener| cap.on_focus_changed(listener))
        }
        "attachFocusTarget" => {
            let target = value(args, 1);
            let callback = h.callback(target.get("focus").unwrap_or(&Value::Null));
            // `takesCursor?.() ?? true`: absent, or answering undefined or
            // null, the target takes the cursor.
            let takes_cursor = target.get("takesCursor").filter(|t| !t.is_null()).map(|spec| {
                let takes = h.callback(spec);
                Rc::new(move || match takes.call(Vec::new()) {
                    Answer::Returns(answer) if answer.is_null() || is_undefined(&answer) => true,
                    Answer::Returns(answer) => crate::value::truthy(Some(&answer)),
                    _ => false,
                }) as Rc<dyn Fn() -> bool>
            });
            // `focus()` answers `false` when nothing took the cursor; any
            // other answer, or none, took it.
            let off = cap.attach_focus_target(
                &value(args, 0),
                crate::services::cursor::FocusTarget {
                    takes_cursor,
                    focus: Rc::new(move |select| {
                        !matches!(
                            callback.call(vec![json!({"select":select})]),
                            Answer::Returns(Value::Bool(false))
                        )
                    }),
                },
            );
            unsubscribe_ref(h, off)
        }
        "getSettings" => Outcome::Returned((*cap.get_settings()).clone()),
        "updateSettings" => {
            cap.update_settings(&value(args, 0));
            Outcome::undefined()
        }
        "resetSettings" => {
            cap.reset_settings();
            Outcome::undefined()
        }
        "onSettingsChanged" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_settings_changed(f))
        }
        "getSnapshot" => Outcome::Returned(or_null(cap.get_snapshot().map(|s| (*s).clone()))),
        "getStatus" => Outcome::Returned(json!(cap.get_status().as_str())),
        "getFormKind" => Outcome::Returned(cap.get_form_kind()),
        "refresh" => Outcome::promise_unit(with_call_signal(arg(args, 0), |signal| {
            cap.refresh(Some(signal))
        })),
        "get" => Outcome::Returned(or_null(cap.get(&value(args, 0)).map(owned))),
        "getFieldForWidget" => {
            Outcome::Returned(or_null(cap.get_field_for_widget(&value(args, 0)).map(owned)))
        }
        "getWidget" => Outcome::Returned(or_null(cap.get_widget(&value(args, 0)).map(owned))),
        "getWidgets" => Outcome::Returned(Value::Array(
            cap.get_widgets(&value(args, 0)).iter().cloned().map(owned).collect(),
        )),
        "list" => {
            Outcome::Returned(Value::Array(cap.list(arg(args, 0)).into_iter().map(owned).collect()))
        }
        "getValue" => Outcome::Returned(or_null(cap.get_value(&value(args, 0)).map(owned))),
        "getSelectedField" => Outcome::Returned(or_null(cap.get_selected_field().map(owned))),
        "listSelectedFields" => Outcome::Returned(Value::Array(
            cap.list_selected_fields().iter().map(|f| (**f).clone()).collect(),
        )),
        "listGroups" => Outcome::Returned(Value::Array((*cap.list_groups()).clone())),
        "setGroups" => {
            cap.set_groups(arg(args, 0).and_then(Value::as_array).map_or(&[], Vec::as_slice));
            Outcome::undefined()
        }
        "getDesignGroup" => Outcome::Returned(json!(cap.get_design_group())),
        "getDesignAssignment" => Outcome::Returned(cap.get_design_assignment()),
        "setDesignAssignment" => {
            match cap.set_design_assignment(&arg(args, 0).cloned().unwrap_or_else(undefined)) {
                Ok(()) => Outcome::undefined(),
                Err(error) => Outcome::Threw(error),
            }
        }
        "canAssign" => {
            Outcome::Returned(json!(cap.can_assign(&arg(args, 0).cloned().unwrap_or(Value::Null))))
        }
        "assign" => {
            let refs = arg(args, 0).and_then(Value::as_array).cloned().unwrap_or_default();
            let assignment = arg(args, 1).cloned().unwrap_or_else(undefined);
            Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
                cap.assign(refs, assignment, Some(signal))
            }))
        }
        "isDesigning" => Outcome::Returned(json!(cap.is_designing())),
        "getLayerMode" => Outcome::Returned(json!(cap.get_layer_mode())),
        "listPurposes" => Outcome::Returned(Value::Array((*cap.list_purposes()).clone())),
        "validateValues" => Outcome::Promise(with_call_signal(arg(args, 0), |signal| {
            cap.validate_values(Some(signal))
        })),
        "prefill" => {
            Outcome::Promise(with_call_signal(arg(args, 0), |signal| cap.prefill(Some(signal))))
        }
        "setSigningDate" => Outcome::Promise(with_call_signal(arg(args, 0), |signal| {
            cap.set_signing_date(Some(signal))
        })),
        "validateConfirmed" => Outcome::Promise(with_call_signal(arg(args, 0), |signal| {
            cap.validate_confirmed(Some(signal))
        })),
        "commitDraftTexts" => Outcome::Promise(cap.commit_draft_texts()),
        "setButtonImage" => {
            let image = arg(args, 1).filter(|i| !i.is_null()).cloned();
            Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
                cap.set_button_image(value(args, 0), image, Some(signal))
            }))
        }
        "setDesignGroup" => match cap.set_design_group(arg(args, 0).and_then(Value::as_str)) {
            Ok(()) => Outcome::undefined(),
            Err(error) => Outcome::Threw(error),
        },
        "canSetGroup" => {
            Outcome::Returned(json!(cap.can_set_group(&crate::value::string_of(arg(args, 0)))))
        }
        "moveToGroup" => {
            let refs = arg(args, 0).and_then(Value::as_array).cloned().unwrap_or_default();
            let group = arg(args, 1).and_then(Value::as_str).map(str::to_string);
            Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
                cap.move_to_group(refs, group, Some(signal))
            }))
        }
        "onDesignGroupChanged" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_design_group_changed(f))
        }
        "onGroupsChanged" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_groups_changed(f))
        }
        "getWidgetAnchor" => Outcome::Returned(or_null(cap.get_widget_anchor(&value(args, 0)))),
        "isWidgetFocused" => Outcome::Returned(json!(cap.is_widget_focused(&value(args, 0)))),
        "validate" => Outcome::Returned(cap.validate().to_json()),
        "exportValues" => Outcome::Returned(owned(cap.export_values())),
        "listWidgets" => {
            let page = value(args, 0);
            Outcome::Text(cap.printed.widgets(&page, &cap.list_widgets(&page)))
        }
        "listShownWidgets" => {
            let page = value(args, 0);
            Outcome::Text(cap.printed.shown(&page, &cap.list_shown_widgets(&page)))
        }
        "getAppearanceEpoch" => {
            Outcome::Returned(json!(&*cap.get_appearance_epoch(&value(args, 0))))
        }
        "renderAppearances" => Outcome::Promise(
            cap.render_appearances(&value(args, 0), number(args, 1), None)
                .convert(|list| Ok(epdf_kernel::js::to_value(&**list))),
        ),
        "getWidgetPainting" => Outcome::Returned(
            cap.get_widget_painting(&value(args, 0))
                .map_or(Value::Null, |p| json!({ "scene": epdf_kernel::js::to_value(&p.scene) })),
        ),
        "getTextEditorLayout" => Outcome::Returned(
            cap.get_text_editor_layout(&value(args, 0), &crate::value::string_of(arg(args, 1)))
                .map_or(Value::Null, |l| epdf_kernel::js::to_value(&l)),
        ),
        "getWidgetFontCss" => Outcome::Returned(cap.get_widget_font_css(&value(args, 0)).map_or(
            Value::Null,
            |mut css| {
                for program in css["programs"].as_array_mut().into_iter().flatten() {
                    // The program's bytes don't cross: a function that answers nothing.
                    program["load"] = h.register_fn(Rc::new(|_| Outcome::undefined()));
                }
                css
            },
        )),
        "ensureLoaded" => Outcome::promise_unit(cap.ensure_loaded(&value(args, 0))),
        "whenSynced" => Outcome::promise_unit(cap.when_synced()),
        "getWidgetAt" => {
            let point = value(args, 1);
            let x = point.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let y = point.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
            Outcome::Returned(
                cap.get_widget_at(&value(args, 0), x, y).map_or(Value::Null, |w| w.to_json()),
            )
        }
        "getPageBox" => Outcome::Returned(cap.get_page_box_json(&value(args, 0))),
        "getFieldSettings" => Outcome::Returned(or_null(cap.get_field_settings(&value(args, 0)))),
        "setValue" => Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
            cap.set_value(value(args, 0), value(args, 1), Some(signal))
        })),
        "setValues" => {
            let entries = arg(args, 0)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|e| {
                    (
                        e.get("ref").cloned().unwrap_or_else(undefined),
                        e.get("value").cloned().unwrap_or_else(undefined),
                    )
                })
                .collect();
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
                cap.set_values(entries, Some(signal))
            }))
        }
        "importValues" => {
            let values = import_map(value(args, 0))?;
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
                cap.import_values(values, Some(signal))
            }))
        }
        "draftText" => {
            cap.draft_text(&value(args, 0), &crate::value::string_of(arg(args, 1)));
            Outcome::undefined()
        }
        "commitDraftText" => Outcome::Promise(cap.commit_draft_text(&value(args, 0))),
        "discardDraftText" => {
            cap.discard_draft_text(&value(args, 0));
            Outcome::undefined()
        }
        "reset" => {
            let refs = arg(args, 0).and_then(Value::as_array).cloned();
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| cap.reset(refs, Some(signal))))
        }
        "resetFormAction" => {
            let targets = arg(args, 0).and_then(Value::as_array).cloned();
            let exclude = arg(args, 1).cloned().unwrap_or_else(epdf_kernel::undefined);
            json_promise(cap.reset_form_action(targets, exclude, started_by(args, 2)?))
        }
        "create" => Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
            cap.create(value(args, 0), Some(signal))
        })),
        "addWidget" => {
            let placement = arg(args, 1).cloned().unwrap_or_else(|| json!({}));
            Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
                cap.add_widget(value(args, 0), placement, Some(signal))
            }))
        }
        "duplicate" => {
            let refs = arg(args, 0).and_then(Value::as_array).cloned().unwrap_or_default();
            let options = arg(args, 1).map(without_signal).unwrap_or_else(|| json!({}));
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
                cap.duplicate(refs, options, Some(signal))
            }))
        }
        "duplicateWidgets" => {
            let refs = arg(args, 0).and_then(Value::as_array).cloned().unwrap_or_default();
            let options = arg(args, 1).map(without_signal).unwrap_or_else(|| json!({}));
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
                cap.duplicate_widgets(refs, options, Some(signal))
            }))
        }
        "repeat" => {
            // `options` as given, its `signal` taken out: a missing one is
            // the TypeScript's to refuse.
            let options = match args.get(1) {
                Some(Value::Object(_)) => without_signal(&args[1]),
                Some(other) => other.clone(),
                None => epdf_kernel::undefined(),
            };
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
                cap.repeat(value(args, 0), options, Some(signal))
            }))
        }
        "canRepeat" => Outcome::Returned(json!(cap.can_repeat(&value(args, 0)))),
        "update" => Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
            cap.update(value(args, 0), value(args, 1), Some(signal))
        })),
        "reorderCalculations" => Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
            cap.reorder_calculations(value(args, 0), value(args, 1), Some(signal))
        })),
        "delete" => Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
            cap.delete(value(args, 0), Some(signal))
        })),
        "removeWidget" => Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
            cap.remove_widget(value(args, 0), value(args, 1), Some(signal))
        })),
        "updateWidget" => Outcome::Promise(with_call_signal(arg(args, 2), |signal| {
            cap.update_widget(value(args, 0), value(args, 1), Some(signal))
        })),
        "deleteWidget" => Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
            cap.delete_widget(value(args, 0), Some(signal))
        })),
        "repair" => {
            let options = arg(args, 0).map(without_signal);
            Outcome::Promise(with_call_signal(arg(args, 0), |signal| {
                cap.repair(options, Some(signal))
            }))
        }
        "export" => Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
            cap.export(arg(args, 0).cloned(), Some(signal))
        })),
        "import" => {
            let options = arg(args, 1).map(without_signal).unwrap_or_else(|| json!({}));
            Outcome::Promise(with_call_signal(arg(args, 1), |signal| {
                cap.import(value(args, 0), options, Some(signal))
            }))
        }
        "activateWidget" => Outcome::Promise(
            with_call_signal(arg(args, 1), |signal| {
                cap.activate_widget(value(args, 0), Some(signal))
            })
            .convert(|r| Ok(r.to_json())),
        ),
        "notifyWidgetEvent" => {
            let event: PdfAnnotationEventKind = epdf_kernel::js::from_value(&value(args, 2))?;
            match cap.notify_widget_event(&value(args, 0), &value(args, 1), event) {
                Ok(()) => Outcome::undefined(),
                Err(error) => Outcome::Threw(error),
            }
        }
        "resolveSubmitDataset" => {
            let diagnose = h.callback(arg(args, 2).unwrap_or(&Value::Null));
            json_promise(cap.resolve_submit_dataset(
                epdf_kernel::js::from_value(&value(args, 0))?,
                epdf_kernel::js::from_value(&value(args, 1))?,
                Rc::new(move |d| {
                    let _ = diagnose.call(vec![epdf_kernel::js::to_value(&d)]);
                }),
            ))
        }
        "commitScriptFormEffects" => {
            let effects = arg(args, 0).and_then(Value::as_array).cloned().unwrap_or_default();
            json_promise(cap.commit_script_form_effects(effects, started_by(args, 1)?))
        }
        "canRead" => Outcome::Returned(json!(cap.can_read())),
        "canFill" => Outcome::Returned(json!(cap.can_fill(&value(args, 0)))),
        "canDesign" => Outcome::Returned(json!(cap.can_design())),
        "canRestoreAttribution" => Outcome::Returned(json!(cap.can_restore_attribution())),
        "canWriteScripts" => Outcome::Returned(json!(cap.can_write_scripts())),
        "onValueChanged" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_value_changed(f))
        }
        "onFieldCreated" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_field_created(f))
        }
        "onFieldUpdated" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_field_updated(f))
        }
        "onFieldDeleted" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_field_deleted(f))
        }
        "onValidationRejected" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_validation_rejected(f))
        }
        "onSubmitted" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_submitted(f))
        }
        "onResynced" => {
            let cap = cap.clone();
            hook(h, arg(args, 0), move |f| cap.on_resynced(f))
        }
        other => not_a_function(other),
    })
}

// ── the console diagnostics ───────────────────────────────────────────────────

thread_local! {
    /// The console levels this case's diagnostics plugins asked to log, and
    /// the harness they log into; `form-current` installs them.
    static DIAGNOSTICS: RefCell<(Option<Harness>, bool, bool)> = const { RefCell::new((None, false, false)) };
}

/// A diagnostics plugin: an empty workspace capability. The generator's
/// `definePlugin` declares no state, so the plugin has no slice: its state
/// is `undefined`, which a printed state leaves out.
#[derive(Clone)]
pub struct Diagnostics;

fn diagnostics_plugin(name: &str, h: &Harness) -> AnyPlugin {
    let token: Token<Diagnostics> = Token::from_any(h.token(name, None));
    define::<Value, Value>(name)
        .initial_state(epdf_kernel::undefined)
        .capability(&token, |_| Ok(Diagnostics))
        .build()
}

/// Install the console sink this case asked for, then forget the request.
fn install_console() {
    let (harness, errors, warns) = DIAGNOSTICS.with(|d| std::mem::take(&mut *d.borrow_mut()));
    let Some(log) = harness.filter(|_| errors || warns) else {
        crate::console::set_sink(None);
        return;
    };
    crate::console::set_sink(Some(Rc::new(move |level, args| {
        let first = args.first().and_then(Value::as_str).unwrap_or("");
        if !first.starts_with("[form]") {
            return;
        }
        if level == "error" && errors {
            log.log("console.error", args);
        } else if level == "warn" && warns {
            log.log("console.warn", args);
        }
    })));
}

// ── the standalone scripting driver ───────────────────────────────────────────

struct DriverState {
    realm: Option<DetachedScriptRealm>,
    controller: Option<FormScriptingController>,
}

/// The `form-scripts-current` driver's capability.
#[derive(Clone)]
pub struct StandaloneDriver {
    ctx: Ctx<Value, Value>,
    state: Rc<RefCell<DriverState>>,
}

/// The name-tree boot programs: the catalog's scripts, read lazily.
pub fn name_tree_boot_sources(
    doc: Rc<dyn epdf_kernel::engine::DocumentHandle>,
) -> Rc<dyn Fn() -> Result<Promise<Vec<String>>, Error>> {
    Rc::new(move || {
        // `doc.actions` is a required service of the engine contract, so
        // `ctx.doc.actions ? ... : null` always reads it.
        let read = doc.call("actions.get", None, Vec::new());
        Ok(Promise::spawn(async move {
            let catalog = read.await?;
            if catalog.is_null() {
                return Ok(Vec::new());
            }
            crate::value::items(&catalog, "nameTreeScripts")
                .iter()
                .map(|entry| {
                    java_script_program_from_action_tree(
                        entry.get("action").unwrap_or(&Value::Null),
                    )
                })
                .collect::<Result<Vec<_>, _>>()
        }))
    })
}

impl StandaloneDriver {
    /// `ready()`: mint the realm and build the controller on first use.
    fn ready(&self) -> Result<FormScriptingController, Error> {
        if let Some(controller) = &self.state.borrow().controller {
            return Ok(controller.clone());
        }
        let doc = self.ctx.doc().ok_or_else(|| Error::new("[form-scripts-current] no document"))?;
        let actions = self.ctx.get(&ACTIONS)?;
        let (meta_ctx, script_ctx) = (self.ctx.clone(), self.ctx.clone());
        let realm = actions
            .create_detached_script_realm(ScriptRealmTarget {
                doc: doc.clone(),
                document: Rc::new(move || meta_ctx.document().map(ScriptDocument::from)),
                boot_sources: name_tree_boot_sources(doc),
            })
            .ok_or_else(|| Error::new("scripting is off"))?;
        let port = realm.clone();
        let transaction: TransactionPort =
            Rc::new(move |body: TransactionBody| port.transaction::<Rc<dyn Any>>(body));
        let controller = FormScriptingController::new(FormScriptingControllerOptions {
            document: Rc::new(move || script_ctx.document()),
            transaction,
            budget: Some(realm.budget().clone()),
        });
        let mut state = self.state.borrow_mut();
        state.realm = Some(realm);
        state.controller = Some(controller.clone());
        Ok(controller)
    }
}

fn standalone_plugin(h: &Harness) -> AnyPlugin {
    let token: Token<StandaloneDriver> = Token::from_any(h.token("form-scripts-current", None));
    define::<Value, Value>("form-scripts-current")
        .document_scoped()
        .requires(ACTIONS.any())
        .capability(&token, move |ctx: Ctx<Value, Value>| {
            let state = Rc::new(RefCell::new(DriverState { realm: None, controller: None }));
            let cleanup = state.clone();
            ctx.cleanup_fn(move || {
                let state = cleanup.borrow();
                if let Some(controller) = &state.controller {
                    controller.destroy();
                }
                if let Some(realm) = &state.realm {
                    realm.destroy();
                }
            });
            Ok(StandaloneDriver { ctx, state })
        })
        .build()
}

fn call_driver(driver: &StandaloneDriver, method: &str, args: &[Value]) -> Outcome {
    let controller = match method {
        "commit" | "activate" | "recalculate" | "dispose" => match driver.ready() {
            Ok(controller) => controller,
            Err(error) => return Outcome::Threw(error),
        },
        other => return not_a_function(other),
    };
    let form = || Rc::new(value(args, 0));
    match method {
        "commit" => json_promise(controller.commit(form(), value(args, 1), value(args, 2))),
        "activate" => json_promise(controller.activate(form(), value(args, 1), value(args, 2))),
        "recalculate" => json_promise(controller.recalculate(form())),
        _ => {
            controller.destroy();
            if let Some(realm) = &driver.state.borrow().realm {
                realm.destroy();
            }
            Outcome::undefined()
        }
    }
}

impl HarnessPlugin for Form {
    fn factories(&self) -> Vec<&'static str> {
        vec![
            "form-current",
            "form-live-diagnostics",
            "form-script-diagnostics",
            "form-actions-current",
            "form-scripts-current",
        ]
    }

    fn build(&self, factory: &str, config: &Value, h: &Harness) -> Result<AnyPlugin, Error> {
        match factory {
            "form-live-diagnostics" => {
                DIAGNOSTICS.with(|d| {
                    let mut d = d.borrow_mut();
                    d.0 = Some(h.clone());
                    d.1 = true;
                });
                Ok(diagnostics_plugin("form-live-diagnostics", h))
            }
            "form-script-diagnostics" => {
                DIAGNOSTICS.with(|d| {
                    let mut d = d.borrow_mut();
                    d.0 = Some(h.clone());
                    d.2 = true;
                });
                Ok(diagnostics_plugin("form-script-diagnostics", h))
            }
            "form-actions-current" => Ok(epdf_plugin_actions::actions_plugin(
                epdf_plugin_actions::harness::actions_config(config, h, true)?,
            )),
            "form-scripts-current" => Ok(standalone_plugin(h)),
            _ => {
                install_console();
                Ok(form_plugin(Some(config.clone()).filter(|c| !is_undefined(c))))
            }
        }
    }

    fn tokens(&self) -> Vec<AnyToken> {
        vec![FORM.any().clone()]
    }

    fn call(
        &self,
        capability: &Rc<dyn Any>,
        method: &str,
        args: Vec<Value>,
        h: &Harness,
    ) -> Option<Outcome> {
        if let Some(driver) = capability.downcast_ref::<StandaloneDriver>() {
            return Some(call_driver(driver, method, &args));
        }
        if capability.downcast_ref::<Diagnostics>().is_some() {
            return Some(not_a_function(method));
        }
        let cap = capability.downcast_ref::<FormCapability>()?;
        Some(call_form(cap, method, &args, h).unwrap_or_else(Outcome::Threw))
    }

    fn members(&self, capability: &Rc<dyn Any>) -> Option<Vec<&'static str>> {
        if capability.downcast_ref::<StandaloneDriver>().is_some() {
            return Some(vec!["commit", "activate", "recalculate", "dispose"]);
        }
        if capability.downcast_ref::<Diagnostics>().is_some() {
            return Some(Vec::new());
        }
        capability.downcast_ref::<FormCapability>()?;
        Some(MEMBERS.to_vec())
    }
}

#[cfg(test)]
mod import_map_tests {
    use super::*;

    #[test]
    fn entries_become_the_map_and_one_that_cannot_be_read_is_an_error() {
        let given = json!([["$undefined", true], ["a", null], ["b", null, true]]);
        let map = json!({ "$undefined": true, "a": null, "b": undefined() });
        assert_eq!(import_map(given).unwrap(), map);
        for entry in [json!("a"), json!([]), json!(["a"]), json!([1, "x"]), json!(["a", "x", true])]
        {
            assert!(import_map(json!([["b", "x"], entry])).is_err(), "{entry}");
        }
    }
}
