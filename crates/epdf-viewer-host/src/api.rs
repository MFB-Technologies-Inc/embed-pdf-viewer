//! The records, events and callback traits `ViewerHost` exports, and their
//! decoding from the kernel's JSON.
//!
//! The kernel speaks TypeScript shapes: `DocInfo` and `PageLayout` in
//! camelCase, lifecycle payloads as `crates/epdf-kernel/src/kernel.rs` emits
//! them. A shape the kernel did not send is an error, never a guess.

use std::sync::Arc;

use epdf_ffi::{KernelPost, PluginErrorInfo, ViewerError};
use epdf_kernel::types::{DocInfo, DocStatus};
use epdf_kernel::{DocumentIdChanged, Error};
use epdf_plugin_actions::ffi::ActionsConfig;
use epdf_plugin_i18n::ffi::I18nConfig;
use epdf_plugin_interaction::ffi::FeedbackConfig;
use epdf_plugin_render::ffi::RenderConfig;
use epdf_plugin_search::ffi::SearchConfig;
use epdf_plugin_stage::ffi::StageConfig;
use serde_json::Value;

pub use epdf_ffi::PageInfo;
pub(crate) use epdf_ffi::page::decode_pages;

/// One field per plugin as each plugin lands.
#[derive(Debug, Default, uniffi::Record)]
pub struct ViewerConfig {
    /// The capability scope every document opens with, as the engine
    /// parses it (`doc.open`, `doc.annotate.modify`, `pdf.permissions`,
    /// ...). `None` follows the file's permission flags and allows what
    /// they do not govern (`DEFAULT_LOCAL_SCOPE`); `["*"]` is everything.
    #[uniffi(default = None)]
    pub scope: Option<Vec<String>>,
    /// Who opens every document (`OpenInput.identity`): what annotations are
    /// attributed to, what `:self` and `:group=` scopes and collaboration
    /// rights are checked against, and the account a server-ordered sync's
    /// storage belongs to. Fixed when the host is created, like `scope`.
    /// `None` opens as nobody.
    #[uniffi(default = None)]
    pub identity: Option<crate::sync::SyncIdentity>,
    /// The annotation sync every document keeps unless its `OpenDocumentOptions.sync` says
    /// otherwise (`ViewerSettings.sync`), and the connector that connects each one to the app's
    /// transport. Fixed when the host is created, like `scope`. `None` keeps no sync.
    #[uniffi(default = None)]
    pub sync: Option<crate::sync_connector::ViewerSyncConfig>,
    /// What the names of the annotations every document makes start with, unless its
    /// `OpenDocumentOptions.annotation_name_prefix` says otherwise
    /// (`ViewerSettings.annotationNamePrefix`). The same rules as that option. Fixed when the
    /// host is created. `None` for the engine's own names.
    #[uniffi(default = None)]
    pub annotation_name_prefix: Option<String>,
    /// Install `metadataPlugin()`: the document Info dict, read and edited.
    #[uniffi(default = false)]
    pub metadata: bool,
    /// Install `searchPlugin(config)`: text search, a session per document.
    #[uniffi(default = None)]
    pub search: Option<SearchConfig>,
    /// Install `renderPlugin(config)`: page rasters as owned pixels.
    #[uniffi(default = None)]
    pub render: Option<RenderConfig>,
    /// Install `interactionPlugin()`: the pointer hub, one per document.
    /// Selection, link, annotation, form and measurement require it.
    #[uniffi(default = false)]
    pub interaction: bool,
    /// Install `feedbackPlugin({ provider })`: haptics for the plugins that
    /// use them. `None` leaves it out, and plugins skip feedback.
    #[uniffi(default = None)]
    pub feedback: Option<Arc<FeedbackConfig>>,
    /// Install `stagePlugin({ config })`: the viewport lens, one per
    /// document. Search reveals hits through it when both are installed.
    #[uniffi(default = None)]
    pub stage: Option<StageConfig>,
    /// Install `selectionPlugin()`: text selection and extraction, one per
    /// document. Requires `interaction`; without it the viewer fails to
    /// build.
    #[uniffi(default = false)]
    pub selection: bool,
    /// Install `linkPlugin()`: link areas and activation, one per document.
    /// Requires `interaction`. With `stage`, a `goto` link reveals its page.
    #[uniffi(default = false)]
    pub link: bool,
    /// Install `annotationPlugin(settings)`: read, create, edit and comment
    /// on annotations, one per document. The value is the settings JSON
    /// registered over the defaults (`""` for the defaults). Requires
    /// `interaction`; uses `selection` for markup from selected text,
    /// `history` for undo and `actions` for the hover feed when they are
    /// installed.
    #[uniffi(default = None)]
    pub annotation: Option<String>,
    /// Install `historyPlugin()`: undo and redo of the document's changes,
    /// one per document.
    #[uniffi(default = false)]
    pub history: bool,
    /// Install `outlinePlugin()`: the document's bookmarks, one per
    /// document. Uses `stage`, `actions`, `link`, `selection` and `i18n`
    /// when they are installed.
    #[uniffi(default = false)]
    pub outline: bool,
    /// Install `attachmentPlugin()`: the document's embedded files and file
    /// attachment annotations, one per document. Uses `annotation` and
    /// `stage` when they are installed.
    #[uniffi(default = false)]
    pub attachment: bool,
    /// Install `formPlugin(config)`: read, fill and design AcroForm fields.
    /// Needs `interaction`.
    #[uniffi(default = None)]
    pub form: Option<epdf_plugin_form::ffi::FormConfig>,
    /// Install `redactionPlugin(config)`: mark regions, then apply them.
    /// Needs `annotation` (and so `interaction`); marks from search hits
    /// need `search`, marks from the text selection need `selection`.
    #[uniffi(default = None)]
    pub redaction: Option<epdf_plugin_redaction::ffi::RedactionConfig>,
    /// Install `measurementPlugin(config)`: page scale, calibration and
    /// readouts. Needs `interaction` and `annotation`.
    #[uniffi(default = None)]
    pub measurement: Option<epdf_plugin_measurement::ffi::MeasurementConfig>,
    /// Install `stampPlugin(config)`: workspace stamp libraries, opened on
    /// their own asset engine thread. Placing needs `annotation`.
    #[uniffi(default = None)]
    pub stamp: Option<epdf_plugin_stamp::ffi::StampConfig>,
    /// Install `pageEditPlugin()`: rotate, move, delete, insert and extract
    /// pages, addressed by `PageRef`.
    #[uniffi(default = false)]
    pub page_edit: bool,
    /// Install `viewManagerPlugin()`: workspace panes that partition the
    /// open documents (split views and tab strips).
    #[uniffi(default = false)]
    pub view_manager: bool,
    /// Install `shellPlugin()`: which named surfaces and menus are open, per
    /// document. The app still owns their UI.
    #[uniffi(default = false)]
    pub shell: bool,
    /// Install `i18nPlugin(config)`: workspace locale packs and `t()`.
    #[uniffi(default = None)]
    pub i18n: Option<I18nConfig>,
    /// Install `commandsPlugin()`: the workspace command registry. Register
    /// definitions through `ViewerHost::commands()`.
    #[uniffi(default = false)]
    pub commands: bool,
    /// The owners' standard command lists to register with the commands
    /// plugin, joined in upstream's `standardCommands` order. Needs
    /// `commands`. The clipboard and file parts go to the platform set with
    /// `ViewerHost::set_commands_platform`. `None` for none.
    #[uniffi(default = None)]
    pub standard_commands: Option<Vec<crate::commands::StandardCommandList>>,
    /// Install `actionsPlugin(config)`: the PDF action engine, a dispatcher
    /// per document.
    #[uniffi(default = None)]
    pub actions: Option<ActionsConfig>,
    /// Install `signaturePlugin(config)`: signature fields, validation and
    /// signing. Needs `form` (and so `interaction`). The signer and the
    /// trust anchors are set with `ViewerHost::set_signature_signer` and
    /// `set_signature_trust`.
    #[uniffi(default = None)]
    pub signature: Option<epdf_plugin_signature::ffi::SignatureConfig>,
}

