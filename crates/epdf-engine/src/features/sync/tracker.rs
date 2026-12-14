//! The sync of one open document, kept beside it
//! (`packages/engine/services/src/features/sync/SyncTracker.ts`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use indexmap::IndexMap;
use serde_json::{Map, Value};

use super::journal::JournaledMap;
use super::pages_written_by::WrittenPages;
use super::read_page_keys::read_page_keys;
use super::record_store::SyncRecordStore;
use super::session_view::SessionView;
use super::watch::{AnnotationWriteWatch, SyncGone};
use super::write_plan::{SyncWritten, WritePlanInput, WriteServices, write_sync_plan};
use crate::cancel::CancelToken;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::transfer::ResourceCollector;
use crate::features::changes::item::ChangeItem;
use crate::features::transfer::bundle::BundleKind;
use crate::features::transfer::limits::{
    BundleLimits, DEFAULT_BUNDLE_LIMITS, Limit, assert_within_limit,
};
use crate::identity::{AnnotationRef, PageObjectNumber};
use crate::session::document::DocumentSession;
use crate::sync::key::{decode_sync_key, encode_sync_key, page_of_sync_key};
use crate::sync::local::{SyncLocalChangeInput, plan_local_change};
use crate::sync::plan::{SyncApplyInput, SyncPlan, plan_sync_apply};
use crate::sync::records::{
    Annotation, SyncKeyAssignment, SyncKeyContext, SyncLocalContext, local_key_assignments_of,
    records_of,
};
use crate::sync::rights::SyncAuthorContext;
use crate::sync::state::SyncServerState;
use crate::sync::types::{SyncApplyResult, SyncBase, SyncKey, SyncRecord, SyncResourceRoles};

/// What one local write sent, for its caller to hand on (`SyncLocalWrite`).
#[derive(Debug, Clone)]
pub(crate) struct SyncLocalWrite {
    pub op_id: String,
    /// The base is hashed only if a listener will receive the records.
    pub base: Option<SyncBase>,
    pub records: Vec<SyncRecord>,
    pub resources: IndexMap<String, Vec<u8>>,
    /// The writes that brought the document in line with what stands after
    /// it, in the file's space.
    pub settled: Vec<SyncWritten>,
}

/// What one apply did (`SyncApplied`).
#[derive(Debug, Clone)]
pub(crate) struct SyncApplied {
    pub result: SyncApplyResult,
    /// Each write it made, in order, in the file's space.
    pub written: Vec<SyncWritten>,
}

/// Where the saved layer a document was opened with is, to hash it at the
/// first need.
#[derive(Debug, Clone, Default)]
pub(crate) enum LayerHashSource {
    /// Opened with no saved layer (a fresh one, or none).
    #[default]
    None,
    /// The layer's bytes (an artifact or a raw delta).
    Bytes(Vec<u8>),
    /// A layer artifact read from disk, where it stays as opened.
    File(std::path::PathBuf),
}

/// What a document's sync knows of its keys (`SyncKeyTable`, and the tables
/// of `SyncTracker` behind it).
#[derive(Debug, Default)]
pub(crate) struct SyncKeys {
    /// Key strings of the file as opened, of the pages read.
    file_keys: HashSet<String>,
    /// The pages whose keys are read, by object number.
    read_pages: HashSet<u32>,
    /// Every page's keys are read: none is read again.
    every_page_read: bool,
    /// A write job runs: a page not read yet is not read.
    writing: bool,
    /// By ref string, the key an annotation has, or had when it was last in
    /// the document.
    ref_keys: JournaledMap<String, SyncKey>,
    /// By key string, the annotation the document shows under it.
    key_refs: JournaledMap<String, AnnotationRef>,
    /// Removed annotations, read only while collecting this job's records.
    gone: HashMap<String, SyncGone>,
}

impl SyncKeys {
    /// Read the keys of `pages` not read yet, or of every page, each page
    /// whole, from the document as it is now (`readKeysOf`).
    fn read_keys_of(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        pages: &WrittenPages,
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        if cell.borrow().every_page_read {
            return Ok(());
        }
        match pages {
            WrittenPages::Every => {
                let owned = session.document()?;
                let document = owned.document();
                for page_index in 0..document.page_count() {
                    cancel.check()?;
                    // A page that is no object of its own has no ref the
                    // engine writes through, so its annotations have no key.
                    if let Ok(page) =
                        PageObjectNumber::new(document.page_object_number_by_index(page_index))
                    {
                        Self::read_page_at(cell, session, page, page_index)?;
                    }
                }
                cell.borrow_mut().every_page_read = true;
            }
            WrittenPages::Pages(pages) => {
                for page in pages {
                    cancel.check()?;
                    Self::read_page(cell, session, *page)?;
                }
            }
        }
        Ok(())
    }

