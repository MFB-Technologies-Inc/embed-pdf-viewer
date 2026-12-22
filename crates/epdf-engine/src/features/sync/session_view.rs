//! The document as sync reads it
//! (`packages/engine/services/src/features/sync/internal/SyncSessionView.ts`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use serde_json::{Map, Value};

use super::journal::JournaledMap;
use super::record_store::SyncRecordStore;
use super::tracker::SyncKeys;
use crate::cancel::CancelToken;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::transfer::ResourceCollector;
use crate::geom::PdfRect;
use crate::identity::{AnnotationRef, PageObjectNumber};
use crate::session::document::DocumentSession;
use crate::sync::key::encode_sync_key;
use crate::sync::records::sync_annotation_of;
use crate::sync::state::{SyncDocumentView, SyncShown};
use crate::sync::types::SyncKey;

/// The visible box of each page, read once (`visibleBoxReader`).
#[derive(Debug, Default)]
pub(crate) struct BoxCache {
    boxes: HashMap<u32, PdfRect>,
}

impl BoxCache {
    pub fn of(
        &mut self,
        owned: &crate::access::OwnedDocument,
        page: PageObjectNumber,
    ) -> Result<PdfRect, EngineError> {
        if let Some(known) = self.boxes.get(&page.get()) {
            return Ok(*known);
        }
        let visible = crate::features::pages::visible_box_of(owned, page)?;
        self.boxes.insert(page.get(), visible);
        Ok(visible)
    }
}

/// The kinds that keep bytes beside their record: a stamp's drawing, an
/// attached file (`ANNOTATION_RESOURCE_ROLES`).
pub(crate) fn has_resource_roles(subtype: &str) -> bool {
    matches!(subtype, "stamp" | "file-attachment")
}

fn ref_of(annotation: &Map<String, Value>) -> Option<AnnotationRef> {
    serde_json::from_value(annotation.get("ref")?.clone()).ok()
}

/// The document as sync reads it (`SyncSessionView`), in page space, as
/// records are: each page read once from its dictionaries, until a write
/// changes it. A link maps to a key only through the annotation the
/// document shows under that key: a reply whose parent went, and a stale
/// `/IRT`, link to nothing.
///
/// The planner's view answers without an error, as upstream's throws
/// through it: the first failure is kept here, and the tracker raises it
/// once the plan is made ([`SessionView::take_error`]).
pub(crate) struct SessionView<'a> {
    session: &'a DocumentSession,
    keys: &'a RefCell<SyncKeys>,
    /// The tracker's records, for the originals a refusal puts back.
    store: &'a RefCell<SyncRecordStore>,
    /// The bytes the tracker holds, by id (`retained`).
    retained: &'a RefCell<JournaledMap<String, Vec<u8>>>,
    cancel: &'a CancelToken,
    /// The next read of a page not read yet reads only its target
    /// (`singleRead`).
    single_read: Cell<bool>,
    pages: RefCell<HashMap<u32, Vec<Map<String, Value>>>>,
    shown: RefCell<HashMap<String, Option<SyncShown>>>,
    written_by_ref: RefCell<HashMap<String, Map<String, Value>>>,
    prior: RefCell<Option<&'a RefCell<SyncRecordStore>>>,
    boxes: RefCell<BoxCache>,
    /// The bytes of each resource this view read, by id.
    pub resources: RefCell<ResourceCollector>,
    error: RefCell<Option<EngineError>>,
}

impl<'a> SessionView<'a> {
    pub fn new(
        session: &'a DocumentSession,
        keys: &'a RefCell<SyncKeys>,
        store: &'a RefCell<SyncRecordStore>,
        retained: &'a RefCell<JournaledMap<String, Vec<u8>>>,
        cancel: &'a CancelToken,
        single_read: bool,
    ) -> Self {
        Self {
            session,
            keys,
            store,
            retained,
            cancel,
            single_read: Cell::new(single_read),
            pages: RefCell::default(),
            shown: RefCell::default(),
            written_by_ref: RefCell::default(),
            prior: RefCell::new(None),
            boxes: RefCell::default(),
            resources: RefCell::new(ResourceCollector::unlimited()),
            error: RefCell::new(None),
        }
    }

