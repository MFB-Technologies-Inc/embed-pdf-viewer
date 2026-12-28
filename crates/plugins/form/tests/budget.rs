//! Kept divergence H4: the transaction's time budget runs on the host's
//! monotonic clock. The sandbox burns wall time while the virtual clock
//! stands still, as it does inside one host drain, and the chain still runs
//! out of time. The TypeScript measures with `Date.now()`, which a real
//! host advances, so it reaches the same arm.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use epdf_acrojs::{
    ScriptBudget, ScriptDocumentInput, ScriptEnvironment, ScriptHost, ScriptHostOptions,
    ScriptInput, ScriptOutput, ScriptSandbox, ScriptSandboxFactory,
};
use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use epdf_plugin_form::{
    FormScriptingController, FormScriptingControllerOptions, ScriptStatus, TransactionBody,
    TransactionPort,
};
use serde_json::{Value, json};

/// Puts the host's clock back when the test ends, however it ends.
struct ClockGuard;

impl Drop for ClockGuard {
    fn drop(&mut self) {
        rt::set_monotonic_clock(None);
    }
}

/// Each run takes 30 ms of wall time and none of the virtual clock.
struct SlowSandbox {
    wall: Rc<Cell<f64>>,
    runs: Rc<Cell<usize>>,
}

impl ScriptSandbox for SlowSandbox {
    fn destroyed(&self) -> bool {
        false
    }
    fn boot(
        &self,
        _: &[String],
        _: &ScriptInput,
        _: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        Ok(ScriptOutput::empty())
    }
    fn run(
        &self,
        _: &str,
        _: &ScriptInput,
        _: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        self.runs.set(self.runs.get() + 1);
        self.wall.set(self.wall.get() + 30.0);
        Ok(ScriptOutput::empty())
    }
    fn destroy(&self) {}
}

