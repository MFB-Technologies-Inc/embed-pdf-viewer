//! `services/policy.ts`: the policy matrix (kind × origin → decision), the
//! fixed `never` and unsupported sets, the decision for an action node, and
//! the one for something a script or the document's opening asks for. The
//! setting itself (its defaults and its merge) is the plugin's settings.

use serde_json::Value;

use super::{Diagnose, str_of};
use crate::ActionsCapability;
use crate::contract::{
    ActionDiagnostic, ActionDiagnosticCode, ActionOrigin, ActionPolicy, ActionPolicyDecision,
    ActionPolicyPatch, ActionPolicyRow, OpenSequence,
};

const ALLOW_ALL: ActionPolicyRow = ActionPolicyRow {
    user: ActionPolicyDecision::Allow,
    hover: ActionPolicyDecision::Allow,
    lifecycle: ActionPolicyDecision::Allow,
};
const ON_USER_ONLY: ActionPolicyRow = ActionPolicyRow {
    user: ActionPolicyDecision::Allow,
    hover: ActionPolicyDecision::Block,
    lifecycle: ActionPolicyDecision::Block,
};

/// Never executable, not configurable: diagnostics only.
const NEVER_TYPES: &[&str] =
    &["launch", "goto-remote", "goto-embedded", "sound", "movie", "import-data"];
/// Recognized types with no interpreter.
const UNSUPPORTED_TYPES: &[&str] =
    &["rendition", "thread", "set-ocg-state", "transition", "goto-3d-view", "unknown"];
/// Document-lifetime node types: engine mutations, committed in walk order.
pub(crate) const DOCUMENT_TYPES: &[&str] = &["reset-form", "javascript"];

/// `ACTIONS_DEFAULTS.policy.alert`.
pub(crate) fn default_alert_row() -> ActionPolicyRow {
    ActionPolicyRow { lifecycle: ActionPolicyDecision::Report, ..ALLOW_ALL }
}

/// `ACTIONS_DEFAULTS.policy`.
pub fn default_policy() -> ActionPolicy {
    ActionPolicy {
        goto: ALLOW_ALL,
        named: ALLOW_ALL,
        hide: ALLOW_ALL,
        reset_form: ALLOW_ALL,
        javascript: ALLOW_ALL,
        // No auto-opened tabs: only a real user activation reaches the adapter.
        uri: ActionPolicyRow {
            user: ActionPolicyDecision::Allow,
            hover: ActionPolicyDecision::Report,
            lifecycle: ActionPolicyDecision::Report,
        },
        // What an opening document or a pointer passing over it asks to print
        // or submit is stopped quietly.
        print: ON_USER_ONLY,
        submit_form: ON_USER_ONLY,
        alert: default_alert_row(),
    }
}

/// `mergePolicy(base, patch)`: row-wise; a patch names only the origins it
/// changes, and an absent or empty row is left alone.
pub fn merge_policy(base: &ActionPolicy, patch: Option<&ActionPolicyPatch>) -> ActionPolicy {
    let Some(patch) = patch else { return base.clone() };
    let mut next = base.clone();
    let pick = |row: &mut ActionPolicyRow, over: &Option<_>| {
        if let Some(over) = over {
            *row = row.merged(over);
        }
    };
    pick(&mut next.goto, &patch.goto);
    pick(&mut next.named, &patch.named);
    pick(&mut next.hide, &patch.hide);
    pick(&mut next.reset_form, &patch.reset_form);
    pick(&mut next.javascript, &patch.javascript);
    pick(&mut next.uri, &patch.uri);
    pick(&mut next.print, &patch.print);
    pick(&mut next.submit_form, &patch.submit_form);
    pick(&mut next.alert, &patch.alert);
    next
}

/// What a script, or the document as it opens, asks for: the policy row it
/// follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Goto,
    Javascript,
    Print,
    SubmitForm,
    Alert,
}

impl Rule {
    fn as_str(self) -> &'static str {
        match self {
            Rule::Goto => "goto",
            Rule::Javascript => "javascript",
            Rule::Print => "print",
            Rule::SubmitForm => "submit-form",
            Rule::Alert => "alert",
        }
    }

    fn of(self, policy: &ActionPolicy) -> &ActionPolicyRow {
        match self {
            Rule::Goto => &policy.goto,
            Rule::Javascript => &policy.javascript,
            Rule::Print => &policy.print,
            Rule::SubmitForm => &policy.submit_form,
            Rule::Alert => &policy.alert,
        }
    }
}

