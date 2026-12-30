//! `scripting/surface.ts`: the one place a script's result reaches the user
//! and the diagnostics. Each request follows the rule of its kind
//! (`services/policy.rs`), as an action of the document that asks the same
//! does. The app's UI adapter gets every request and decides for itself.
//!
//! Print and submit effects from the actions plane never reach this door:
//! the executor routes them after the transaction. Such effects here come
//! from the form pipeline's K/V/C/F path; a print goes to the kernel's print
//! when the host gave a printer.

use std::cell::Cell;
use std::rc::Rc;

use epdf_acrojs::{ScriptDiagnostic, ScriptDiagnosticCode, ScriptUiEffect};
use epdf_kernel::Error;
use epdf_kernel::rt;

use crate::ActionsCapability;
use crate::contract::{
    ActionContext, ActionDiagnostic, ActionDiagnosticCode, ActionSource, ActionTriggerEvent,
    ActionUiContext, AlertOptions, ScriptFailedEvent, ScriptPhase,
};
use crate::host_contract::{
    FormFocusRules, ScriptCommitContext, ScriptCommitSurface, ScriptRealmKind, ScriptSurfaceResult,
    StartedBy,
};
use crate::lifecycle::opening::own_scripts_started_by;
use crate::services::policy::Rule;
use crate::services::ui::UiEffectOutcome;
use crate::services::{Diagnose, DiagnosticPlace};
use crate::submit::intent::intent_of_submit_effect;

impl ActionsCapability {
    fn suppress(&self, message: String) {
        self.0
            .events
            .script_diagnostic_reported
            .emit(&ScriptDiagnostic { code: ScriptDiagnosticCode::UiEffectSuppressed, message });
    }

