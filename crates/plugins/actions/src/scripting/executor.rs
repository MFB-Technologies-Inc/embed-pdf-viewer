//! `scripting/executor.ts`: the document's scripts. The `javascript` executor
//! runs one node in one host transaction: prefetch, the start-up scripts
//! (once), run, commit and surface, all inside the boundary.
//! `start_own_scripts` runs the start-up scripts by themselves, as the
//! document opens. Print and submit effects are external: replayed after the
//! transaction releases, still inside the queue operation that ran the
//! scripts.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_acrojs::js::number_to_string as num;
use epdf_acrojs::{
    ScriptEventInput, ScriptEventKind, ScriptOutput, ScriptTransaction, ScriptUiEffect,
    ScriptWorldInput,
};
use epdf_kernel::Error;
use epdf_kernel::geometry::PageRef;
use epdf_kernel::rt::{self, Promise};
use serde_json::Value;

use super::world::script_event_for;
use crate::ActionsCapability;
use crate::contract::{
    ActionDiagnostic, ActionDiagnosticCode, ActionExecutorResult, ActionResultStatus, ActionSource,
    ActionUiContext, ScriptPhase,
};
use crate::host_contract::{
    AnnotCommitEntry, AnnotCommitStatus, FormCommitStatus, HostActionContext, ScriptRealmKind,
    ScriptSurfaceResult, StartedBy,
};
use crate::lifecycle::opening::{opening_context, own_scripts_started_by};
use crate::services::ports::ExecutorKind;
use crate::services::{Diagnose, get, str_of};
use crate::submit::intent::intent_of_submit_effect;

/// What one transaction's scripts ask of the outside (a print, a submit),
/// kept until the transaction is over.
type External = Rc<RefCell<Vec<(ScriptUiEffect, ScriptPhase)>>>;

/// Print and submit effects are external: the /WP and /DP wrap runs action
/// trees (which may need their own transactions) and the submit dataset must
/// be resolved from post-commit truth, so both run after the transaction
/// releases, still inside the queued operation. Answers the others.
fn split_external(
    output: &ScriptOutput,
    phase: ScriptPhase,
    external: &External,
) -> Vec<ScriptUiEffect> {
    let (outside, rest) = output.ui_effects.iter().cloned().partition(|effect| {
        matches!(effect, ScriptUiEffect::Print | ScriptUiEffect::SubmitForm { .. })
    });
    let outside: Vec<ScriptUiEffect> = outside;
    external.borrow_mut().extend(outside.into_iter().map(|effect| (effect, phase)));
    rest
}

/// What became of the start-up scripts.
#[derive(Clone)]
struct StartUp {
    error: Option<String>,
    failed: bool,
}

/// The form as it was read, and the world a script runs in.
type Built = (Rc<Value>, ScriptWorldInput);

impl ActionsCapability {
    /// `registerScriptExecutor(...)`: with a realm, `javascript` is this
    /// executor.
    pub(crate) fn register_script_executor(&self) {
        if self.0.script_host.is_some() {
            self.install_executor("javascript", ExecutorKind::Script);
        }
    }