/// How to open a document.
#[derive(Debug, uniffi::Record)]
pub struct OpenDocumentOptions {
    /// The tab's name. When absent, it leaves the document unnamed.
    #[uniffi(default = None)]
    pub name: Option<String>,
    /// The document's password. When absent, it opens a protected document as a locked tab, which
    /// `unlockDocument` opens.
    #[uniffi(default = None)]
    pub password: Option<String>,
    /// Whether the new document becomes the active one. Defaults to `true`.
    #[uniffi(default = true)]
    pub activate: bool,
    /// Keep annotation sync for the document, and who orders its records (`OpenInput.sync`).
    /// `Client`: each local change to its annotations goes to `subscribeSync`'s listeners as
    /// records, and `syncApply` takes the records of other copies of the file. `Server`: each local
    /// change waits as a submission (`syncPending`, `subscribeSyncPending`) until the server's
    /// answer settles it (`syncAnswer`). `Off` keeps none, even when the viewer has sync, and
    /// every sync call refuses with `sync-disabled`. Absent follows `ViewerConfig.sync`, and is
    /// connected by its connector.
    #[uniffi(default = None)]
    pub sync: Option<OpenSync>,
    /// What the names of the annotations this session makes start with
    /// (`OpenInput.annotationNamePrefix`): nonempty text without a null character, else
    /// `invalid-input`. It applies without `sync` too. Where a copy can receive an edit before the
    /// annotation it edits, give each author a prefix that doesn't start with another author's,
    /// and pass the same value as `SyncAuthor.namePrefix` where their changes are applied. Absent
    /// follows `ViewerConfig.annotation_name_prefix`, else the engine's own names.
    #[uniffi(default = None)]
    pub annotation_name_prefix: Option<String>,
    /// Where a server-ordered document keeps what the server has not confirmed yet
    /// (`OpenInput.syncStorage`), so an edit survives a restart: the open restores the stored
    /// checkpoint before the first read, and each edit resolves once what it changed is stored.
    /// Needs `sync` `Server` and a `ViewerConfig.identity` with a nonblank `user_id`, else
    /// `invalid-input`. `syncRecovery` tells how the storage is doing. Absent keeps nothing.
    #[uniffi(default = None)]
    pub sync_storage: Option<Arc<crate::sync_storage::foreign::SyncStorageConfig>>,
}

