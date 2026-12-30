//! `services/events.ts`: the plugin's events. Fact events fire from the
//! fields mirror (`sync/fields.rs`). Payloads are the TypeScript's event
//! objects, as JSON.

use epdf_kernel::event_hook::EventHookSource;
use epdf_kernel::{Controller, Error, Unsubscribe};
use serde_json::Value;

pub struct Events {
    pub value_changed: EventHookSource<Value>,
    pub field_created: EventHookSource<Value>,
    pub field_updated: EventHookSource<Value>,
    pub field_deleted: EventHookSource<Value>,
    pub validation_rejected: EventHookSource<Value>,
    /// `{ entries, url, method, format }`: a form handed over to be sent.
    pub submitted: EventHookSource<Value>,
    pub resynced: EventHookSource<Value>,
    pub focus_changed: EventHookSource<Value>,
    /// `{ groupId }`: the group fields placed with a tool go in changed.
    pub design_group_changed: EventHookSource<Value>,
    /// `{ groups }`: `setGroups()` changed who the document's groups are.
    pub groups_changed: EventHookSource<Value>,
}

impl Events {
    /// `createEvents(ctx)`.
    pub fn new(cx: &Controller<Value, Value>) -> Events {
        Events {
            value_changed: cx.event_source(),
            field_created: cx.event_source(),
            field_updated: cx.event_source(),
            field_deleted: cx.event_source(),
            validation_rejected: cx.event_source(),
            submitted: cx.event_source(),
            resynced: cx.event_source(),
            focus_changed: cx.event_source(),
            design_group_changed: cx.event_source(),
            groups_changed: cx.event_source(),
        }
    }
}

macro_rules! hooks {
    ($($(#[$doc:meta])* $name:ident => $source:ident;)*) => {
        impl crate::controller::Core {
            $(
                $(#[$doc])*
                pub fn $name(
                    &self,
                    listener: impl Fn(&Value) -> Result<(), Error> + 'static,
                ) -> Unsubscribe {
                    self.events.$source.on(listener)
                }
            )*
        }
    };
}

hooks! {
    /// The field and widget the cursor moved to, or null after leaving.
    on_focus_changed => focus_changed;
    /// `onValueChanged`: a field's value changed, whoever changed it.
    on_value_changed => value_changed;
    /// `onFieldCreated`: a field was added.
    on_field_created => field_created;
    /// `onFieldUpdated`: a field's settings or widgets changed.
    on_field_updated => field_updated;
    /// `onFieldDeleted`: a field was removed.
    on_field_deleted => field_deleted;
    /// `onValidationRejected`: the form's own validation refused a value.
    on_validation_rejected => validation_rejected;
    /// `onSubmitted`: the form was submitted, with the values and the address it names. Nothing was
    /// sent yet, and a submit handler or the document's home may still take it. The
    /// address is the PDF author's: check it before you send anything there.
    on_submitted => submitted;
    /// `onResynced`: the whole form was read.
    on_resynced => resynced;
    /// `onDesignGroupChanged`: the group fields placed with a tool go in changed.
    on_design_group_changed => design_group_changed;
    /// `onGroupsChanged`: `setGroups()` changed who the document's groups are.
    on_groups_changed => groups_changed;
}