fn field_ref(n: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

fn script(source: &str) -> Value {
    json!({
        "root": { "type": "javascript", "subtype": "JavaScript", "script": source, "next": [] },
        "incomplete": false, "warnings": []
    })
}

fn text(n: u32, calculate: bool) -> Value {
    let page = json!({ "kind": "objectNumber", "objectNumber": 1 });
    let mut field = json!({
        "ref": field_ref(n), "name": format!("f{n}"), "origin": "acroform",
        "readOnly": false, "required": false, "noExport": false,
        "alternateName": null, "mappingName": null,
        "valueEntry": { "kind": "scalar", "value": "1" }, "defaultValueEntry": { "kind": "none" },
        "groupId": null, "createdBy": null, "createdAt": null, "filledBy": null,
        "filledByName": null, "filledAt": null, "importedBy": null,
        "widgets": [{
            "ref": { "kind": "objectNumber", "page": page, "objectNumber": 100 + n },
            "objectNumber": 100 + n, "page": page
        }],
        "kind": "text", "value": "1", "defaultValue": "", "maxLength": null,
        "multiline": false, "password": false, "comb": false
    });
    if calculate {
        field["actions"] = json!({ "calculate": script("while(true){}") });
    }
    field
}

/// The form's scripts over a realm that `sandbox_factory` makes.
fn controller(sandbox_factory: ScriptSandboxFactory) -> FormScriptingController {
    let host = ScriptHost::new(ScriptHostOptions {
        sandbox_factory,
        document: Rc::new(|| ScriptDocumentInput {
            id: "a".into(),
            file_name: "a.pdf".into(),
            page_count: 1.0,
            page_number: 0.0,
        }),
        identity: Rc::new(Default::default),
        environment: Rc::new(|_| ScriptEnvironment {
            now_ms: 0.0,
            utc_offset_minutes: 0.0,
            random_seed: 1.0,
        }),
        boot_sources: Rc::new(|| Ok(Promise::resolved(Vec::new()))),
        budget: None,
    });
    let transaction: TransactionPort =
        Rc::new(move |body: TransactionBody| host.transaction::<Rc<dyn Any>>(body));
    FormScriptingController::new(FormScriptingControllerOptions {
        document: Rc::new(|| None),
        transaction,
        budget: None,
    })
}

#[test]
fn the_transaction_budget_runs_on_wall_time() {
    rt::reset();
    let wall = Rc::new(Cell::new(0.0));
    let clock = wall.clone();
    rt::set_monotonic_clock(Some(Rc::new(move || clock.get())));
    let _clock = ClockGuard;

    let fields: Vec<Value> = (1..=6).map(|n| text(n, n > 1)).collect();
    let order: Vec<Value> = (2..=6).map(field_ref).collect();
    let form = Rc::new(json!({
        "formKind": "acroform", "needsAppearances": false,
        "fields": fields, "widgets": [], "calculationOrder": order,
    }));

    let runs = Rc::new(Cell::new(0));
    let (sandbox_wall, sandbox_runs) = (wall.clone(), runs.clone());
    let controller = controller(Rc::new(move || {
        let sandbox: Rc<dyn ScriptSandbox> =
            Rc::new(SlowSandbox { wall: sandbox_wall.clone(), runs: sandbox_runs.clone() });
        Promise::resolved(sandbox)
    }));

    let commit = controller.commit(form, field_ref(1), json!({ "value": "2" }));
    rt::run_until_stalled();
    let result = commit.peek().expect("settled").expect("a result");

    assert_eq!(rt::now(), 0.0, "the virtual clock never moved");
    assert_eq!(result.status, ScriptStatus::Failed);
    assert_eq!(
        result.error.map(|e| e.message).as_deref(),
        Some("Form script transaction timed out")
    );
    // 50 ms buys two 30 ms runs; the third never reaches the sandbox.
    assert_eq!(runs.get(), 2);
}

/// The sandbox the native hosts run, which takes only a whole number of
/// milliseconds, over an engine whose runs take a fraction of one.
#[cfg(not(target_arch = "wasm32"))]
mod whole_milliseconds {
    use std::sync::{Arc, Mutex};

    use epdf_ffi::HostError;
    use epdf_plugin_actions::ffi::sandbox::{
        ScriptEngine, ScriptEngineFactory, ScriptEvaluation, sandbox_factory,
    };
    use epdf_plugin_form::FormScriptResult;

    use super::*;

    /// Every script takes `step` ms, and `sum<n>` sets field `n` to `7`.
    struct Engine {
        step: f64,
        wall: Mutex<f64>,
        /// The time limit of each script run.
        limits: Mutex<Vec<u32>>,
    }

    impl ScriptEngine for Engine {
        fn evaluate(&self, program: String, time_limit_ms: u32) -> ScriptEvaluation {
            if program.contains("typeof globalThis.__acrojsRun") {
                return ScriptEvaluation::Value { json: "\"function\"".into() };
            }
            let mut output = ScriptOutput::empty();
            if program.contains("globalThis.__acrojsRun(") {
                *self.wall.lock().unwrap() += self.step;
                self.limits.lock().unwrap().push(time_limit_ms);
                output.form_effects = (2..=3)
                    .filter(|n| program.contains(&format!("sum{n}")))
                    .map(|n| written(n, "7"))
                    .collect();
            }
            ScriptEvaluation::Value { json: serde_json::to_string(&output).unwrap() }
        }
        fn dispose(&self) {}
    }

    struct Factory(Arc<Engine>);

    impl ScriptEngineFactory for Factory {
        fn create(&self) -> Result<Arc<dyn ScriptEngine>, HostError> {
            Ok(self.0.clone())
        }
    }

    /// The effect that sets field `n` to `value`.
    fn written(n: u32, value: &str) -> Value {
        json!({ "kind": "setValue", "ref": field_ref(n), "value": { "value": value } })
    }

    fn calculated(n: u32) -> Value {
        let mut field = text(n, true);
        field["actions"]["calculate"] = script(&format!("sum{n}"));
        field
    }

    /// `f1` of `fields` written, each script run taking `step` ms: what the
    /// scripts made of it, and the time limit each run had.
    fn commit(step: f64, fields: Vec<Value>, order: &[u32]) -> (FormScriptResult, Vec<u32>) {
        rt::reset();
        let engine = Arc::new(Engine { step, wall: Mutex::new(0.25), limits: Mutex::default() });
        let clock = engine.clone();
        rt::set_monotonic_clock(Some(Rc::new(move || *clock.wall.lock().unwrap())));
        let _clock = ClockGuard;
        let form = Rc::new(json!({
            "formKind": "acroform", "needsAppearances": false, "fields": fields, "widgets": [],
            "calculationOrder": order.iter().copied().map(field_ref).collect::<Vec<_>>(),
        }));
        let controller = controller(sandbox_factory(Arc::new(Factory(engine.clone()))));
        let commit = controller.commit(form, field_ref(1), json!({ "value": "2" }));
        rt::run_until_stalled();
        let result = commit.peek().expect("settled").expect("a result");
        let limits = engine.limits.lock().unwrap().clone();
        (result, limits)
    }

    #[test]
    fn two_calculated_fields_update_from_one_write() {
        let fields = vec![text(1, false), calculated(2), calculated(3)];
        let (result, limits) = commit(0.3, fields, &[2, 3]);
        assert_eq!(result.error, None);
        assert_eq!(result.status, ScriptStatus::Accepted);
        assert_eq!(result.effects, [written(1, "2"), written(2, "7"), written(3, "7")]);
        assert_eq!(limits, [50, 49]);
    }

    #[test]
    fn a_calculate_and_a_format_script_run_in_one_write() {
        let mut total = calculated(2);
        total["actions"]["format"] = script("format");
        let (result, limits) = commit(0.3, vec![text(1, false), total], &[2]);
        assert_eq!(result.error, None);
        assert_eq!(result.status, ScriptStatus::Accepted);
        assert_eq!(limits, [50, 49]);
    }

    /// 50 ms less 49.4 leaves no whole millisecond: the second script never
    /// starts.
    #[test]
    fn less_than_a_millisecond_left_is_a_timeout() {
        let fields = vec![text(1, false), calculated(2), calculated(3)];
        let (result, limits) = commit(49.4, fields, &[2, 3]);
        assert_eq!(result.status, ScriptStatus::Failed);
        assert_eq!(
            result.error.map(|e| e.message).as_deref(),
            Some("Form script transaction timed out")
        );
        assert_eq!(limits, [50]);
    }
}