/// Whether a document keeps annotation sync, and who orders its records (`OpenInput.sync`, where
/// `null` is `Off` and a missing member the viewer's setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum OpenSync {
    /// No sync, even when the viewer has one: every sync call refuses with `sync-disabled`.
    Off,
    /// Each device orders its own edits: for save and restore, peers and relays.
    Client,
    /// A server orders every edit: local changes wait as submissions for its answers.
    Server,
}

/// The kernel's `sync` of an `OpenDocumentOptions`: the kernel writes the order into the engine's
/// open options, the document's own or else the viewer's, where `NativeEngine::open` reads it.
pub(crate) fn kernel_sync(sync: Option<OpenSync>) -> Option<epdf_kernel::ViewerSync> {
    use epdf_kernel::ViewerSync;
    sync.map(|sync| match sync {
        OpenSync::Off => ViewerSync::None,
        OpenSync::Client => ViewerSync::Client,
        OpenSync::Server => ViewerSync::Server,
    })
}

/// The engine's open options (`OpenInput`) of an `OpenDocumentOptions`, but for `sync`
/// ([`kernel_sync`]): the kernel hands them to `Engine::open`, where `NativeEngine::open` reads the
/// password, `annotationNamePrefix` and `syncStorage`. On the kernel thread: the storage waits
/// there for the open under the handle `syncStorage` names (`{"$storage": n}`).
pub(crate) fn engine_options(
    password: Option<String>,
    annotation_name_prefix: Option<String>,
    sync_storage: Option<(Arc<crate::sync_storage::foreign::SyncStorageConfig>, KernelPost)>,
) -> serde_json::Map<String, Value> {
    let mut engine = serde_json::Map::new();
    if let Some(password) = password {
        engine.insert("password".into(), password.into());
    }
    if let Some(prefix) = annotation_name_prefix {
        engine.insert("annotationNamePrefix".into(), prefix.into());
    }
    if let Some((storage, post)) = sync_storage {
        let handle = crate::sync_storage::register_storage(storage.backend(post));
        engine.insert("syncStorage".into(), handle);
    }
    engine
}