    /// Read one page's keys, if they aren't yet (`readPage`).
    fn read_page(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        page: PageObjectNumber,
    ) -> Result<(), EngineError> {
        {
            let keys = cell.borrow();
            if keys.every_page_read || keys.read_pages.contains(&page.get()) {
                return Ok(());
            }
            if keys.writing {
                // The write may have changed the page: its keys now are not
                // the file's as opened. Its kind must name the page.
                return Err(EngineError::with_message(
                    EngineErrorCode::Unknown,
                    format!("the sync keys of page {} were not read before this write", page.get()),
                )
                .with_details(serde_json::json!({ "page": page.get() })));
            }
        }
        // No such page: it has no keys, and gets none while a page is not
        // read (a write that adds a page reads every page first).
        match session.document()?.page_index(page) {
            Ok(page_index) => Self::read_page_at(cell, session, page, page_index),
            Err(error) if error.code == EngineErrorCode::NotFound => {
                cell.borrow_mut().read_pages.insert(page.get());
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Read the keys of `page`, at `page_index`, if they aren't yet: all of
    /// them, or none (`readPageAt`).
    fn read_page_at(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        page: PageObjectNumber,
        page_index: u32,
    ) -> Result<(), EngineError> {
        if cell.borrow().read_pages.contains(&page.get()) {
            return Ok(());
        }
        let assignments = read_page_keys(session.document()?.document(), page_index, page)?;
        let mut keys = cell.borrow_mut();
        let keys = &mut *keys;
        // Not the running job's change: a dropped job leaves the page read.
        for SyncKeyAssignment { reference, key } in assignments {
            let Some(key) = key else { continue };
            let text = encode_sync_key(&key);
            keys.file_keys.insert(text.clone());
            keys.ref_keys.unnoted(|map| map.set(reference.key(), key));
            keys.key_refs.unnoted(|map| map.set(text, reference));
        }
        keys.read_pages.insert(page.get());
        Ok(())
    }

    /// Read the keys of the page `key` names, if they aren't yet.
    fn read_page_of_key(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        key: &str,
    ) -> Result<(), EngineError> {
        if cell.borrow().every_page_read {
            return Ok(());
        }
        match decode_sync_key(key) {
            Some(decoded) => {
                Self::read_page(cell, session, page_of_sync_key(&decoded).object_number())
            }
            None => Ok(()),
        }
    }

    /// The key an annotation has, or had when it was last in the document
    /// (`keyOfRef`).
    pub fn key_of_ref(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        reference: &AnnotationRef,
    ) -> Result<Option<SyncKey>, EngineError> {
        Self::read_page(cell, session, reference.page())?;
        Ok(cell.borrow().ref_keys.get(&reference.key()).cloned())
    }

    /// The annotation the document shows under `key`, by its key string
    /// (`refOfKey`).
    pub fn ref_of_key(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        key: &str,
    ) -> Result<Option<AnnotationRef>, EngineError> {
        Self::read_page_of_key(cell, session, key)?;
        Ok(cell.borrow().key_refs.get(&key.to_owned()).cloned())
    }

    /// Whether the file as opened holds an annotation under `key`
    /// (`cameWithFile`).
    pub fn came_with_file(
        cell: &RefCell<Self>,
        session: &DocumentSession,
        key: &str,
    ) -> Result<bool, EngineError> {
        Self::read_page_of_key(cell, session, key)?;
        Ok(cell.borrow().file_keys.contains(key))
    }

    /// An annotation that is gone, as it was when it was last in the
    /// document (`lastKnownOf`).
    pub fn last_known_of(&self, reference: &AnnotationRef) -> Option<SyncGone> {
        self.gone.get(&reference.key()).cloned()
    }

    /// Each write's keys, given and taken, as it is made (`assign`).
    pub fn assign(&mut self, assignments: &[SyncKeyAssignment]) {
        for SyncKeyAssignment { reference, key } in assignments {
            let ref_text = reference.key();
            match key {
                Some(key) => {
                    let key_text = encode_sync_key(key);
                    if let Some(before) = self.ref_keys.get(&ref_text).cloned()
                        && encode_sync_key(&before) != key_text
                    {
                        self.release(&before, reference);
                    }
                    self.ref_keys.set(ref_text.clone(), key.clone());
                    self.key_refs.set(key_text, reference.clone());
                    self.gone.remove(&ref_text);
                }
                None => {
                    if let Some(before) = self.ref_keys.get(&ref_text).cloned() {
                        self.release(&before, reference);
                    }
                }
            }
        }
    }

    /// `reference` no longer shows under `key` (`release`).
    fn release(&mut self, key: &SyncKey, reference: &AnnotationRef) {
        let text = encode_sync_key(key);
        if self.key_refs.get(&text).is_some_and(|shown| shown.key() == reference.key()) {
            self.key_refs.delete(&text);
        }
    }

    fn clear(&mut self) {
        self.file_keys.clear();
        self.read_pages.clear();
        self.every_page_read = false;
        self.ref_keys.clear();
        self.key_refs.clear();
        self.gone.clear();
    }
}

/// The sync of one open document, kept beside the document, so every write
/// sees the table as the write before it left it (`SyncTracker`): the key
/// of every annotation, of the file as opened, read a page at a time at its
/// first need, and of each one made since; and a record for each changed
/// key, deletions and children waiting for their parents included. Only
/// records outside the PDF need bytes.
///
/// A document opened with sync commits every tracked write and its records
/// together, whether or not a change handler is listening.
#[derive(Debug)]
pub(crate) struct SyncTracker {
    /// A structural write needs a saved file before records can be
    /// exchanged again.
    paused: bool,
    pause_on_commit: bool,
    pub(crate) keys: RefCell<SyncKeys>,
    pub(crate) store: RefCell<SyncRecordStore>,
    /// Bytes needed for this job or for records the PDF cannot supply.
    bytes: RefCell<JournaledMap<String, Vec<u8>>>,
    /// What the last local write sent, until its job takes it.
    pending: Option<SyncLocalWrite>,
    /// The counters as the running job found them.
    state_before_job: Option<(i64, i64, Option<SyncServerState>)>,
    /// No listener was present when this job was requested.
    sends_nothing: bool,
    /// The hash of the saved layer the document was opened with: `None`
    /// until first needed.
    layer_sha256: Option<Option<String>>,
    layer: LayerHashSource,
    /// The session the records of local writes carry.
    sync_session: String,
    watch: AnnotationWriteWatch,
    /// How many times the layer was hashed, for tests.
    layer_hashes: usize,
}

/// What a tracked write uses besides the document.
pub(crate) struct SyncServices<'a> {
    pub fonts: Option<&'a crate::features::fonts::FontRegistry>,
    pub clock: &'a dyn crate::clock::Clock,
    pub ids: &'a dyn crate::ids::IdSource,
}

impl SyncTracker {
    /// Keep the sync of a session that just opened and has not been
    /// written (`SyncTracker.keep`). No key is read yet. Answers the tracker
    /// and the watch the session's writes report to.
    pub fn keep(
        sync_session: impl Into<String>,
        layer: LayerHashSource,
    ) -> (Rc<RefCell<SyncTracker>>, AnnotationWriteWatch) {
        let watch = AnnotationWriteWatch::default();
        watch.state.borrow_mut().collect_removed = true;
        let tracker = Rc::new(RefCell::new(SyncTracker {
            paused: false,
            pause_on_commit: false,
            keys: RefCell::default(),
            store: RefCell::default(),
            bytes: RefCell::default(),
            pending: None,
            state_before_job: None,
            sends_nothing: false,
            layer_sha256: None,
            layer,
            sync_session: sync_session.into(),
            watch: watch.clone(),
            layer_hashes: 0,
        }));
        let watch = AnnotationWriteWatch { tracker: Rc::downgrade(&tracker), ..watch };
        tracker.borrow_mut().watch = watch.clone();
        (tracker, watch)
    }

    /// How many times the saved layer was hashed.
    #[doc(hidden)]
    pub fn layer_hashes(&self) -> usize {
        self.layer_hashes
    }

    fn set_collecting(&self) {
        self.watch.state.borrow_mut().collect_removed = !(self.paused || self.pause_on_commit);
    }

    // --- a document that takes new bytes

    /// The document took new bytes (a signature completed): its sync starts
    /// over, as that of a document just opened on them (`startOver`). The
    /// saved layer is part of the new bytes.
    pub fn start_over(&mut self) {
        self.paused = false;
        self.pause_on_commit = false;
        self.forget();
        self.layer = LayerHashSource::None;
        self.set_collecting();
    }

    /// Let go of everything kept of the file (`forget`).
    fn forget(&mut self) {
        self.journal_keep();
        *self.store.borrow_mut() = SyncRecordStore::default();
        self.state_before_job = None;
        self.pending = None;
        self.keys.borrow_mut().clear();
        self.bytes.borrow_mut().clear();
        let mut watch = self.watch.state.borrow_mut();
        watch.minted.clear();
        watch.gone.clear();
        watch.bytes.clear();
        drop(watch);
        self.layer_sha256 = None;
    }

    // --- the file the records belong to

    /// The file as opened: the document's version, and the saved layer it
    /// was opened with (`base`).
    pub fn base(&mut self, session: &DocumentSession) -> Result<SyncBase, EngineError> {
        if self.paused {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                "sync: save and reopen the changed document before exchanging records",
            )
            .with_details(serde_json::json!({ "reason": "needs-new-base" })));
        }
        let version = crate::features::signature::reader::version(session)?;
        let layer_sha256 = self.layer_opened_with()?;
        Ok(SyncBase { sha256: version.sha256, size_bytes: version.size_bytes, layer_sha256 })
    }