    /// The first failure a read met, if any.
    pub fn take_error(&self) -> Option<EngineError> {
        self.error.borrow_mut().take()
    }

    /// Keep the first failure; answer `None` in its place.
    fn kept<T>(&self, result: Result<T, EngineError>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.error.borrow_mut().get_or_insert(error);
                None
            }
        }
    }

    fn box_of(&self, page: PageObjectNumber) -> Result<PdfRect, EngineError> {
        self.boxes.borrow_mut().of(self.session.document()?, page)
    }

    /// An annotation as a read gives it, in page space.
    pub fn page_annotation_of(&self, annotation: Value) -> Result<Value, EngineError> {
        crate::page_space::annotations::page_annotation_of(annotation, &mut |page| {
            self.box_of(page)
        })
    }

    /// Use the final values of simple writes, and the parents the prior
    /// store knows (`useWriteResults`).
    pub fn use_write_results(
        &self,
        events: &[Value],
        file_space: bool,
        prior: &'a RefCell<SyncRecordStore>,
    ) -> Result<(), EngineError> {
        let mut written = Vec::new();
        for event in events {
            let kind = event.get("type").and_then(Value::as_str);
            if kind != Some("annotations.created") && kind != Some("annotations.updated") {
                return Ok(());
            }
            let annotation = event.get("annotation").cloned().unwrap_or(Value::Null);
            if annotation.get("subtype").and_then(Value::as_str) == Some("popup") {
                return Ok(());
            }
            written.push(annotation);
        }
        for annotation in written {
            let current =
                if file_space { self.page_annotation_of(annotation)? } else { annotation };
            let Value::Object(current) = current else { continue };
            let Some(reference) = ref_of(&current) else { continue };
            self.written_by_ref.borrow_mut().insert(reference.key(), current);
        }
        *self.prior.borrow_mut() = Some(prior);
        Ok(())
    }

    /// The annotation `reference` names as the document holds it now, in
    /// page space; `None` when it is gone (`read`).
    pub fn read(
        &self,
        reference: &AnnotationRef,
    ) -> Result<Option<Map<String, Value>>, EngineError> {
        if let Some(written) = self.written_by_ref.borrow().get(&reference.key()) {
            return Ok(Some(written.clone()));
        }
        let wanted = reference.key();
        // Read one target directly. Further lookups before the next write
        // share a page read.
        if self.single_read.get() && !self.pages.borrow().contains_key(&reference.page().get()) {
            self.single_read.set(false);
            let row = match self.read_one(reference) {
                Ok(row) => row,
                // A page that is gone holds nothing.
                Err(error) if error.code == EngineErrorCode::NotFound => return Ok(None),
                Err(error) => return Err(error),
            };
            self.written_by_ref.borrow_mut().insert(wanted, row.clone());
            return Ok(Some(row));
        }
        let found = match self.with_page(reference.page(), |annotations| {
            annotations
                .iter()
                .find(|annotation| ref_of(annotation).is_some_and(|r| r.key() == wanted))
                .cloned()
        }) {
            Ok(found) => found,
            // A page that is gone holds nothing.
            Err(error) if error.code == EngineErrorCode::NotFound => None,
            Err(error) => return Err(error),
        };
        Ok(found)
    }

    /// The annotation `reference` names now, or as it was when it was last
    /// in the document (`readOrLastKnown`).
    pub fn read_or_last_known(
        &self,
        reference: &AnnotationRef,
    ) -> Result<Option<Map<String, Value>>, EngineError> {
        if let Some(found) = self.read(reference)? {
            return Ok(Some(found));
        }
        Ok(self.keys.borrow().last_known_of(reference).map(|gone| gone.annotation))
    }

    /// The ids of the bytes beside an annotation the document shows, or
    /// showed when it was last in it (`resourcesOf`).
    pub fn resources_of(
        &self,
        annotation: &Map<String, Value>,
    ) -> Result<Map<String, Value>, EngineError> {
        let subtype = annotation.get("subtype").and_then(Value::as_str).unwrap_or_default();
        if !has_resource_roles(subtype) {
            return Ok(Map::new());
        }
        let Some(reference) = ref_of(annotation) else { return Ok(Map::new()) };
        if self.read(&reference)?.is_none() {
            return Ok(self
                .keys
                .borrow()
                .last_known_of(&reference)
                .map(|gone| gone.resources)
                .unwrap_or_default());
        }
        let found = self
            .resources
            .borrow_mut()
            .of(self.session.document()?, &Value::Object(annotation.clone()))?;
        Ok(match found {
            Value::Object(found) => found,
            _ => Map::new(),
        })
    }

    /// The key the document shows `reference` under; `None` when it shows
    /// another annotation under that key, or none (`shownKeyOf`).
    pub fn shown_key_of(&self, reference: &AnnotationRef) -> Result<Option<String>, EngineError> {
        let Some(key) = SyncKeys::key_of_ref(self.keys, self.session, reference)? else {
            return Ok(None);
        };
        let text = encode_sync_key(&key);
        let shown = SyncKeys::ref_of_key(self.keys, self.session, &text)?;
        Ok(shown.filter(|shown| shown.key() == reference.key()).map(|_| text))
    }

    /// `annotation` as a record carries it (`shownOfAnnotation`).
    pub fn shown_of_annotation(
        &self,
        annotation: &Map<String, Value>,
    ) -> Result<SyncShown, EngineError> {
        let key_of = |reference: &AnnotationRef| -> Option<SyncKey> {
            let shown = self.kept(self.shown_key_of(reference))?;
            shown.as_ref()?;
            self.kept(SyncKeys::key_of_ref(self.keys, self.session, reference)).flatten()
        };
        let annotation_of = |reference: &AnnotationRef| -> Option<Map<String, Value>> {
            self.kept(self.read_or_last_known(reference)).flatten()
        };
        let data = sync_annotation_of(annotation, &key_of, &annotation_of);
        if let Some(error) = self.take_error() {
            return Err(error);
        }
        Ok(SyncShown { data, resources: self.resources_of(annotation)? })
    }

    /// A write changed `page`: read it again (`forget`).
    pub fn forget(&self, page: PageObjectNumber) {
        *self.prior.borrow_mut() = None;
        self.written_by_ref.borrow_mut().clear();
        self.pages.borrow_mut().remove(&page.get());
        self.shown.borrow_mut().clear();
        // A batch compares each update against the PDF left by the previous
        // write. Give that comparison a fresh single read instead of
        // listing the page again.
        self.single_read.set(true);
    }

    /// The one annotation `reference` names, as a list reads it, in page
    /// space (`RawAnnotationReader.readOne`).
    fn read_one(&self, reference: &AnnotationRef) -> Result<Map<String, Value>, EngineError> {
        self.cancel.check()?;
        let row =
            crate::features::annotation::read::list::read_one(self.session.document()?, reference)?;
        match self.page_annotation_of(Value::Object(row))? {
            Value::Object(annotation) => Ok(annotation),
            _ => Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "an annotation read as no object",
            )),
        }
    }

    fn with_page<T>(
        &self,
        page: PageObjectNumber,
        body: impl FnOnce(&[Map<String, Value>]) -> T,
    ) -> Result<T, EngineError> {
        if !self.pages.borrow().contains_key(&page.get()) {
            let owned = self.session.document()?;
            let page_index = owned.page_index(page)?;
            let records = crate::features::annotation::read::list::read_page_annotation_records(
                owned.document(),
                page_index,
                page,
                self.cancel,
            )?;
            let mut annotations = Vec::with_capacity(records.len());
            for record in &records {
                let value = serde_json::to_value(record).map_err(|e| {
                    EngineError::with_message(EngineErrorCode::Unknown, e.to_string())
                })?;
                if let Value::Object(annotation) = self.page_annotation_of(value)? {
                    annotations.push(annotation);
                }
            }
            self.pages.borrow_mut().insert(page.get(), annotations);
        }
        let pages = self.pages.borrow();
        Ok(body(pages.get(&page.get()).map(Vec::as_slice).unwrap_or_default()))
    }

    /// What the document shows under `key`, as a record carries it.
    pub fn shown_of_key_checked(&self, key: &str) -> Result<Option<SyncShown>, EngineError> {
        if let Some(known) = self.shown.borrow().get(key) {
            return Ok(known.clone());
        }
        let reference = SyncKeys::ref_of_key(self.keys, self.session, key)?;
        if let Some(reference) = &reference
            && !self.written_by_ref.borrow().contains_key(&reference.key())
            && let Some(prior) = *self.prior.borrow()
            && let Some(known) = prior.borrow().get(key).cloned()
            && let Some(data) = known.data()
        {
            return Ok(Some(SyncShown { data: data.clone(), resources: known.resources() }));
        }
        let annotation = match &reference {
            Some(reference) => self.read(reference)?,
            None => None,
        };
        let shown = match annotation {
            Some(annotation) => Some(self.shown_of_annotation(&annotation)?),
            None => None,
        };
        self.shown.borrow_mut().insert(key.to_owned(), shown.clone());
        Ok(shown)
    }

    fn linked_to_key(&self, key: &str) -> Result<Vec<String>, EngineError> {
        let Some(reference) = SyncKeys::ref_of_key(self.keys, self.session, key)? else {
            return Ok(Vec::new());
        };
        let target = reference.key();
        let children: Vec<AnnotationRef> = self.with_page(reference.page(), |annotations| {
            annotations
                .iter()
                .filter(|annotation| {
                    let reply_to = annotation
                        .get("reply")
                        .and_then(|reply| reply.get("to"))
                        .and_then(|to| serde_json::from_value::<AnnotationRef>(to.clone()).ok());
                    let parent = (annotation.get("subtype").and_then(Value::as_str)
                        == Some("popup"))
                    .then(|| annotation.get("parent"))
                    .flatten()
                    .and_then(|parent| {
                        serde_json::from_value::<AnnotationRef>(parent.clone()).ok()
                    });
                    [reply_to, parent].iter().flatten().any(|link| link.key() == target)
                })
                .filter_map(ref_of)
                .collect()
        })?;
        let mut linked = Vec::new();
        for child in children {
            if let Some(key) = self.shown_key_of(&child)? {
                linked.push(key);
            }
        }
        Ok(linked)
    }
}

