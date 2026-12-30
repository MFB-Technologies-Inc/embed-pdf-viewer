//! `lifecycle/opening.ts`: what a document does by itself as it opens, its
//! opening actions and its own scripts (the catalog's name tree). Those
//! scripts start with its opening actions, or with the first script that runs
//! before them. That can be a script the user started, so what the document's
//! own scripts ask for never counts as the user's.

use crate::contract::{
    ActionContext, ActionOrigin, ActionSource, ActionTriggerEvent, ActionUiContext,
    DocumentTriggerEvent, ScriptPhase,
};
use crate::host_contract::{HostActionContext, StartedBy, StartedView};

/// `OPENING`: the context of everything a document does by itself as it opens.
pub(crate) fn opening_context() -> HostActionContext {
    HostActionContext {
        context: ActionContext {
            origin: ActionOrigin::Lifecycle,
            source: ActionSource::Document,
            event: ActionTriggerEvent::Document { event: DocumentTriggerEvent::Open },
        },
        view: Some(StartedView::Opening),
    }
}

/// `ownScriptsStartedBy(first)`: what the document's own scripts count for,
/// by the script they start with. A page comes up as the document opens; a
/// click, a value, a pointer and a save come later, when the reader is
/// somewhere already.
pub(crate) fn own_scripts_started_by(first: &StartedBy) -> HostActionContext {
    let opens = first.view == Some(StartedView::Opening)
        || matches!(first.event, Some(ActionTriggerEvent::Page { .. }));
    HostActionContext {
        view: Some(if opens { StartedView::Opening } else { StartedView::Stays }),
        ..opening_context()
    }
}

/// `originOfRequest(uiContext)`: the origin the rules read for what a script
/// asks. The document's own scripts never count as the user's.
pub(crate) fn origin_of_request(request: &ActionUiContext) -> ActionOrigin {
    match request.phase {
        ScriptPhase::Boot => ActionOrigin::Lifecycle,
        ScriptPhase::User => request.origin,
    }
}