    /// The hash of the saved layer the document was opened with, worked out
    /// once, at its first need (`layerOpenedWith`).
    fn layer_opened_with(&mut self) -> Result<Option<String>, EngineError> {
        if let Some(known) = &self.layer_sha256 {
            return Ok(known.clone());
        }
        let hex = |bytes: &[u8]| -> Result<String, EngineError> {
            let id = crate::features::transfer::bundle::resource_id_of(bytes)?;
            Ok(id.trim_start_matches("sha256-").to_owned())
        };
        let hash = match &self.layer {
            LayerHashSource::None => None,
            LayerHashSource::Bytes(bytes) => Some(hex(bytes)?),
            LayerHashSource::File(path) => {
                let bytes = std::fs::read(path).map_err(|e| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("reading the layer file '{}' failed: {e}", path.display()),
                    )
                })?;
                Some(hex(&bytes)?)
            }
        };
        if hash.is_some() {
            self.layer_hashes += 1;
        }
        self.layer_sha256 = Some(hash.clone());
        Ok(hash)
    }

    // --- the keys of the file as opened

    /// Read keys while each affected page still has its original
    /// annotations (`beforeWrite`). A lookup on an unread page during the
    /// write fails the transaction.
    pub fn before_write(
        &self,
        session: &DocumentSession,
        pages: &WrittenPages,
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        SyncKeys::read_keys_of(&self.keys, session, pages, cancel)?;
        self.keys.borrow_mut().writing = true;
        Ok(())
    }

    /// The write job ended, done or failed (`writeEnded`).
    pub fn write_ended(&self) {
        self.keys.borrow_mut().writing = false;
    }

    // --- lookups

    /// The key of the annotation `reference` names, or named while it was
    /// in the document (`keyOf`).
    pub fn key_of(
        &self,
        session: &DocumentSession,
        reference: &AnnotationRef,
        cancel: &CancelToken,
    ) -> Result<Option<SyncKey>, EngineError> {
        cancel.check()?;
        SyncKeys::key_of_ref(&self.keys, session, reference)
    }

    /// The annotation the document shows under `key`; `None` when it shows
    /// none (`refOf`).
    pub fn ref_of(
        &self,
        session: &DocumentSession,
        key: &SyncKey,
        cancel: &CancelToken,
    ) -> Result<Option<AnnotationRef>, EngineError> {
        cancel.check()?;
        let Some(reference) = SyncKeys::ref_of_key(&self.keys, session, &encode_sync_key(key))?
        else {
            return Ok(None);
        };
        Ok(holds(session, &reference)?.then_some(reference))
    }

    /// Whether another object shows under the key `reference` had: sync
    /// made the annotation again, from a later record, while `reference`
    /// was gone (`shownAsAnother`).
    pub fn shown_as_another(
        &self,
        session: &DocumentSession,
        reference: &AnnotationRef,
    ) -> Result<bool, EngineError> {
        let Some(key) = SyncKeys::key_of_ref(&self.keys, session, reference)? else {
            return Ok(false);
        };
        let shown = SyncKeys::ref_of_key(&self.keys, session, &encode_sync_key(&key))?;
        Ok(shown.is_some_and(|shown| shown.key() != reference.key()))
    }

    // --- the job a write runs in

    fn journal_begin(&mut self) {
        let mut keys = self.keys.borrow_mut();
        keys.ref_keys.begin();
        keys.key_refs.begin();
        drop(keys);
        self.bytes.borrow_mut().begin();
        self.store.borrow_mut().begin();
    }

    fn journal_keep(&mut self) {
        let mut keys = self.keys.borrow_mut();
        keys.ref_keys.keep();
        keys.key_refs.keep();
        drop(keys);
        self.bytes.borrow_mut().keep();
        self.store.borrow_mut().keep();
    }

    fn journal_take_back(&mut self) {
        let mut keys = self.keys.borrow_mut();
        keys.ref_keys.take_back();
        keys.key_refs.take_back();
        drop(keys);
        self.bytes.borrow_mut().take_back();
        self.store.borrow_mut().take_back();
    }

    /// A write job opens its transaction: what the job changes in the table
    /// from now on is noted, for a dropped one to take back (`beginJob`).
    pub fn begin_job(&mut self, sends_nothing: bool) {
        let store = self.store.borrow();
        let state = &store.state;
        let before = (state.waiting_count, state.waiting_bytes, state.server.clone());
        drop(store);
        self.state_before_job = Some(before);
        self.sends_nothing = sends_nothing;
        self.journal_begin();
        self.begin_write();
    }

    /// Mark a structural write while it can still roll back
    /// (`requireNewBase`).
    pub fn require_new_base(&mut self) {
        self.pause_on_commit = true;
        self.pending = None;
        self.set_collecting();
    }

    /// The job's transaction ended: kept, or dropped, which puts the table
    /// back as the job found it (`endJob`).
    pub fn end_job(&mut self, kept: bool) {
        if self.pause_on_commit && kept {
            // Keep ref and key lookups for local edits and undo. Never
            // replay a waiting annotation or its bytes into a different page
            // or a redaction.
            self.paused = true;
            *self.store.borrow_mut() = SyncRecordStore::default();
            self.bytes.borrow_mut().clear();
        }
        self.keys.borrow_mut().gone.clear();
        {
            let mut watch = self.watch.state.borrow_mut();
            watch.gone.clear();
            watch.bytes.clear();
        }
        self.pause_on_commit = false;
        self.set_collecting();
        let before = self.state_before_job.take();
        self.sends_nothing = false;
        self.pending = None;
        match before {
            Some((waiting_count, waiting_bytes, server)) if !kept => {
                self.journal_take_back();
                let mut store = self.store.borrow_mut();
                store.state.waiting_count = waiting_count;
                store.state.waiting_bytes = waiting_bytes;
                store.state.server = server;
            }
            _ => self.journal_keep(),
        }
    }

    // --- local writes

    /// A write is about to run: forget what the last write created
    /// (`beginWrite`).
    pub fn begin_write(&mut self) {
        let mut watch = self.watch.state.borrow_mut();
        watch.minted.clear();
        watch.changed_notes.clear();
        drop(watch);
        self.pending = None;
    }

    /// What the deletes since the last look removed, into the tables.
    fn take_removed(&self) {
        let (gone, bytes) = {
            let mut watch = self.watch.state.borrow_mut();
            (std::mem::take(&mut watch.gone), std::mem::take(&mut watch.bytes))
        };
        let mut keys = self.keys.borrow_mut();
        for (reference, removed) in gone {
            keys.gone.insert(reference, removed);
        }
        drop(keys);
        let mut held = self.bytes.borrow_mut();
        for (id, bytes) in bytes {
            held.set(id, bytes);
        }
    }

    /// A local write ran in its job's transaction: collect its records
    /// before publishing the result or committing the document
    /// (`noteChange`). `file_space`: the items' annotations are in the
    /// file's coordinates.
    pub fn note_change(
        &mut self,
        session: &DocumentSession,
        op_id: &str,
        items: &[ChangeItem],
        cancel: &CancelToken,
        file_space: bool,
        services: &SyncServices<'_>,
    ) -> Result<(), EngineError> {
        self.take_removed();
        let mut events = Vec::new();
        for item in items {
            events.extend(item.events()?);
        }
        if events.is_empty() {
            return Ok(());
        }
        let type_of = |event: &Value| event.get("type").and_then(Value::as_str).map(str::to_owned);
        // Skipped items emit no events. Structural writes describe a new
        // layout and may have no individual affected pages.
        if events.iter().any(|event| {
            matches!(
                type_of(event).as_deref(),
                Some(
                    "pages.deleted"
                        | "pages.inserted"
                        | "pages.restored"
                        | "pages.rotated"
                        | "pages.reordered"
                )
            )
        }) {
            self.require_new_base();
        }
        if !events.iter().any(|event| type_of(event).is_some_and(|t| t.starts_with("annotations.")))
        {
            return Ok(());
        }
        let (minted, changed_notes) = {
            let watch = self.watch.state.borrow();
            let notes: HashMap<String, AnnotationRef> = watch
                .changed_notes
                .iter()
                .map(|(popup, note)| (popup.key(), note.clone()))
                .collect();
            (watch.minted.clone(), notes)
        };
        let error: RefCell<Option<EngineError>> = RefCell::new(None);
        if self.paused || self.pause_on_commit {
            // A paused write needs no annotation data from the PDF.
            let context =
                KeyContext { session, keys: &self.keys, minted: &minted, services, error: &error };
            let assignments = local_key_assignments_of(&events, &context);
            if let Some(error) = error.into_inner() {
                return Err(error);
            }
            self.keys.borrow_mut().assign(&assignments);
            return Ok(());
        }
        let view = SessionView::new(session, &self.keys, cancel);
        // A simple write already has the final values. A popup, import or
        // mixed batch can also change an earlier item's linked objects.
        let simple_creates =
            items.iter().all(|item| matches!(item, ChangeItem::AnnotationsCreate { .. }));
        let simple_update = events.len() == 1
            && type_of(&events[0]).as_deref() == Some("annotations.updated")
            && events[0]["meta"]["changedRefs"].as_array().is_some_and(|refs| refs.len() == 1);
        if simple_creates || simple_update {
            view.use_write_results(&events, file_space, &self.store)?;
        }
        let current = |reference: &AnnotationRef| -> Result<Option<Annotation>, EngineError> {
            view.read_or_last_known(reference)
        };
        // Each annotation as the document holds it after the whole write, in
        // page space.
        let mut read = Vec::with_capacity(events.len());
        for mut event in events {
            match type_of(&event).as_deref() {
                Some("annotations.created" | "annotations.updated") => {
                    if let Some(reference) = ref_in(&event["annotation"])
                        && let Some(found) = current(&reference)?
                    {
                        event["annotation"] = Value::Object(found);
                    }
                }
                Some("annotations.restored") => {
                    if let Some(list) = event.get_mut("annotations").and_then(Value::as_array_mut) {
                        for annotation in list.iter_mut() {
                            if let Some(reference) = ref_in(annotation)
                                && let Some(found) = current(&reference)?
                            {
                                *annotation = Value::Object(found);
                            }
                        }
                    }
                }
                _ => {}
            }
            read.push(event);
        }
        let context = LocalContext {
            keys: KeyContext {
                session,
                keys: &self.keys,
                minted: &minted,
                services,
                error: &error,
            },
            view: &view,
            sync_session: &self.sync_session,
            changed_notes: &changed_notes,
        };
        let change = records_of(&read, &self.store.borrow().state, &context);
        if let Some(error) = error.borrow_mut().take() {
            return Err(error);
        }
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        self.keys.borrow_mut().assign(&change.keys);
        let store = self.store.borrow();
        let plan = plan_local_change(SyncLocalChangeInput {
            state: &store.state,
            change: &change,
            op_id,
            document: &view,
            limits: None,
        });
        drop(store);
        let plan = plan?;
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        let (settled, mut collected) =
            self.carry_out(session, &plan, view, cancel, None, services)?;
        if (self.sends_nothing || change.records.is_empty()) && settled.is_empty() {
            return Ok(());
        }
        let base = if self.sends_nothing { None } else { Some(self.base(session)?) };
        let resources = if self.sends_nothing {
            IndexMap::new()
        } else {
            self.bytes_of(session, &change.records, &mut collected)?
        };
        self.pending = Some(SyncLocalWrite {
            op_id: op_id.to_owned(),
            base,
            records: if self.sends_nothing { Vec::new() } else { change.records.clone() },
            resources,
            settled,
        });
        Ok(())
    }

    /// What the last local write sent, once: `None` when it sent nothing
    /// (`takeLocalWrite`).
    pub fn take_local_write(&mut self) -> Option<SyncLocalWrite> {
        self.pending.take()
    }

    // --- records from elsewhere

    /// Records written elsewhere, checked against the same document the
    /// transaction writes (`apply`).
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &mut self,
        session: &DocumentSession,
        records: &[SyncRecord],
        resources: &IndexMap<String, Vec<u8>>,
        limits: Option<BundleLimits>,
        cancel: &CancelToken,
        author: Option<&SyncAuthorContext>,
        services: &SyncServices<'_>,
    ) -> Result<SyncApplied, EngineError> {
        self.pending = None;
        // A duplicate or superseded change cannot replace bytes already held.
        for (id, bytes) in resources {
            if author.is_some() {
                cancel.check()?;
                if *id != crate::features::transfer::bundle::resource_id_of(bytes)? {
                    return Err(EngineError::with_message(
                        EngineErrorCode::InvalidArg,
                        "sync resource does not match its id",
                    )
                    .with_details(serde_json::json!({ "field": "resources", "id": id })));
                }
            }
            let mut held = self.bytes.borrow_mut();
            if !held.contains_key(id) {
                held.set(id.clone(), bytes.clone());
            }
        }
        let view = SessionView::new(session, &self.keys, cancel);
        let store = self.store.borrow();
        let plan = plan_sync_apply(SyncApplyInput {
            state: &store.state,
            records,
            document: &view,
            author,
            limits,
        });
        drop(store);
        let plan = plan?;
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        let (written, _) = self.carry_out(session, &plan, view, cancel, limits, services)?;
        Ok(SyncApplied { result: plan.result, written })
    }

    /// Everything that differs from the file as opened: a record for each
    /// key written since it opened, shown, waiting or deleted, and the bytes
    /// they name (`snapshot`).
    pub fn snapshot(
        &self,
        session: &DocumentSession,
        cancel: &CancelToken,
    ) -> Result<(Vec<SyncRecord>, IndexMap<String, Vec<u8>>), EngineError> {
        let mut records = Vec::new();
        let store = self.store.borrow();
        for record in store.records() {
            cancel.check()?;
            records.push((**record).clone());
        }
        drop(store);
        let mut collector = None;
        let resources = self.bytes_of(session, &records, &mut collector)?;
        Ok((records, resources))
    }

    // --- what both do

    /// Make a plan's writes, then keep its state and the bytes its waiting
    /// records name (`carryOut`). Answers the writes and what the view read.
    fn carry_out(
        &self,
        session: &DocumentSession,
        plan: &SyncPlan,
        view: SessionView<'_>,
        cancel: &CancelToken,
        limits: Option<BundleLimits>,
        services: &SyncServices<'_>,
    ) -> Result<(Vec<SyncWritten>, Option<ResourceCollector>), EngineError> {
        let to_validate = &plan.result.waiting;
        let mut written = Vec::new();
        if !plan.writes.is_empty() || !to_validate.is_empty() {
            let store = self.store.borrow();
            let bytes = self.bytes.borrow();
            let sync_session = self.sync_session.clone();
            let session_of = |key: &str| -> String {
                let record = match plan.accepted.get(key) {
                    Some(accepted) => accepted.clone(),
                    None => store.get(key).cloned(),
                };
                record
                    .and_then(|record| record.rev().map(|rev| rev.session.clone()))
                    .unwrap_or_else(|| sync_session.clone())
            };
            let bytes_of = |id: &str| -> Option<Vec<u8>> {
                bytes
                    .get(&id.to_owned())
                    .cloned()
                    .or_else(|| view.resources.borrow().bytes_of(id).map(<[u8]>::to_vec))
            };
            written = write_sync_plan(WritePlanInput {
                session,
                keys: &self.keys,
                view: &view,
                writes: &plan.writes,
                to_validate,
                session_of: &session_of,
                bytes_of: &bytes_of,
                services: WriteServices {
                    fonts: services.fonts,
                    clock: services.clock,
                    ids: services.ids,
                    watch: Some(&self.watch),
                },
                cancel,
            })?;
            drop(store);
            drop(bytes);
        }
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        let collected = view.resources.into_inner();
        self.take_removed();
        self.store.borrow_mut().commit(plan);
        self.keep_waiting_bytes(&collected, limits.unwrap_or(DEFAULT_BUNDLE_LIMITS))?;
        Ok((written, Some(collected)))
    }

    /// The bytes `records` name, each once, from the document or from what
    /// was kept (`bytesOf`).
    fn bytes_of(
        &self,
        session: &DocumentSession,
        records: &[SyncRecord],
        collector: &mut Option<ResourceCollector>,
    ) -> Result<IndexMap<String, Vec<u8>>, EngineError> {
        let mut found: IndexMap<String, Vec<u8>> = IndexMap::new();
        for record in records {
            for id in record.resources().values().filter_map(Value::as_str) {
                if id.is_empty() || found.contains_key(id) {
                    continue;
                }
                let mut bytes = self.bytes.borrow().get(&id.to_owned()).cloned().or_else(|| {
                    collector.as_ref().and_then(|c| c.bytes_of(id)).map(<[u8]>::to_vec)
                });
                // Only the requested resource, by raw ref: no annotation list
                // or page load is needed. The record's hash must still match.
                if bytes.is_none()
                    && let Some(data) = record.data()
                    && let Some(key) = record.key()
                    && let Some(reference) =
                        SyncKeys::ref_of_key(&self.keys, session, &encode_sync_key(key))?
                {
                    let collector = collector.get_or_insert_with(ResourceCollector::unlimited);
                    let mut probe = Map::new();
                    probe
                        .insert("ref".into(), serde_json::to_value(&reference).unwrap_or_default());
                    probe
                        .insert("subtype".into(), data.get("subtype").cloned().unwrap_or_default());
                    collector.of(session.document()?, &Value::Object(probe))?;
                    bytes = collector.bytes_of(id).map(<[u8]>::to_vec);
                }
                let Some(bytes) = bytes else {
                    return Err(EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("sync: the bytes of resource {id} are not known"),
                    ));
                };
                found.insert(id.to_owned(), bytes);
            }
        }
        Ok(found)
    }

    /// The PDF holds visible resources: keep bytes only for records held
    /// outside it (`keepWaitingBytes`).
    fn keep_waiting_bytes(
        &self,
        collected: &ResourceCollector,
        limits: BundleLimits,
    ) -> Result<(), EngineError> {
        let store = self.store.borrow();
        let mut named: indexmap::IndexSet<String> = store.waiting_resources().cloned().collect();
        if let Some(server) = &store.state.server {
            for record in server.kept_aside.values() {
                for id in record.resources().values().filter_map(Value::as_str) {
                    named.insert(id.to_owned());
                }
            }
        }
        let kind = BundleKind::Annotation;
        assert_within_limit(kind, &limits, Limit::Resources, named.len() as u64)?;
        let mut total = store.state.waiting_bytes.max(0) as u64;
        drop(store);
        let mut held = self.bytes.borrow_mut();
        for id in &named {
            let bytes = held
                .get(id)
                .cloned()
                .or_else(|| collected.bytes_of(id).map(<[u8]>::to_vec))
                .ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("sync: missing retained resource {id}"),
                    )
                })?;
            assert_within_limit(kind, &limits, Limit::ResourceBytes, bytes.len() as u64)?;
            total += bytes.len() as u64;
            assert_within_limit(kind, &limits, Limit::BundleBytes, total)?;
            held.set(id.clone(), bytes);
        }
        let unnamed: Vec<String> = held.keys().filter(|id| !named.contains(*id)).cloned().collect();
        for id in unnamed {
            held.delete(&id);
        }
        Ok(())
    }

    /// The ids of the buffers the tracker holds, for tests.
    #[doc(hidden)]
    pub fn held_resources(&self) -> Vec<String> {
        self.bytes.borrow().keys().cloned().collect()
    }

    /// The waiting keys, for tests.
    #[doc(hidden)]
    pub fn waiting_keys(&self) -> Vec<String> {
        self.store.borrow().state.waiting.keys().cloned().collect()
    }

    /// The buffers waiting records name, for tests.
    #[doc(hidden)]
    pub fn waiting_resources(&self) -> Vec<String> {
        self.store.borrow().waiting_resources().cloned().collect()
    }

    /// Whether exchange is paused until the document is saved and opened
    /// again.
    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

