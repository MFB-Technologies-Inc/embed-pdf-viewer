//! Annotation sync for an open document (`packages/core/main/src/sync-connection.ts`): the
//! `sync` a viewer or a document opens with.
//!
//! The orders are here; how an app connects each open document to its transport
//! (`clientSync()`, `serverSync()`) comes with the sync connection.

use serde_json::Value;

/// `ViewerSync`: the `sync` option of an open, the engine's order alone, or `null` for none.
/// `'client' | 'server' | null` in the TypeScript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerSync {
    /// `null`: no sync. A document's own turns the viewer's off.
    None,
    /// `'client'`: each device orders its own edits.
    Client,
    /// `'server'`: a server orders every edit.
    Server,
}

impl ViewerSync {
    /// The TypeScript value of `sync`: `null`, `"client"` or `"server"`; `None` for any other.
    pub fn from_json(value: &Value) -> Option<ViewerSync> {
        match value {
            Value::Null => Some(ViewerSync::None),
            Value::String(order) if order == "client" => Some(ViewerSync::Client),
            Value::String(order) if order == "server" => Some(ViewerSync::Server),
            _ => None,
        }
    }

    /// `syncOrderOf(sync)`: the engine's `sync` open option, the order alone.
    pub fn order(self) -> Value {
        match self {
            ViewerSync::None => Value::Null,
            ViewerSync::Client => "client".into(),
            ViewerSync::Server => "server".into(),
        }
    }
}

/// `syncOrderOf(sync)` of a `sync` as JSON carries it: a connection gives its `order`; any other
/// value goes to the engine as it is, which answers one it doesn't know. `None` is `undefined`:
/// a connection without an order.
pub(crate) fn sync_order_of(sync: &Value) -> Option<Value> {
    match sync {
        Value::Object(connection) => connection.get("order").cloned(),
        other => Some(other.clone()),
    }
}