    /// Commit one run's document effects through the owner sinks in the
    /// declared order (form first, then annotations); the first failure
    /// skips the rest across both streams. The calculations its form effects
    /// cause count for what started the run. The failure summary, if any.
    async fn commit_script_output(
        self,
        output: ScriptOutput,
        started_by: StartedBy,
        diagnose: Diagnose,
    ) -> Result<Option<String>, Error> {
        let mut failure: Option<String> = None;
        if !output.form_effects.is_empty() {
            let sink = self.0.ports.form_commit_sink.borrow().clone();
            match sink {
                None => diagnose(ActionDiagnostic::new(
                    ActionDiagnosticCode::NoCommitSink,
                    format!(
                        "script form effects dropped: no form commit sink registered ({})",
                        output.form_effects.len()
                    ),
                )),
                Some(sink) => {
                    let result = sink(output.form_effects.clone(), &started_by)?.await?;
                    if result.status == FormCommitStatus::Failed {
                        failure = Some(format!(
                            "form effects: {}",
                            result.error.unwrap_or_else(|| "failed".into())
                        ));
                    }
                }
            }
        }
        if !output.annot_effects.is_empty() {
            let sink = self.0.ports.annot_commit_sink.borrow().clone();
            if failure.is_some() {
                diagnose(ActionDiagnostic::new(
                    ActionDiagnosticCode::ExecutorFailed,
                    format!(
                        "script annot effects skipped after form failure ({})",
                        output.annot_effects.len()
                    ),
                ));
            } else if let Some(sink) = sink {
                let entries = output
                    .annot_effects
                    .iter()
                    .map(|effect| {
                        let by_number = str_of(&effect.annot_ref, "kind") == "objectNumber";
                        AnnotCommitEntry {
                            annot_object_number: if by_number {
                                get(&effect.annot_ref, "objectNumber")
                                    .and_then(Value::as_f64)
                                    .unwrap_or(f64::NAN)
                            } else {
                                -1.0
                            },
                            page: if by_number {
                                get(&effect.annot_ref, "page").and_then(PageRef::from_json)
                            } else {
                                None
                            },
                            patch: effect.patch.clone(),
                        }
                    })
                    .collect();
                let result = sink(entries)?.await?;
                if let Some(bad) =
                    result.results.iter().find(|e| e.status == AnnotCommitStatus::Failed)
                {
                    failure = Some(format!(
                        "annotation {}: {}",
                        num(bad.annot_object_number),
                        bad.error.clone().unwrap_or_else(|| "failed".into())
                    ));
                }
            } else {
                diagnose(ActionDiagnostic::new(
                    ActionDiagnosticCode::NoCommitSink,
                    format!(
                        "script annot effects dropped: no annotation commit sink registered ({})",
                        output.annot_effects.len()
                    ),
                ));
            }
        }
        if let Some(failure) = &failure {
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::ExecutorFailed,
                format!("script commit: {failure}"),
            ));
        }
        Ok(failure)
    }

    /// `replayExternal(external, actionContext, diagnose)`.
    async fn replay_external(
        self,
        external: External,
        action_ctx: HostActionContext,
        diagnose: Diagnose,
    ) -> Result<(), Error> {
        for (effect, phase) in external.take() {
            let Some(intent) = intent_of_submit_effect(&effect) else {
                let ui = ActionUiContext { origin: action_ctx.origin, phase };
                rt::returned(self.clone().fire_print_through_adapter(Some(ui), diagnose.clone()))
                    .await?;
                continue;
            };
            let asks = match phase {
                ScriptPhase::Boot => own_scripts_started_by(&action_ctx.clone().into()),
                ScriptPhase::User => action_ctx.clone(),
            };
            rt::returned(self.clone().perform_submit(intent, asks, diagnose.clone())).await;
        }
        Ok(())
    }

    /// Run the document's start-up scripts in this transaction, unless they
    /// ran. Their effects belong to it, and what went wrong in them only
    /// degrades, never blocks. Answers the world a script that follows runs
    /// in, read again when they changed something, and what became of them,
    /// `None` when they ran before.
    async fn start_in(
        self,
        transaction: ScriptTransaction,
        pon: u32,
        action_ctx: HostActionContext,
        external: External,
        diagnose: Diagnose,
    ) -> Result<(Built, Option<StartUp>), Error> {
        let built = rt::returned(self.clone().script_world_for(pon)).await?;
        let mut event = ScriptEventInput::of(ScriptEventKind::NameTreeBoot);
        event.event_type = Some("Doc".into());
        event.name = Some("Open".into());
        let world = ScriptWorldInput { event, ..built.1.clone() };
        let Some(boot) = transaction.boot(world, None).await? else { return Ok((built, None)) };
        let started_by: StartedBy = action_ctx.into();
        let own = own_scripts_started_by(&started_by).into();
        let failure =
            rt::returned(self.clone().commit_script_output(boot.clone(), own, diagnose.clone()))
                .await?;
        self.surface_script(
            &ScriptSurfaceResult {
                ui_effects: split_external(&boot, ScriptPhase::Boot, &external),
                diagnostics: boot.diagnostics.clone(),
                error: boot.error.clone(),
                started_by,
                phase: ScriptPhase::Boot,
                realm: ScriptRealmKind::Document,
            },
            Some(diagnose),
        )?;
        let changed = !boot.form_effects.is_empty() || !boot.annot_effects.is_empty();
        let built = if changed { rt::returned(self.script_world_for(pon)).await? } else { built };
        let failed = boot.error.is_some() || failure.is_some();
        Ok((built, Some(StartUp { error: boot.error.map(|error| error.message), failed })))
    }

    /// `startOwnScripts(diagnose)`: the document's start-up scripts as it
    /// opens. Answers what became of them, `None` when there was nothing to
    /// run or they ran already. They are no node of an action, so they take
    /// none of the script nodes one dispatch may run.
    pub(crate) async fn start_own_scripts(
        self,
        diagnose: Diagnose,
    ) -> Result<Option<ActionResultStatus>, Error> {
        let (Some(realm), Some(pon)) = (self.own_realm(), self.first_pon()) else {
            return Ok(None);
        };
        let external = External::default();
        let starts = {
            let (this, external, diagnose) = (self.clone(), external.clone(), diagnose.clone());
            move |transaction| {
                let start = this.start_in(transaction, pon, opening_context(), external, diagnose);
                Ok(Promise::spawn(start))
            }
        };
        let (_, start_up) = realm.transaction(starts).await?;
        rt::returned(self.replay_external(external, opening_context(), diagnose.clone())).await?;
        let Some(StartUp { error, failed }) = start_up else { return Ok(None) };
        if let Some(error) = error {
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::ExecutorFailed,
                format!("start-up scripts: {error}"),
            ));
        }
        Ok(Some(if failed { ActionResultStatus::Partial } else { ActionResultStatus::Executed }))
    }

    /// The executor body for one `javascript` node.
    pub(crate) async fn script_executor(
        self,
        node: Value,
        action_ctx: HostActionContext,
        diagnose: Diagnose,
    ) -> Result<ActionExecutorResult, Error> {
        if str_of(&node, "type") != "javascript" {
            return Ok(ActionExecutorResult::Inert { reason: "not a JS node".into() });
        }
        let Some(realm) = self.own_realm() else {
            return Ok(ActionExecutorResult::Inert { reason: "no document".into() });
        };
        let node_cap = self.0.environment.max_script_nodes_per_dispatch.unwrap_or(16.0);
        if self.0.script_nodes.get() >= node_cap {
            return Ok(ActionExecutorResult::Inert {
                reason: format!("dispatch script budget exhausted ({} JS nodes)", num(node_cap)),
            });
        }
        self.0.script_nodes.set(self.0.script_nodes.get() + 1.0);
        let pon = match &action_ctx.source {
            ActionSource::Widget { page, .. }
            | ActionSource::Page { page }
            | ActionSource::Annotation { page, .. } => Some(page.page_object_number),
            ActionSource::Link { page: Some(page), .. } => Some(page.page_object_number),
            _ => self.first_pon(),
        };
        let Some(pon) = pon else {
            return Ok(ActionExecutorResult::Inert {
                reason: "no page to anchor the world on".into(),
            });
        };
        let external = External::default();
        let script = str_of(&node, "script").to_string();
        let runs = {
            let (this, ctx, external, diagnose) =
                (self.clone(), action_ctx.clone(), external.clone(), diagnose.clone());
            async move |transaction: ScriptTransaction| {
                let ((snapshot, world), _) = rt::returned(this.clone().start_in(
                    transaction.clone(),
                    pon,
                    ctx.clone(),
                    external.clone(),
                    diagnose.clone(),
                ))
                .await?;
                let event = script_event_for(&ctx, &snapshot);
                let output =
                    transaction.run(&script, ScriptWorldInput { event, ..world }, None).await?;
                this.surface_script(
                    &ScriptSurfaceResult {
                        ui_effects: split_external(&output, ScriptPhase::User, &external),
                        diagnostics: output.diagnostics.clone(),
                        error: output.error.clone(),
                        started_by: ctx.clone().into(),
                        phase: ScriptPhase::User,
                        realm: ScriptRealmKind::Document,
                    },
                    Some(diagnose.clone()),
                )?;
                if let Some(error) = &output.error {
                    return Ok(ActionExecutorResult::Failed { error: error.message.clone() });
                }
                let commit = this.commit_script_output(output, ctx.into(), diagnose);
                Ok(match rt::returned(commit).await? {
                    Some(error) => ActionExecutorResult::Failed { error },
                    None => ActionExecutorResult::Executed,
                })
            }
        };
        let outcome =
            realm.transaction(move |transaction| Ok(Promise::spawn(runs(transaction)))).await?;
        rt::returned(self.replay_external(external, action_ctx, diagnose)).await?;
        Ok(outcome)
    }
}