/// Whether the document holds `reference` now (`holds`): the table still
/// names an annotation that left without a delete of its own, with its page
/// or drawn into the page by a flatten.
fn holds(session: &DocumentSession, reference: &AnnotationRef) -> Result<bool, EngineError> {
    let owned = session.document()?;
    let page_index = match owned.page_index(reference.page()) {
        Ok(index) => index,
        Err(error) if error.code == EngineErrorCode::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match crate::features::annotation::write::resolve::resolve_annotation_index_raw(
        owned.document(),
        page_index,
        reference,
    ) {
        Ok(_) => Ok(true),
        Err(error) if error.code == EngineErrorCode::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn ref_in(annotation: &Value) -> Option<AnnotationRef> {
    serde_json::from_value(annotation.get("ref")?.clone()).ok()
}

/// What a local change's keys are worked out from (`keys` in `noteChange`).
struct KeyContext<'a> {
    session: &'a DocumentSession,
    keys: &'a RefCell<SyncKeys>,
    minted: &'a HashSet<(u32, String)>,
    services: &'a SyncServices<'a>,
    error: &'a RefCell<Option<EngineError>>,
}

impl KeyContext<'_> {
    fn kept<T>(&self, result: Result<T, EngineError>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.error.borrow_mut().get_or_insert(error);
                None
            }
        }
    }
}