/// How `ViewerHost::save` writes the file: TypeScript's `PdfSaveMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SaveMode {
    /// Append the edits as a new revision after the original bytes, which
    /// stay untouched. Keeps every signature valid.
    Incremental,
    /// Write a fresh file. Smaller, and drops the revision history; a signed
    /// document refuses it.
    Rewrite,
}

impl SaveMode {
    /// The kernel's `{mode}` value.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            SaveMode::Incremental => "incremental",
            SaveMode::Rewrite => "rewrite",
        }
    }
}

/// A document the viewer holds (a tab), in whatever state it's in.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DocumentInfo {
    /// The document's id in this viewer. Pass it to every call that takes a document id.
    pub id: String,
    /// The tab's name. Absent when it was opened without one.
    pub name: Option<String>,
    /// How many pages the document has. 0 until it's ready.
    pub page_count: u32,
    /// Whether the document is loading, locked, ready or failed.
    pub status: DocumentStatus,
    /// `Failed` only: why the open failed, as the kernel's
    /// `toPluginErrorInfo` reports it. A wrong password leads the message
    /// with the engine's `DocPasswordIncorrect`.
    pub error: Option<PluginErrorInfo>,
}

/// Where a tab is, as the kernel's `DocInfo.status` reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum DocumentStatus {
    /// The document is being opened.
    Loading,
    /// The document needs a password: call `unlockDocument`.
    Locked,
    /// The document is open, and its pages and plugins are available.
    Ready,
    /// The kernel's `error`: the open failed, and `error` says why.
    Failed,
}

impl From<DocStatus> for DocumentStatus {
    fn from(status: DocStatus) -> Self {
        match status {
            DocStatus::Loading => DocumentStatus::Loading,
            DocStatus::Locked => DocumentStatus::Locked,
            DocStatus::Ready => DocumentStatus::Ready,
            DocStatus::Error => DocumentStatus::Failed,
        }
    }
}

/// `OpenFailed.error` is the kernel's `toPluginError` of the failure, the
/// same record the failed tab's `DocumentInfo.error` holds.
/// `Locked.password_provided` says whether the open carried a password:
/// false means the document wants one, true that the one given did not
/// unlock it.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum DocumentEvent {
    /// A document finished opening.
    Opened { document: DocumentInfo },
    /// A document failed to open. `error` says why; the tab stays until you close it or retry.
    OpenFailed { document_id: String, error: PluginErrorInfo },
    /// A document needs a password. `passwordProvided` is `false` when the open had none and `true`
    /// when the one given was wrong.
    Locked { document_id: String, password_provided: bool },
    /// A document was closed.
    Closed { document_id: String },
    /// The active document changed. Absent when no document is active.
    ActiveChanged { document_id: Option<String> },
    /// A document's pages changed: inserted, deleted, moved or rotated. Read `pages` again.
    PagesChanged { document_id: String },
    /// A document got its own id while it opens, in place of the temporary one its tab started
    /// with. Every method answers to the new id already. Opening bytes does this each time, before
    /// `Opened`, which has the new id.
    IdChanged { document_id: String, previous_document_id: String },
}

/// Receives the viewer's document events. Called on the viewer's own thread: return quickly and
/// move work elsewhere.
#[uniffi::export(with_foreign)]
pub trait DocumentEventListener: Send + Sync {
    /// One document event happened.
    fn on_event(&self, event: DocumentEvent);
}

/// Receives the viewer's state changes and the failures nothing else reports. Called on the
/// viewer's own thread: return quickly and move work elsewhere.
#[uniffi::export(with_foreign)]
pub trait ViewerDelegate: Send + Sync {
    /// The viewer's state changed. `revision` grows with each change; compare it with
    /// `stateRevision()` to skip work you've already done.
    fn state_changed(&self, revision: u64);
    /// A failure no call can return, such as a native port your app implements failing.
    fn report(&self, error: ViewerError);
}

impl From<DocumentIdChanged> for DocumentEvent {
    fn from(changed: DocumentIdChanged) -> Self {
        let DocumentIdChanged { document_id, previous_document_id } = changed;
        DocumentEvent::IdChanged { document_id, previous_document_id }
    }
}