/// `isPrintVerb(node)`.
pub(crate) fn is_print_verb(node: &Value) -> bool {
    str_of(node, "type") == "named" && str_of(node, "name") == "Print"
}

/// A decision, or one of the two fixed verdicts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Policy(ActionPolicyDecision),
    Never,
    Unsupported,
}

impl ActionPolicyDecision {
    /// Whether it lets the thing happen.
    pub(crate) fn lets(self) -> bool {
        matches!(self, ActionPolicyDecision::Allow | ActionPolicyDecision::Adapter)
    }
}

impl ActionsCapability {
    /// `decisionFor(node, origin)`, against the live policy.
    pub(crate) fn decision_for(&self, node: &Value, origin: ActionOrigin) -> Decision {
        let kind = str_of(node, "type");
        if NEVER_TYPES.contains(&kind) {
            return Decision::Never;
        }
        if UNSUPPORTED_TYPES.contains(&kind) {
            return Decision::Unsupported;
        }
        let policy = self.current_policy();
        if is_print_verb(node) {
            return Decision::Policy(policy.print.get(origin));
        }
        match policy.row(kind) {
            Some(row) => Decision::Policy(row.get(origin)),
            None => Decision::Unsupported,
        }
    }

    /// The live policy: read at decision time, never captured.
    pub(crate) fn current_policy(&self) -> ActionPolicy {
        self.settings_now().policy
    }

    /// Whether the rules let this kind of thing happen for this origin.
    #[allow(dead_code)] // its caller is the open sequence's start-up scripts
    pub(crate) fn rule_allows(&self, rule: Rule, origin: ActionOrigin) -> bool {
        rule.of(&self.current_policy()).get(origin).lets()
    }

    /// [`rule_allows`](Self::rule_allows) for something that is about to
    /// happen: a `report` rule says that it doesn't, a `block` rule stops it
    /// quietly.
    pub(crate) fn permits(&self, rule: Rule, origin: ActionOrigin, diagnose: &Diagnose) -> bool {
        let decision = rule.of(&self.current_policy()).get(origin);
        if decision == ActionPolicyDecision::Report {
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::Blocked,
                format!("{}: policy 'report' for origin '{}'", rule.as_str(), origin.as_str()),
            ));
        }
        decision.lets()
    }

    /// Whether the document's start-up scripts may do anything: its opening
    /// actions run, and the rules let a script of the document run by itself.
    #[allow(dead_code)] // its caller is the open sequence's start-up scripts
    pub(crate) fn starts_scripts(&self) -> bool {
        let settings = self.settings_now();
        settings.triggers.document
            && settings.open_sequence != OpenSequence::Off
            && self.rule_allows(Rule::Javascript, ActionOrigin::Lifecycle)
    }
}

#[cfg(test)]
mod tests {
    use plugin_conformance::test_kernel::{TestKernel, one_document};
    use serde_json::json;

    use super::*;
    use crate::{ACTIONS, ActionsConfig, ActionsSettingsPatch, TriggerGates, actions_plugin};

    #[test]
    fn start_up_scripts_start_unless_a_setting_or_the_javascript_rule_stops_them() {
        let config =
            ActionsConfig { open_sequence: Some(OpenSequence::Headless), ..Default::default() };
        let kernel = TestKernel::open(vec![actions_plugin(config)], one_document()).unwrap();
        let actions = kernel.capability(&ACTIONS).unwrap();
        assert!(actions.starts_scripts());
        let rule = |decision: &str| ActionsSettingsPatch {
            policy: Some(
                serde_json::from_value(json!({ "javascript": { "lifecycle": decision } })).unwrap(),
            ),
            ..Default::default()
        };
        let triggers = |document| ActionsSettingsPatch {
            triggers: Some(TriggerGates { document: Some(document), ..Default::default() }),
            ..Default::default()
        };
        let sequence = |open_sequence| ActionsSettingsPatch {
            open_sequence: Some(open_sequence),
            ..Default::default()
        };
        for (off, on) in [
            (rule("report"), rule("allow")),
            (rule("block"), rule("adapter")),
            (triggers(false), triggers(true)),
            (sequence(OpenSequence::Off), sequence(OpenSequence::Auto)),
        ] {
            actions.update_settings(&off);
            assert!(!actions.starts_scripts());
            actions.update_settings(&on);
            assert!(actions.starts_scripts());
        }
    }
}