impl SyncKeyContext for KeyContext<'_> {
    fn key_of(&self, reference: &AnnotationRef) -> Option<SyncKey> {
        self.kept(SyncKeys::key_of_ref(self.keys, self.session, reference)).flatten()
    }

    fn engine_minted_name(&self, reference: &AnnotationRef, name: &str) -> bool {
        self.minted.contains(&(reference.page().get(), name.to_owned()))
    }

    fn mint_name(&self) -> String {
        self.kept(self.session.mint_annotation_name(self.services.clock, self.services.ids))
            .unwrap_or_default()
    }
}

/// The document around one local change (`SyncLocalContext`).
struct LocalContext<'a, 'v> {
    keys: KeyContext<'a>,
    view: &'a SessionView<'v>,
    sync_session: &'a str,
    changed_notes: &'a HashMap<String, AnnotationRef>,
}

impl SyncKeyContext for LocalContext<'_, '_> {
    fn key_of(&self, reference: &AnnotationRef) -> Option<SyncKey> {
        self.keys.key_of(reference)
    }

    fn engine_minted_name(&self, reference: &AnnotationRef, name: &str) -> bool {
        self.keys.engine_minted_name(reference, name)
    }

    fn mint_name(&self) -> String {
        self.keys.mint_name()
    }
}

impl SyncLocalContext for LocalContext<'_, '_> {
    fn session(&self) -> String {
        self.sync_session.to_owned()
    }

    fn annotation_of(&self, reference: &AnnotationRef) -> Option<Annotation> {
        self.keys.kept(self.view.read_or_last_known(reference)).flatten()
    }

    fn note_changed_by_popup(&self, popup: &AnnotationRef) -> Option<AnnotationRef> {
        self.changed_notes.get(&popup.key()).cloned()
    }

    fn resources_of(&self, annotation: &Annotation) -> SyncResourceRoles {
        self.keys.kept(self.view.resources_of(annotation)).unwrap_or_default()
    }
}