    /// Say how an effect ended, unless someone saw to it.
    fn report_outcome(
        &self,
        effect: &ScriptUiEffect,
        outcome: UiEffectOutcome,
        diagnose: &Diagnose,
    ) {
        match outcome {
            UiEffectOutcome::Done => {}
            UiEffectOutcome::Nobody => diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::NoAdapter,
                format!("script {}: nobody takes it", effect.effect_type()),
            )),
            UiEffectOutcome::Withheld(reason) => {
                self.suppress(format!("script {} withheld: {reason}", effect.effect_type()));
            }
        }
    }

    /// Put the cursor in the field a script names. The cursor is the form
    /// plugin's, not the app's UI. A field that isn't in view takes the view
    /// with it, which is going to a page.
    fn focus_field(&self, field: &str, started_by: &StartedBy, diagnose: &Diagnose) {
        let stopped_by_rule = Rc::new(Cell::new(false));
        let rules = FormFocusRules {
            may_move_view: {
                let (this, diagnose) = (self.clone(), diagnose.clone());
                let (origin, stopped) = (started_by.origin, stopped_by_rule.clone());
                Rc::new(move || {
                    let may = this.permits(Rule::Goto, origin, &diagnose);
                    stopped.set(!may);
                    may
                })
            },
        };
        let focus = self.0.ports.form_focus.borrow().clone();
        let moved = focus.is_some_and(|focus| focus(field, started_by, &rules));
        if !moved && !stopped_by_rule.get() {
            self.suppress(format!(
                "script setFocus on \"{field}\" withheld: no such field to fill in on screen, or the view must stay where it is"
            ));
        }
    }

    /// Host lens: surface a script transaction's UI effects, diagnostics and
    /// error. `Err` is an adapter that threw.
    pub fn surface_script_result(&self, result: &ScriptSurfaceResult) -> Result<(), Error> {
        self.surface_script(result, None)
    }

    /// [`surface_script_result`](Self::surface_script_result). `report` takes
    /// the diagnostics, for a script whose run has a result that lists them.
    pub(crate) fn surface_script(
        &self,
        result: &ScriptSurfaceResult,
        report: Option<Diagnose>,
    ) -> Result<(), Error> {
        let ui_context = ActionUiContext { origin: result.started_by.origin, phase: result.phase };
        let source = result.started_by.source.clone();
        // What the requests count for: the document's own scripts never count
        // for the script they started with.
        let started_by = match result.phase {
            ScriptPhase::Boot => own_scripts_started_by(&result.started_by).into(),
            ScriptPhase::User => result.started_by.clone(),
        };
        let origin = started_by.origin;
        let diagnose = report.unwrap_or_else(|| {
            self.reporter(DiagnosticPlace {
                action: Some("javascript".into()),
                source: source.clone(),
            })
        });
        for effect in &result.ui_effects {
            // A detached realm has no document surface: only alerts have a
            // valid target (the user); the rest are suppressed, observably.
            if result.realm == ScriptRealmKind::Detached
                && !matches!(effect, ScriptUiEffect::Alert { .. })
            {
                self.suppress(format!(
                    "script {} request from a detached realm suppressed: no document surface",
                    effect.effect_type()
                ));
                continue;
            }
            if let Some(intent) = intent_of_submit_effect(effect) {
                // A form-pipeline scripted submit: the same door, not awaited
                // (the form queue must not wait on submit sinks).
                let ctx = ActionContext {
                    origin,
                    source: started_by.source.clone().unwrap_or(ActionSource::Api),
                    event: started_by.event.clone().unwrap_or(ActionTriggerEvent::Activate),
                };
                let (this, diagnose) = (self.clone(), diagnose.clone());
                rt::spawn(async move {
                    this.perform_submit(intent, ctx.into(), diagnose).await;
                });
                continue;
            }
            if let ScriptUiEffect::FocusField { field } = effect {
                self.focus_field(field, &started_by, &diagnose);
                continue;
            }
            let is_print = matches!(effect, ScriptUiEffect::Print);
            // Permission, not preference.
            if is_print && !self.allows_print() {
                self.suppress("script print request withheld: doc.print is not allowed".into());
                continue;
            }
            // The latch: one dialog per outer request.
            if is_print && self.0.print_latch.get() {
                self.suppress(
                    "script print request during a document print event — suppressed (reentrant)"
                        .into(),
                );
                continue;
            }
            // The kernel's print runs /WP and /DP around it.
            let printer = self.0.document_print.clone();
            if is_print && (printer.available)() {
                if !self.permits(Rule::Print, origin, &diagnose) {
                    continue;
                }
                let (started, diagnose) = ((printer.start)(), diagnose.clone());
                rt::spawn(async move {
                    if let Err(error) = started.reaction().await {
                        diagnose(ActionDiagnostic::new(
                            ActionDiagnosticCode::TriggerFailed,
                            format!("print: {}", error.message),
                        ));
                    }
                });
                continue;
            }
            // The adapter gets every request; the rules decide for the
            // viewer's own way.
            let ui = &self.0.ui;
            let outcome = match effect {
                ScriptUiEffect::Alert { message, icon, title } => {
                    if ui.adapter_with(|adapter| adapter.alert.clone()).is_none()
                        && !self.permits(Rule::Alert, origin, &diagnose)
                    {
                        continue;
                    }
                    let options = AlertOptions {
                        origin: ui_context.origin,
                        phase: ui_context.phase,
                        icon: *icon,
                        title: title.clone(),
                    };
                    ui.alert(message, &options)?
                }
                ScriptUiEffect::GoToPage { page_index } => {
                    if ui.adapter_with(|adapter| adapter.goto_page.clone()).is_none()
                        && !self.permits(Rule::Goto, origin, &diagnose)
                    {
                        continue;
                    }
                    ui.go_to_page(*page_index, &ui_context, &started_by)?
                }
                _ => match ui.adapter_with(|adapter| adapter.print.clone()) {
                    Some(print) => {
                        print(Some(&ui_context))?;
                        UiEffectOutcome::Done
                    }
                    None => UiEffectOutcome::Nobody,
                },
            };
            self.report_outcome(effect, outcome, &diagnose);
        }
        for diagnostic in &result.diagnostics {
            self.0.events.script_diagnostic_reported.emit(diagnostic);
        }
        if let Some(error) = &result.error {
            self.0.events.script_failed.emit(&ScriptFailedEvent { error: error.clone(), source });
        }
        Ok(())
    }

    /// Host lens: surface a K/V/C/F commit as up to two results, the boot
    /// phase (only when it produced effects) and the user phase (always: it
    /// carries the diagnostics and the error).
    pub fn surface_script_commit(
        &self,
        commit: &ScriptCommitSurface,
        context: &ScriptCommitContext,
    ) -> Result<(), Error> {
        for phase in [ScriptPhase::Boot, ScriptPhase::User] {
            let ui_effects: Vec<ScriptUiEffect> = commit
                .ui_effects
                .iter()
                .filter(|e| e.phase == phase)
                .map(|e| e.effect.clone())
                .collect();
            if ui_effects.is_empty() && phase == ScriptPhase::Boot {
                continue;
            }
            let user = phase == ScriptPhase::User;
            self.surface_script_result(&ScriptSurfaceResult {
                ui_effects,
                diagnostics: if user { commit.diagnostics.clone() } else { Vec::new() },
                error: if user { commit.error.clone() } else { None },
                started_by: context.started_by.clone(),
                phase,
                realm: context.realm,
            })?;
        }
        Ok(())
    }
}