impl SyncDocumentView for SessionView<'_> {
    fn shown_of(&self, key: &str) -> Option<SyncShown> {
        self.kept(self.shown_of_key_checked(key)).flatten()
    }

    fn linked_to(&self, key: &str) -> Vec<String> {
        self.kept(self.linked_to_key(key)).unwrap_or_default()
    }

    fn came_with_file(&self, key: &str) -> bool {
        self.kept(SyncKeys::came_with_file(self.keys, self.session, key)).unwrap_or(false)
    }

    /// The original a refusal puts back holds what the file showed: `None`
    /// for a key the file didn't come with (`fileOf`).
    fn file_of(&self, key: &str) -> Option<SyncShown> {
        if !self.came_with_file(key) {
            return None;
        }
        let store = self.store.borrow();
        let file = store
            .originals
            .as_ref()
            .and_then(|originals| originals.get(&key.to_owned()))
            .and_then(|original| original.file.as_ref())
            .map(|file| file.shown.clone());
        drop(store);
        if file.is_none() {
            self.kept::<()>(Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                format!("sync: missing original of {key}"),
            )));
        }
        file
    }

    /// A buffer the tracker holds, or this view read (`resourceBytesOf`).
    fn resource_bytes_of(&self, id: &str) -> Option<u64> {
        let held = self.retained.borrow().get(&id.to_owned()).map(|bytes| bytes.len() as u64);
        let bytes =
            held.or_else(|| self.resources.borrow().bytes_of(id).map(|bytes| bytes.len() as u64));
        if bytes.is_none() {
            self.kept::<()>(Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                format!("sync: missing retained resource {id}"),
            )));
        }
        bytes
    }
}
