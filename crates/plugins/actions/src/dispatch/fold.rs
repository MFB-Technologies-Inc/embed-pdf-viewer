//! `dispatch/fold.ts`: aggregate step statuses. A step failure never skips
//! its siblings; this only folds what each step reported. Pure.

use crate::contract::{
    ActionDiagnostic, ActionResultStatus, ActionStepResult, ActionTriggerResult,
};

/// `foldSteps(steps, diagnostics, startUp)`. `start_up`: what became of the
/// document's start-up scripts, which have no step of their own.
pub fn fold_steps(
    steps: Vec<ActionStepResult>,
    diagnostics: Vec<ActionDiagnostic>,
    start_up: Option<ActionResultStatus>,
) -> ActionTriggerResult {
    let statuses: Vec<ActionResultStatus> =
        steps.iter().map(|step| step.result.status).chain(start_up).collect();
    let all = |s: ActionResultStatus| statuses.iter().all(|status| *status == s);
    let status = if statuses.is_empty() {
        ActionResultStatus::Inert
    } else if all(ActionResultStatus::Refused) {
        ActionResultStatus::Refused
    } else if all(ActionResultStatus::Inert) {
        ActionResultStatus::Inert
    } else if all(ActionResultStatus::Executed) {
        ActionResultStatus::Executed
    } else {
        ActionResultStatus::Partial
    };
    ActionTriggerResult { status, steps, diagnostics }
}
