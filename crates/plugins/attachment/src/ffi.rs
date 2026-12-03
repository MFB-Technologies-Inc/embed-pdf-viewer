//! Owned attachment bytes and typed document/page identities across UniFFI.
use crate::AttachmentCapability;
use epdf_ffi::document::DocumentEventOrigin;
use epdf_ffi::{
    AnnotationRef, CancelToken, KernelBound, KernelPost, ResourceStatus, Subscription, ViewerError,
};
use epdf_kernel::bytes::Bytes;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Unsubscribe};
use serde_json::{Value, json};
use std::sync::Arc;
fn invalid(message: impl Into<String>) -> Error {
    Error::named("InvalidState", message.into()).with("code", "invalid-state")
}
fn text(value: &Value, field: &str) -> Result<String, Error> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("attachment {field} is not text")))
}
fn optional_text(value: &Value, field: &str) -> Result<Option<String>, Error> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        _ => Err(invalid(format!("attachment {field} is not text"))),
    }
}
/// A file attached to the document itself, by its key in the document's list of embedded files.
/// Keys are unique; names may not be.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AttachmentRef {
    /// The file's key. It usually equals the file's name, and always does for a file the engine
    /// attached.
    pub key: String,
}
/// Where a file lives in the document.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum AttachmentHome {
    /// Attached to the document itself.
    Document { file: AttachmentRef },
    /// Held by a file attachment annotation on a page.
    Page { annotation: AnnotationRef },
}
impl AttachmentHome {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Document { file } => {
                json!({"kind":"document","ref":{"kind":"key","key":file.key}})
            }
            Self::Page { annotation } => json!({"kind":"page","ref":annotation.to_json()}),
        }
    }
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        match value.get("kind").and_then(Value::as_str) {
            Some("document") if value["ref"]["kind"] == "key" => {
                Ok(Self::Document { file: AttachmentRef { key: text(&value["ref"], "key")? } })
            }
            Some("page") => Ok(Self::Page { annotation: AnnotationRef::from_json(&value["ref"])? }),
            _ => Err(invalid("attachment home has an unknown kind")),
        }
    }
}
/// A file the document carries, attached to the document or to a page.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AttachedFile {
    /// The file's id in this plugin, stable while the document is open. Use it to look the file up
    /// again.
    pub id: String,
    /// Where the file lives.
    pub home: AttachmentHome,
    /// The file's name.
    pub name: String,
    /// The file's MIME type. Absent when the file doesn't declare one.
    pub mime_type: Option<String>,
    /// The file's description. Absent when it has none.
    pub description: Option<String>,
    /// The file's size in bytes. Absent when the file doesn't say.
    pub size_bytes: Option<u64>,
    /// The MD5 checksum of the file's bytes, as lowercase hex. Absent when the file doesn't carry
    /// one.
    pub md5: Option<String>,
    /// When the file was created, as an ISO 8601 string. Absent when the file doesn't say.
    pub created_at: Option<String>,
    /// When the file was last changed, as an ISO 8601 string. Absent when the file doesn't say.
    pub modified_at: Option<String>,
}
impl AttachedFile {
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        let size_bytes = match value.get("sizeBytes") {
            None | Some(Value::Null) => None,
            Some(number) => Some(
                number
                    .as_u64()
                    .or_else(|| {
                        number
                            .as_f64()
                            .filter(|n| {
                                n.fract() == 0.0 && *n >= 0.0 && *n <= 9_007_199_254_740_991.0
                            })
                            .map(|n| n as u64)
                    })
                    .ok_or_else(|| invalid("attachment size is not a whole byte count"))?,
            ),
        };
        Ok(Self {
            id: text(value, "id")?,
            home: AttachmentHome::from_json(&value["home"])?,
            name: text(value, "name")?,
            mime_type: optional_text(value, "mimeType")?,
            description: optional_text(value, "description")?,
            size_bytes,
            md5: optional_text(value, "md5")?,
            created_at: optional_text(value, "createdAt")?,
            modified_at: optional_text(value, "modifiedAt")?,
        })
    }
    pub fn to_json(&self) -> Value {
        json!({"id":self.id,"home":self.home.to_json(),"name":self.name,"mimeType":self.mime_type,"description":self.description,"sizeBytes":self.size_bytes,"md5":self.md5,"createdAt":self.created_at,"modifiedAt":self.modified_at})
    }
}
/// A file to attach.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AttachmentFileSource {
    /// The file's bytes.
    pub data: Vec<u8>,
    /// The file's name. Required: an add without one fails with `invalid-input`. A name the
    /// document already has gets a number, `notes (2).txt`, so nothing is replaced.
    #[uniffi(default=None)]
    pub name: Option<String>,
    /// The file's MIME type, stored as you give it. When absent, none is stored.
    #[uniffi(default=None)]
    pub mime_type: Option<String>,
    /// A description of the file. When absent, none is stored.
    #[uniffi(default=None)]
    pub description: Option<String>,
}
impl AttachmentFileSource {
    pub fn to_json(self) -> Value {
        let mut value = json!({"data":Bytes(self.data).to_json()});
        if let Some(name) = self.name {
            value["name"] = name.into();
        }
        if let Some(mime) = self.mime_type {
            value["mimeType"] = mime.into();
        }
        if let Some(description) = self.description {
            value["description"] = description.into();
        }
        value
    }
}
/// A file's bytes, ready to save.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AttachmentContent {
    /// The file's bytes.
    pub data: Vec<u8>,
    /// The file's name, cleaned so it's safe to save under.
    pub name: String,
    /// The file's MIME type. Absent when it has none.
    pub mime_type: Option<String>,
}
/// Something the attachment plugin reports.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum AttachmentEvent {
    /// Files were added, removed or restored, by this session or another. `kind` is `created`,
    /// `deleted` or `restored` (an undo brought a removed file back); `files` are the files it
    /// touched, as they were for a removal; `origin` says who made the change.
    Changed { kind: String, files: Vec<AttachedFile>, origin: DocumentEventOrigin },
    /// The files were loaded or reloaded from the document. `files` is the whole list.
    Resynced { files: Vec<AttachedFile> },
}
/// Receives the attachment plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait AttachmentEventListener: Send + Sync {
    /// One event happened.
    fn on_event(&self, event: AttachmentEvent);
    /// The document closed, so no more events will come. Not called after you cancel the
    /// subscription yourself.
    fn on_end(&self);
}
fn files(values: &[Value]) -> Result<Vec<AttachedFile>, Error> {
    values.iter().map(AttachedFile::from_json).collect()
}
fn open(cap: &AttachmentCapability) -> Result<&AttachmentCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(epdf_kernel::error::plugin_error(
            "instance-closed",
            "attachment",
            "the document is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}
fn status(value: epdf_kernel::mirror::ResourceStatus) -> ResourceStatus {
    match value {
        epdf_kernel::mirror::ResourceStatus::Idle => ResourceStatus::Idle,
        epdf_kernel::mirror::ResourceStatus::Loading => ResourceStatus::Loading,
        epdf_kernel::mirror::ResourceStatus::Ready => ResourceStatus::Ready,
        epdf_kernel::mirror::ResourceStatus::Forbidden => ResourceStatus::Forbidden,
        epdf_kernel::mirror::ResourceStatus::Error => ResourceStatus::Error,
    }
}
fn options() -> (crate::OperationOptions, AbortSignal) {
    let signal = AbortSignal::new();
    (crate::OperationOptions { signal: Some(signal.clone()) }, signal)
}
/// The files a document carries: attached to it, or held by file attachment annotations on its
/// pages. Calls fail with `instance-closed` once the document is closed.
#[derive(uniffi::Object)]
pub struct AttachmentHandle {
    cap: KernelBound<AttachmentCapability>,
    post: KernelPost,
}
impl AttachmentHandle {
    pub fn new(cap: AttachmentCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(Self { cap: KernelBound::new(cap, post.clone()), post })
    }
}
#[uniffi::export]
impl AttachmentHandle {
    /// Every file, attached to the document or a page. Empty until they're loaded: call
    /// `ensureLoaded`.
    pub async fn files(&self) -> Result<Vec<AttachedFile>, ViewerError> {
        self.cap.call(|cap| files(&open(cap)?.list())).await
    }
    /// The file with this id. Absent when there's no such file.
    pub async fn file(&self, id: String) -> Result<Option<AttachedFile>, ViewerError> {
        self.cap
            .call(move |cap| open(cap)?.get(&id).as_ref().map(AttachedFile::from_json).transpose())
            .await
    }
    /// The selected files.
    pub async fn selected_files(&self) -> Result<Vec<AttachedFile>, ViewerError> {
        self.cap.call(|cap| files(&open(cap)?.get_selected())).await
    }
    /// Makes these files the selection. An empty list clears it.
    pub async fn select(&self, files: Vec<AttachedFile>) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.select(&files.iter().map(AttachedFile::to_json).collect::<Vec<_>>());
                Ok(())
            })
            .await
    }
    /// Whether a change to the file is still on its way to the engine: an add, or a write to its
    /// annotation.
    pub async fn is_pending(&self, file: AttachedFile) -> Result<bool, ViewerError> {
        self.cap.call(move |cap| Ok(open(cap)?.is_pending(&file.to_json()))).await
    }
    /// Whether the files are loaded, loading, forbidden or failed.
    pub async fn status(&self) -> Result<ResourceStatus, ViewerError> {
        self.cap.call(|cap| Ok(status(open(cap)?.get_status()))).await
    }
    /// Whether the session may take files out (`doc.download`), as `download` needs.
    pub async fn can_download(&self) -> Result<bool, ViewerError> {
        self.cap.call(|cap| Ok(open(cap)?.can_download())).await
    }
    /// Whether the session may add and remove the document's attachments.
    pub async fn can_add(&self) -> Result<bool, ViewerError> {
        self.cap.call(|cap| Ok(open(cap)?.can_create())).await
    }
    /// Whether the session may remove this file. For a page's file, it's whether the annotation can
    /// be deleted, and `false` without the annotation plugin.
    pub async fn can_remove(&self, file: AttachedFile) -> Result<bool, ViewerError> {
        self.cap.call(move |cap| Ok(open(cap)?.can_delete(&file.to_json()))).await
    }
    /// Goes to a page's file: selects its annotation and scrolls it into view. Does nothing for a
    /// file attached to the document, or without the annotation plugin.
    pub async fn reveal(&self, file: AttachedFile) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.reveal(&file.to_json());
                Ok(())
            })
            .await
    }
    /// Reads the files unless they're loaded or loading. Nothing reads them when a document opens.
    /// Cancelling fails this call; the shared read still lands.
    pub async fn ensure_loaded(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .ensure_loaded(options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// Reads the files again. Rarely needed: the events keep them current.
    pub async fn refresh(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .refresh(options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// Attaches files to the document as one change, one undo step. The files show at once,
    /// pending, and the call answers with them as the engine stored them, in order. Fails with
    /// `permission-denied`, `invalid-input` for a file without a name, or `operation-cancelled`.
    pub async fn add(
        &self,
        sources: Vec<AttachmentFileSource>,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<AttachedFile>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .create(
                            sources.into_iter().map(AttachmentFileSource::to_json).collect(),
                            options,
                        )
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |result| files(&result).map_err(ViewerError::from),
            )
            .await?
    }
    /// Removes a file, as one undo step: a document attachment, or a page's file attachment
    /// annotation. Fails with `permission-denied`, `not-found` for a file the document doesn't
    /// have, or `operation-cancelled`.
    pub async fn remove(
        &self,
        file: AttachedFile,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .delete(file.to_json(), options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// The file's bytes, its cleaned name and its type, ready to save. Waits for a pending add.
    /// Fails with `permission-denied` without `doc.download`, `not-found`, or
    /// `operation-cancelled`.
    pub async fn download(
        &self,
        file: AttachedFile,
        cancel: Arc<CancelToken>,
    ) -> Result<AttachmentContent, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .download(file.to_json(), options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |content| {
                    Ok(AttachmentContent {
                        data: content.data().ok_or_else(|| {
                            ViewerError::from(invalid("attachment bytes do not decode"))
                        })?,
                        name: content.name,
                        mime_type: match content.mime_type {
                            Value::Null => None,
                            Value::String(text) => Some(text),
                            _ => {
                                return Err(ViewerError::from(invalid(
                                    "attachment MIME type is not text",
                                )));
                            }
                        },
                    })
                },
            )
            .await?
    }
    /// Listens to this document's attachment events until you cancel the returned subscription or
    /// the document closes.
    pub fn subscribe(&self, listener: Arc<dyn AttachmentEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |cap| {
            let ending = listener.clone();
            slot.fill_until_end(
                cap.lifetime(),
                || {
                    let to = listener.clone();
                    let changed = cap.on_changed(move |event| {
                        to.on_event(AttachmentEvent::Changed {
                            kind: event.kind.into(),
                            files: files(&event.files)?,
                            origin: DocumentEventOrigin::from_json(&event.origin)?,
                        });
                        Ok(())
                    });
                    let resynced = cap.on_resynced(move |event| {
                        listener
                            .on_event(AttachmentEvent::Resynced { files: files(&event.files)? });
                        Ok(())
                    });
                    Unsubscribe::new(move || {
                        changed.call();
                        resynced.call();
                    })
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}
