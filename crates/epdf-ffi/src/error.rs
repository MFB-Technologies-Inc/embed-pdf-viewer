//! The error every export returns.

/// The error every call into the viewer can throw.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ViewerError {
    /// A call failed. `code` is the stable value to branch on (`permission-denied`,
    /// `operation-cancelled`, `operation-failed` and the like); `invalid-state` marks a bug in the
    /// bindings rather than your mistake. A sync refusal carries its reason as the code
    /// (`sync-disabled`, `wrong-sync-order`, `pending-submissions` and the others in
    /// `SYNC_REASONS`). `name` is the error's class and `detail` a message for people, which can
    /// change between releases.
    #[error("{name}: {detail}")]
    Kernel { name: String, code: Option<String>, detail: String },
    /// The kernel thread is gone, or the handle's value was released.
    #[error("closed")]
    Closed,
}

/// The one code beyond `PluginErrorCode`: a value this boundary could not
/// decode or convert (a kernel record missing a field, an index past
/// `u32`). It marks a bug in the bindings, never a caller's mistake.
pub const INVALID_STATE: &str = "invalid-state";

/// Every code that crosses is a `PluginErrorCode` (`errors.ts`), the one
/// vocabulary a plugin-level caller sees, or [`INVALID_STATE`]: an engine
/// code (`NotFound`, `DocPasswordIncorrect`) becomes what `toPluginError`
/// makes it, and an error without a code `operation-failed`. `name` and
/// `detail` are kept, so an engine error from the wire still leads its
/// detail with its engine code.
///
/// A sync refusal is the exception: an error whose `details.reason` is one of
/// [`SYNC_REASONS`] crosses with that reason as its code, whether `doc.sync`
/// refused it or a plugin's write did (a page edit or a signing refused with
/// `pending-submissions` or `mixed-base-change`). `toPluginError` maps the
/// engine's `Conflict` to `operation-failed` and keeps the reason only in
/// `details`, which does not cross.
impl From<epdf_kernel::Error> for ViewerError {
    fn from(error: epdf_kernel::Error) -> Self {
        let code = match error.code() {
            Some(INVALID_STATE) => INVALID_STATE,
            _ => {
                sync_reason_of(&error).unwrap_or_else(|| epdf_kernel::error::plugin_code_of(&error))
            }
        };
        ViewerError::Kernel { code: Some(code.into()), name: error.name, detail: error.message }
    }
}

/// The `details.reason` values a sync refusal carries, which cross as the
/// error's code whatever its class: most are `Conflict`, `sync-too-complex`
/// is `PayloadTooLarge` (`plan.ts:205-209`) and `invalid-checkpoint` is
/// `InvalidArg` (`readCheckpoint.ts:43-44`). They are `doc.sync`'s own
/// (`DocumentSync.ts`), and those of server order and its storage
/// (`LocalDocumentSync.ts`, `StorageBinding.ts`, `CheckpointWriter.ts`,
/// `WorkerQueue.ts` and the worker's sync tracker).
pub const SYNC_REASONS: [&str; 20] = [
    "sync-disabled",
    "other-version",
    "needs-new-base",
    "wrong-sync-order",
    "pending-submissions",
    "recovery-required",
    "storage-unavailable",
    "storage-timeout",
    "storage-busy",
    "storage-release-failed",
    "no-storage-retry",
    "no-recovery-copy",
    "recovery-copy-timeout",
    "restore-timeout",
    "missing-checkpoint",
    "invalid-checkpoint",
    "mixed-base-change",
    "sync-too-complex",
    "pending-full",
    "stale-checkpoint",
];

/// The sync reason `error` refuses with, when it is one of [`SYNC_REASONS`].
pub fn sync_reason_of(error: &epdf_kernel::Error) -> Option<&'static str> {
    let reason = error.member("details")?.get("reason")?.as_str()?;
    SYNC_REASONS.into_iter().find(|known| *known == reason)
}

impl ViewerError {
    /// What a call answers when its `CancelToken` was cancelled before it
    /// started: the code a cancelled plugin call carries.
    pub fn cancelled() -> Self {
        ViewerError::Kernel {
            name: "AbortError".into(),
            code: Some(epdf_kernel::error::code::OPERATION_CANCELLED.into()),
            detail: "operation cancelled".into(),
        }
    }
}

/// `PluginErrorInfo`: the serializable face of a plugin error, as a plugin
/// keeps it in state or hands it to an event (a failed search, say).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PluginErrorInfo {
    /// The stable code to branch on, such as `permission-denied`, `not-found` or
    /// `operation-failed`.
    pub code: String,
    /// A message for people. Don't branch on it: it can change between releases.
    pub message: String,
    /// The plugin the error came from, such as `search` or `annotation`.
    pub capability: String,
    /// The permission the session lacks (`PluginError.permission`), or none.
    pub permission: Option<String>,
}

impl PluginErrorInfo {
    /// `toPluginErrorInfo(toPluginError(capability, error))`.
    pub fn of(capability: &str, error: &epdf_kernel::Error) -> Self {
        Self::from_json(&epdf_kernel::error::to_plugin_error(capability, error).plugin_error_info())
    }

    /// A `PluginErrorInfo` as a plugin keeps it in state (JSON).
    pub fn from_json(info: &serde_json::Value) -> Self {
        let text = |key: &str| info.get(key).and_then(serde_json::Value::as_str);
        PluginErrorInfo {
            code: text("code").unwrap_or(epdf_kernel::error::code::OPERATION_FAILED).into(),
            message: text("message").unwrap_or_default().into(),
            capability: text("capability").unwrap_or_default().into(),
            permission: text("permission").map(str::to_string),
        }
    }
}

impl From<epdf_kernel::types::PluginErrorInfo> for PluginErrorInfo {
    fn from(info: epdf_kernel::types::PluginErrorInfo) -> Self {
        PluginErrorInfo {
            code: info.code,
            message: info.message,
            capability: info.capability,
            permission: info.permission,
        }
    }
}