impl From<DocInfo> for DocumentInfo {
    fn from(info: DocInfo) -> Self {
        DocumentInfo {
            id: info.id,
            name: info.name,
            page_count: info.page_count,
            status: info.status.into(),
            error: info.error.map(PluginErrorInfo::from),
        }
    }
}

fn malformed(what: String) -> Error {
    Error::new(format!("[epdf-viewer-host] the kernel sent {what}"))
}

fn string(value: &Value, field: &str, what: &str) -> Result<String, Error> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| malformed(format!("{what} without \"{field}\": {value}")))
}

/// The lifecycle hooks with a JSON payload, as `Documents::events` names them.
#[derive(Clone, Copy)]
pub(crate) enum Lifecycle {
    Opened,
    OpenFailed,
    Locked,
    Closed,
    ActiveChanged,
    PagesChanged,
}

impl Lifecycle {
    /// Read the payload `kernel.rs` emits on this hook.
    pub(crate) fn decode(self, payload: &Value) -> Result<DocumentEvent, Error> {
        let id = || string(payload, "documentId", "a lifecycle event");
        Ok(match self {
            // `{documentId, info: DocInfo}`
            Lifecycle::Opened => {
                let info = payload.get("info").cloned().unwrap_or(Value::Null);
                let info: DocInfo = serde_json::from_value(info)
                    .map_err(|e| malformed(format!("an opened event without its info ({e})")))?;
                DocumentEvent::Opened { document: info.into() }
            }
            // `{documentId, error: {code, message, capability, permission}}`
            Lifecycle::OpenFailed => {
                let error = payload.get("error").ok_or_else(|| {
                    malformed(format!("an open failure without \"error\": {payload}"))
                })?;
                DocumentEvent::OpenFailed {
                    document_id: id()?,
                    error: PluginErrorInfo {
                        code: string(error, "code", "an open failure")?,
                        message: string(error, "message", "an open failure")?,
                        capability: string(error, "capability", "an open failure")?,
                        permission: error
                            .get("permission")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    },
                }
            }
            // `{documentId, passwordProvided}`
            Lifecycle::Locked => DocumentEvent::Locked {
                document_id: id()?,
                password_provided: payload
                    .get("passwordProvided")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| {
                        malformed(format!("a locked event without \"passwordProvided\": {payload}"))
                    })?,
            },
            // `{documentId}`
            Lifecycle::Closed => DocumentEvent::Closed { document_id: id()? },
            // `{documentId: string | null, previousDocumentId}`
            Lifecycle::ActiveChanged => match payload.get("documentId") {
                Some(Value::Null) => DocumentEvent::ActiveChanged { document_id: None },
                Some(_) => DocumentEvent::ActiveChanged { document_id: Some(id()?) },
                None => {
                    return Err(malformed(format!(
                        "an active change without \"documentId\": {payload}"
                    )));
                }
            },
            // `{documentId, revision, pages}`
            Lifecycle::PagesChanged => DocumentEvent::PagesChanged { document_id: id()? },
        })
    }
}

/// Presentation hints for native chrome. Values use the kernel's CSS strings;
/// the native app chooses how to paint them. They do not change engine authority.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ViewerSettings {
    /// The accent color, a CSS color string. Absent when unset.
    pub accent: Option<String>,
    /// The color behind each page, a CSS color string. Absent when unset.
    pub page_background: Option<String>,
    /// The shadow around each page, a CSS `box-shadow` value. Absent when unset.
    pub page_shadow: Option<String>,
}

/// A viewer setting a patch can clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ViewerSettingsField {
    /// The accent color.
    Accent,
    /// The page background color.
    PageBackground,
    /// The page shadow.
    PageShadow,
}

/// Omitted fields stay unchanged; `clear` writes null. Setting and clearing
/// the same field is `invalid-input`. Reset restores registration values.
#[derive(Clone, Debug, Default, uniffi::Record)]
pub struct ViewerSettingsPatch {
    /// The new accent color, a CSS color string. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub accent: Option<String>,
    /// The new page background color, a CSS color string. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub page_background: Option<String>,
    /// The new page shadow, a CSS `box-shadow` value. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub page_shadow: Option<String>,
    /// The settings to clear. A setting can't be both set and cleared in one patch.
    #[uniffi(default = [])]
    pub clear: Vec<ViewerSettingsField>,
}
