//! Confirmed event origin shared by document plugins.
use epdf_kernel::Error;
use serde_json::Value;

/// Whether a change was made through this open document or somewhere else.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum DocumentEventOriginKind {
    /// Made through this open document.
    Local,
    /// Made by another session: another open of the same document, by this user or another.
    Remote,
}
/// Where one event sits among several that a single change committed together, such as the
/// annotations of one import.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DocumentEventTransaction {
    /// Shared by every event of the change.
    pub id: String,
    /// This event's place among them, from 0 to `count - 1`, in the order they were emitted.
    pub index: u32,
    /// How many events the change committed.
    pub count: u32,
}
/// Where a confirmed change came from: which session made it, who, and when.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DocumentEventOrigin {
    /// Whether the change was made through this open document. Use it (or `session_id`) to tell
    /// your own actions apart, for an undo stack or to reconcile an optimistic update.
    pub kind: DocumentEventOriginKind,
    /// The session (one open of the document) that made the change.
    pub session_id: String,
    /// The signed-in user who made the change, on the cloud. Absent for a local engine.
    pub subject: Option<String>,
    /// When the change was made, as an ISO 8601 string: the server's time for a remote change, this
    /// device's for a local one.
    pub at: String,
    /// The server's position for the change in the document's log: it only grows, and it's the
    /// cursor to resume from. Absent until the change has a server identity, and always on a local
    /// engine.
    pub server_sequence: Option<i64>,
    /// Set when the change committed several events together. Absent for a change of one event.
    pub transaction: Option<DocumentEventTransaction>,
    /// Set on the events of an undo: the operation id of the change it undid. Absent otherwise.
    pub undo_of: Option<String>,
}
impl DocumentEventOrigin {
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        let invalid = || {
            Error::named("InvalidState", "confirmed event origin does not decode")
                .with("code", "invalid-state")
        };
        let text = |field: &str| {
            value.get(field).and_then(Value::as_str).map(str::to_owned).ok_or_else(invalid)
        };
        let optional_text = |field: &str| -> Result<Option<String>, Error> {
            match value.get(field) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(text)) => Ok(Some(text.clone())),
                _ => Err(invalid()),
            }
        };
        let transaction = value
            .get("transaction")
            .filter(|tx| !tx.is_null())
            .map(|tx| {
                let whole = |field| {
                    tx.get(field)
                        .and_then(Value::as_f64)
                        .filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX))
                        .map(|n| n as u32)
                        .ok_or_else(invalid)
                };
                Ok::<_, Error>(DocumentEventTransaction {
                    id: tx.get("id").and_then(Value::as_str).ok_or_else(invalid)?.into(),
                    index: whole("index")?,
                    count: whole("count")?,
                })
            })
            .transpose()?;
        let server_sequence = match value.get("serverSequence") {
            None | Some(Value::Null) => None,
            Some(number) => Some(number.as_i64().ok_or_else(invalid)?),
        };
        Ok(Self {
            kind: match text("kind")?.as_str() {
                "local" => DocumentEventOriginKind::Local,
                "remote" => DocumentEventOriginKind::Remote,
                _ => return Err(invalid()),
            },
            session_id: text("sessionId")?,
            subject: optional_text("subject")?,
            at: text("at")?,
            server_sequence,
            transaction,
            undo_of: optional_text("undoOf")?,
        })
    }
}
