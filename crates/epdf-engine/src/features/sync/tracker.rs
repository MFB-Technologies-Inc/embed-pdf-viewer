//! The sync of one open document, kept beside it
//! (`packages/engine/services/src/features/sync/SyncTracker.ts`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use indexmap::IndexMap;
use serde_json::{Map, Value};

use super::checkpoint_writer::SyncCheckpointWriter;
use super::client::SyncAnswerStatus;
use super::journal::JournaledMap;
use super::original::{SyncOriginal, capture_file_original, capture_removals};
use super::pages_written_by::WrittenPages;
use super::read_page_keys::read_page_keys;
use super::record_store::SyncRecordStore;
use super::session_view::SessionView;
use super::submissions::{SyncSubmissions, pending_full};
use super::watch::{AnnotationWriteWatch, SyncGone};
use super::write_plan::{SyncWritten, WritePlanInput, WriteServices, write_sync_plan};
use crate::cancel::CancelToken;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::appearance::AnnotationFamily;
use crate::features::annotation::transfer::ResourceCollector;
use crate::features::annotation::write::reorder::{
    apply_reorder, family_order, plan_reorder, read_page_stack,
};
use crate::features::changes::item::ChangeItem;
use crate::features::transfer::bundle::BundleKind;
use crate::features::transfer::limits::{
    BundleLimits, DEFAULT_BUNDLE_LIMITS, Limit, assert_within_limit,
};
use crate::identity::{AnnotationRef, PageObjectNumber, PageRef};
use crate::mutation::list_position::{End, ListPosition};
use crate::session::document::DocumentSession;
use crate::sync::answer::{SyncAnswerInput, plan_sync_answer};
#[cfg(feature = "call-count")]
use crate::sync::checkpoint::SyncCheckpoint;
use crate::sync::checkpoint::{SyncCheckpointChanges, SyncCheckpointScope};
use crate::sync::codec::{SyncInputCheck, assert_sync_input, base_value, sync_answer_of};
use crate::sync::key::{decode_sync_key, encode_sync_key, page_of_sync_key};
use crate::sync::local::{SyncLocalChangeInput, plan_local_change};
use crate::sync::plan::{SyncApplyInput, SyncPlan, plan_sync_apply};
use crate::sync::read_checkpoint::{
    SyncCheckpointContext, plan_sync_checkpoint, read_sync_checkpoint,
};
use crate::sync::record_checks::sync_links_of;
use crate::sync::records::{
    Annotation, SyncKeyAssignment, SyncKeyContext, SyncLocalContext, local_key_assignments_of,
    records_of,
};
use crate::sync::rights::SyncAuthorContext;
use crate::sync::state::{SyncOrdering, SyncServerState};
use crate::sync::types::{
    SyncApplyResult, SyncBase, SyncKey, SyncRecord, SyncResourceRoles, SyncResources,
    SyncSubmission,
};

/// The records a snapshot holds and the bytes they name.
type Snapshot = (Vec<SyncRecord>, IndexMap<String, Vec<u8>>);

/// What one local write sent, for its caller to hand on (`SyncLocalWrite`).
#[derive(Debug, Clone)]
pub(crate) struct SyncLocalWrite {
    pub op_id: String,
    /// A server submission committed: the sender reads its bytes with
    /// `sync.pending` (`enqueued`).
    pub enqueued: bool,
    /// The base is hashed only if a listener will receive the records.
    pub base: Option<SyncBase>,
    pub records: Vec<SyncRecord>,
    pub resources: IndexMap<String, Vec<u8>>,
    /// The writes that brought the document in line with what stands after
    /// it, in the file's space.
    pub settled: Vec<SyncWritten>,
}

/// How a plan is carried out (`carryOut`'s `options`).
#[derive(Default)]
struct CarryOut<'a> {
    /// The limits the bytes kept for waiting records are held to; the
    /// bundles' when `None`.
    limits: Option<BundleLimits>,
    /// Records that could write later, checked before they are kept: what
    /// waits and what was kept aside when `None`.
    to_validate: Option<&'a [SyncRecord]>,
    /// The plan comes with a new submission, which needs room in the
    /// pending budget (`newSubmission`).
    new_submission: bool,
}

/// What one answer did (`answer`'s `{ status, written }`).
#[derive(Debug, Clone)]
pub(crate) struct SyncAnswered {
    pub status: SyncAnswerStatus,
    /// Each write it made, in order, in the file's space.
    pub written: Vec<SyncWritten>,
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
    /// The server state as the running job found it.
    state_before_job: Option<Option<SyncServerState>>,
    /// No listener was present when this job was requested.
    sends_nothing: bool,
    /// Why this job may not enqueue a submission: its caller could not
    /// deliver one (`deliveryError`).
    delivery_error: Option<EngineError>,
    /// Who decides the order of the records (`order`).
    order: SyncOrdering,
    /// What storage holds of the document's sync, counted while a storage
    /// claim covers it (`checkpoints`).
    checkpoints: RefCell<Option<SyncCheckpointWriter>>,
    /// A storage claim covered the document: it covers only the original
    /// base, also across repeated signatures (`storageBound`).
    storage_bound: bool,
    /// What the running job changes in storage, prepared before it commits
    /// (`prepared`).
    prepared: RefCell<Option<SyncCheckpointChanges>>,
    /// The hash of the saved layer the document was opened with: `None`
    /// until first needed.
    layer_sha256: Option<Option<String>>,
    layer: LayerHashSource,
    /// The session the records of local writes carry.
    sync_session: String,
    watch: AnnotationWriteWatch,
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
        order: SyncOrdering,
    ) -> (Rc<RefCell<SyncTracker>>, AnnotationWriteWatch) {
        let watch = AnnotationWriteWatch::default();
        watch.state.borrow_mut().collect_removed = true;
        let tracker = Rc::new(RefCell::new(SyncTracker {
            paused: false,
            pause_on_commit: false,
            keys: RefCell::default(),
            store: RefCell::new(SyncRecordStore::new(order)),
            bytes: RefCell::default(),
            pending: None,
            state_before_job: None,
            sends_nothing: false,
            delivery_error: None,
            order,
            checkpoints: RefCell::new(None),
            storage_bound: false,
            prepared: RefCell::new(None),
            layer_sha256: None,
            layer,
            sync_session: sync_session.into(),
            watch: watch.clone(),
        }));
        let watch = AnnotationWriteWatch { tracker: Rc::downgrade(&tracker), ..watch };
        tracker.borrow_mut().watch = watch.clone();
        (tracker, watch)
    }

    fn set_collecting(&self) {
        self.watch.state.borrow_mut().collect_removed = !(self.paused || self.pause_on_commit);
    }

    // --- a document that takes new bytes

    /// The document took new bytes (a signature completed): its sync starts
    /// over, as that of a document just opened on them (`startOver`). The
    /// saved layer is part of the new bytes.
    pub fn start_over(&mut self) {
        // A storage claim only covers the original base, including across
        // repeated signatures.
        self.paused = self.storage_bound;
        self.pause_on_commit = false;
        self.forget();
        self.layer = LayerHashSource::None;
        self.set_collecting();
    }

    /// Let go of everything kept of the file (`forget`).
    fn forget(&mut self) {
        self.journal_keep();
        *self.checkpoints.get_mut() = None;
        *self.store.borrow_mut() = SyncRecordStore::new(self.order);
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
            LayerHashSource::Bytes(bytes) => {
                #[cfg(feature = "call-count")]
                super::probe::layer_hashed(false);
                Some(hex(bytes)?)
            }
            LayerHashSource::File(path) => {
                #[cfg(feature = "call-count")]
                super::probe::layer_hashed(true);
                let bytes = std::fs::read(path).map_err(|e| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("reading the layer file '{}' failed: {e}", path.display()),
                    )
                })?;
                Some(hex(&bytes)?)
            }
        };
        self.layer_sha256 = Some(hash.clone());
        Ok(hash)
    }

    // --- the keys of the file as opened

    /// Read keys while each affected page still has its original
    /// annotations (`beforeWrite`). A lookup on an unread page during the
    /// write fails the transaction.
    pub fn before_write(
        &mut self,
        session: &DocumentSession,
        pages: &WrittenPages,
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        // A layer includes its base hash in captures once it knows it. Read
        // it before the first server write so undo and refusal compare the
        // same bytes.
        if self.order == SyncOrdering::Server && !self.paused && self.layer_sha256.is_none() {
            self.base(session)?;
        }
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

    /// What a refusal of `key` puts back, while one is kept (`originalOf`).
    /// Only the `call-count` probes read it, as upstream's tests do.
    #[cfg(feature = "call-count")]
    pub(crate) fn original_of(&self, key: &str) -> Option<SyncOriginal> {
        self.store.borrow().originals.as_ref()?.get(&key.to_owned()).cloned()
    }

    /// The document as sync reads it now: with `single_read`, the first
    /// read of a page reads only its target (`view`).
    fn view<'a>(
        &'a self,
        session: &'a DocumentSession,
        cancel: &'a CancelToken,
        single_read: bool,
    ) -> SessionView<'a> {
        SessionView::new(session, &self.keys, &self.store, &self.bytes, cancel, single_read)
    }

    /// An edit is about to replace the annotation `reference` names: at the
    /// first write to a key the file came with, keep the file's dictionary
    /// for a refusal. Later edits leave that original as it is. A confirmed
    /// row keeps the bytes it names instead, before they can be replaced
    /// (`beforeChange`). Server order only.
    pub(crate) fn before_change(
        &self,
        session: &DocumentSession,
        reference: &AnnotationRef,
        cancel: &CancelToken,
        prior: Option<&SessionView<'_>>,
    ) -> Result<(), EngineError> {
        if self.store.borrow().originals.is_none() || self.paused || self.pause_on_commit {
            return Ok(());
        }
        let Some(key) = SyncKeys::key_of_ref(&self.keys, session, reference)? else {
            return Ok(());
        };
        let text = encode_sync_key(&key);
        let store = self.store.borrow();
        let held = store.originals.as_ref().is_some_and(|originals| originals.contains_key(&text));
        let unanswered =
            store.state.server.as_ref().is_some_and(|server| server.unanswered.contains_key(&text));
        if held || unanswered {
            return Ok(());
        }
        let previous = store.get(&text).cloned();
        drop(store);
        if let Some(previous) = previous
            && previous.rev().is_some_and(|rev| rev.n > 0.0)
        {
            // The confirmed drawing may be replaced before it can be held
            // aside.
            if previous.data().is_some() && !previous.resources().is_empty() {
                let found = self.bytes_of(session, &[(*previous).clone()], &mut None)?;
                let mut held = self.bytes.borrow_mut();
                for (id, bytes) in found {
                    if !held.contains_key(&id) {
                        held.set(id, bytes);
                    }
                }
            }
            return Ok(());
        }
        if !self.keys.borrow().file_keys.contains(&text) {
            return Ok(());
        }
        match prior {
            Some(prior) => self.keep_file_original(session, reference, text, prior),
            None => {
                let view = self.view(session, cancel, true);
                self.keep_file_original(session, reference, text, &view)?;
                match view.take_error() {
                    Some(error) => Err(error),
                    None => Ok(()),
                }
            }
        }
    }

    /// Keep the file's dictionary of `key`, which `reference` shows, and
    /// the bytes it names.
    fn keep_file_original(
        &self,
        session: &DocumentSession,
        reference: &AnnotationRef,
        text: String,
        view: &SessionView<'_>,
    ) -> Result<(), EngineError> {
        let file = capture_file_original(session, reference, view, &text)?;
        let ids: Vec<String> = file
            .shown
            .resources
            .values()
            .filter_map(Value::as_str)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect();
        if let Some(originals) = self.store.borrow_mut().originals.as_mut() {
            originals.set(
                text,
                SyncOriginal { reference: reference.clone(), file: Some(file), removed: None },
            );
        }
        let mut held = self.bytes.borrow_mut();
        for id in ids {
            if !held.contains_key(&id)
                && let Some(bytes) = view.resources.borrow().bytes_of(&id)
            {
                held.set(id, bytes.to_vec());
            }
        }
        Ok(())
    }

    /// A delete is about to remove `members`, in the file's coordinates:
    /// server order keeps each as it is, with the original of a key the
    /// file came with, for a refusal to put back (`noteRemoving`'s
    /// originals). What the delete removed is kept for the records by the
    /// watch ([`AnnotationWriteWatch::removing`]).
    pub(crate) fn note_removing(
        &self,
        session: &DocumentSession,
        members: &[Value],
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        if self.paused || self.pause_on_commit || self.store.borrow().originals.is_none() {
            return Ok(());
        }
        let prior = self.view(session, cancel, false);
        for member in members {
            if let Some(reference) = ref_in(member) {
                self.before_change(session, &reference, cancel, Some(&prior))?;
            }
        }
        let mut originals = self.store.borrow_mut().originals.take().unwrap_or_default();
        let captured = capture_removals(session, &mut originals, members, &prior);
        self.store.borrow_mut().originals = Some(originals);
        captured?;
        if let Some(error) = prior.take_error() {
            return Err(error);
        }
        Ok(())
    }

    // --- storage

    /// Whether the document counts what storage holds of its sync
    /// (`trackingCheckpoints`).
    pub fn tracking_checkpoints(&self) -> bool {
        self.checkpoints.borrow().is_some()
    }

    /// Materialize a validated server checkpoint on the untouched opening
    /// PDF, in the host's transaction (`restore`). `checkpoint` comes
    /// without its bytes, which are `resources`. Answers whether it wrote
    /// to the PDF.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        &mut self,
        session: &DocumentSession,
        checkpoint: &Value,
        resources: Option<&SyncResources>,
        user_id: &str,
        cancel: &CancelToken,
        services: &SyncServices<'_>,
    ) -> Result<bool, EngineError> {
        self.require_submissions()?;
        let base = self.base(session)?;
        // The reader's lookups answer a bool; the first failure among them
        // fails the restore.
        let failed: RefCell<Option<EngineError>> = RefCell::new(None);
        let kept = |found: Result<bool, EngineError>| {
            found.unwrap_or_else(|error| {
                failed.borrow_mut().get_or_insert(error);
                false
            })
        };
        let has_page = |page: PageRef| {
            let page = page.object_number();
            kept(session.document().and_then(|owned| match owned.page_index(page) {
                Ok(_) => SyncKeys::read_page(&self.keys, session, page).map(|()| true),
                Err(error) if error.code == EngineErrorCode::NotFound => Ok(false),
                Err(error) => Err(error),
            }))
        };
        let came_with_file = |key: &str| kept(SyncKeys::came_with_file(&self.keys, session, key));
        let context = SyncCheckpointContext {
            scope: SyncCheckpointScope { base, user_id: user_id.to_owned() },
            has_page: &has_page,
            came_with_file: &came_with_file,
        };
        let saved = read_sync_checkpoint(checkpoint, resources, &context);
        if let Some(error) = failed.take() {
            return Err(error);
        }
        let saved = saved?;
        self.before_write(session, &WrittenPages::Pages(Vec::new()), cancel)?;
        {
            let mut held = self.bytes.borrow_mut();
            for (id, bytes) in &saved.resources {
                held.set(id.clone(), bytes.clone());
            }
        }
        let to_validate: Vec<SyncRecord> = saved
            .effective
            .iter()
            .chain(saved.server.kept_aside.values())
            .map(|row| SyncRecord::clone(row))
            .chain(saved.pending.iter().flat_map(|entry| entry.submission.change.records.clone()))
            .collect();
        if let Some(queue) = self.store.borrow_mut().submissions.as_mut() {
            queue.load(saved.pending.clone())?;
        }
        let view = self.view(session, cancel, false);
        let plan = plan_sync_checkpoint(&saved, &view)?;
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        // An edit followed by its undo can already match the opening PDF. No
        // native write will run its capture hook, but a later refusal still
        // needs the file dictionary.
        for key in saved.server.unanswered.keys() {
            let reference = {
                let keys = self.keys.borrow();
                if saved.server.kept_aside.contains_key(key) || !keys.file_keys.contains(key) {
                    continue;
                }
                keys.key_refs.get(key).cloned()
            };
            if let Some(reference) = reference {
                self.before_change(session, &reference, cancel, Some(&view))?;
            }
        }
        let (written, _) = self.carry_out(
            session,
            &plan,
            view,
            cancel,
            CarryOut { limits: None, to_validate: Some(&to_validate), new_submission: false },
            services,
        )?;
        Ok(!written.is_empty())
    }

    /// Count what storage holds from now on: only storage-backed sessions
    /// track checkpoint resources. Start between jobs
    /// (`trackCheckpoints`). `Unknown` mid-job or paused (upstream throws a
    /// plain `Error`).
    pub fn track_checkpoints(&mut self) -> Result<(), EngineError> {
        self.require_submissions()?;
        if self.state_before_job.is_some() || self.paused {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "sync: expected an idle, active session",
            ));
        }
        self.storage_bound = true;
        if self.checkpoints.get_mut().is_none() {
            let writer = self.store.borrow().track_checkpoints()?;
            *self.checkpoints.get_mut() = Some(writer);
        }
        Ok(())
    }

    /// The complete generation `generation` of `user_id`, taken between
    /// jobs (`checkpoint`). `Unknown` without a checkpoint writer or
    /// mid-job (upstream throws a plain `Error`). Only the `call-count`
    /// probes read it, as upstream's tests do.
    #[cfg(feature = "call-count")]
    pub fn checkpoint(
        &mut self,
        session: &DocumentSession,
        user_id: &str,
        generation: &str,
    ) -> Result<SyncCheckpoint, EngineError> {
        if self.checkpoints.get_mut().is_none() || self.state_before_job.is_some() {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "sync: expected an idle checkpoint writer",
            ));
        }
        let scope = SyncCheckpointScope { base: self.base(session)?, user_id: user_id.to_owned() };
        let store = self.store.borrow();
        let mut bytes_of =
            |records: &[&SyncRecord]| self.bytes_of(session, records.iter().copied(), &mut None);
        let checkpoints = self.checkpoints.borrow();
        let writer = checkpoints.as_ref().expect("checked above");
        writer.full(&scope, generation, &store, &mut bytes_of)
    }

    /// What the running job changes in storage, taken once its native
    /// commit kept it; dropped with the job if its transaction aborts.
    /// `None` for a job that changes the base, whose claim ends
    /// (`checkpointChanges`). The bytes move out to the caller, which
    /// sends them; [`Self::end_job`] reads only the rows.
    pub fn checkpoint_changes(&self) -> Option<SyncCheckpointChanges> {
        if self.pause_on_commit {
            return None;
        }
        let mut prepared = self.prepared.borrow_mut();
        let prepared = prepared.as_mut()?;
        let resources = std::mem::take(&mut prepared.resources);
        Some(SyncCheckpointChanges { resources, ..prepared.clone() })
    }

    /// Whether the running job has changes for storage
    /// (`checkpointChanges() !== null`), without taking them.
    pub fn has_checkpoint_changes(&self) -> bool {
        !self.pause_on_commit && self.prepared.borrow().is_some()
    }

    // --- the job a write runs in

    fn journal_begin(&mut self) {
        let mut keys = self.keys.borrow_mut();
        keys.ref_keys.begin();
        keys.key_refs.begin();
        drop(keys);
        self.bytes.borrow_mut().begin();
        self.store.borrow_mut().begin();
        if let Some(checkpoints) = self.checkpoints.get_mut() {
            checkpoints.begin();
        }
    }

    fn journal_keep(&mut self) {
        let mut keys = self.keys.borrow_mut();
        keys.ref_keys.keep();
        keys.key_refs.keep();
        drop(keys);
        self.bytes.borrow_mut().keep();
        self.store.borrow_mut().keep();
        if let Some(checkpoints) = self.checkpoints.get_mut() {
            checkpoints.keep();
        }
    }

    fn journal_take_back(&mut self) {
        let mut keys = self.keys.borrow_mut();
        keys.ref_keys.take_back();
        keys.key_refs.take_back();
        drop(keys);
        self.bytes.borrow_mut().take_back();
        self.store.borrow_mut().take_back();
        if let Some(checkpoints) = self.checkpoints.get_mut() {
            checkpoints.take_back();
        }
    }

    /// A write job opens its transaction: what the job changes in the table
    /// from now on is noted, for a dropped one to take back (`beginJob`).
    /// `delivery_error`: why its caller could not deliver a submission.
    pub fn begin_job(&mut self, sends_nothing: bool, delivery_error: Option<EngineError>) {
        self.delivery_error = delivery_error;
        let store = self.store.borrow();
        let state = &store.state;
        let before = state.server.clone();
        drop(store);
        self.state_before_job = Some(before);
        self.sends_nothing = sends_nothing;
        self.journal_begin();
        self.begin_write();
    }

    /// Whether the server decides the order of the records.
    pub fn is_server_ordered(&self) -> bool {
        self.order == SyncOrdering::Server
    }

    /// Whether a server submission waits for its answer (`hasPending`).
    pub fn has_pending(&self) -> bool {
        self.store.borrow().submissions.as_ref().is_some_and(|queue| queue.len() > 0)
    }

    /// A change of base would discard the server's outstanding answers
    /// (`assertNoPending`).
    pub fn assert_no_pending(&self) -> Result<(), EngineError> {
        if self.has_pending() {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                "sync: settle pending edits before changing the file",
            )
            .with_details(serde_json::json!({ "reason": "pending-submissions" })));
        }
        Ok(())
    }

    /// Mark a structural write while it can still roll back
    /// (`requireNewBase`).
    pub fn require_new_base(&mut self) -> Result<(), EngineError> {
        self.assert_no_pending()?;
        self.pause_on_commit = true;
        self.pending = None;
        self.set_collecting();
        Ok(())
    }

    /// The job's transaction ended: kept, or dropped, which puts the table
    /// back as the job found it (`endJob`).
    pub fn end_job(&mut self, kept: bool) {
        if self.pause_on_commit && kept {
            // Keep ref and key lookups for local edits and undo. Never
            // replay a waiting annotation or its bytes into a different page
            // or a redaction.
            self.paused = true;
            *self.checkpoints.get_mut() = None;
            *self.store.borrow_mut() = SyncRecordStore::new(self.order);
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
        if let Some(prepared) = self.prepared.get_mut().take()
            && kept
            && let Some(checkpoints) = self.checkpoints.get_mut()
        {
            checkpoints.committed(&prepared);
        }
        let before = self.state_before_job.take();
        self.sends_nothing = false;
        self.delivery_error = None;
        self.pending = None;
        match before {
            Some(server) if !kept => {
                self.journal_take_back();
                self.store.borrow_mut().state.server = server;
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
            self.require_new_base()?;
        }
        if !events.iter().any(|event| type_of(event).is_some_and(|t| t.starts_with("annotations.")))
        {
            return Ok(());
        }
        if self.order == SyncOrdering::Server && self.pause_on_commit {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                "sync: separate annotation edits from page changes",
            )
            .with_details(serde_json::json!({ "reason": "mixed-base-change" })));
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
        // The base a server submission names, read before the view borrows
        // the tracker.
        let queued = self.store.borrow().submissions.is_some();
        let server_base = if queued { Some(self.base(session)?) } else { None };
        let view = self.view(session, cancel, false);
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
        let mut submission_id = None;
        if let Some(base) = server_base.filter(|_| !change.records.is_empty()) {
            // Only the worker knows whether a batch or undo actually produced
            // a submission.
            if let Some(error) = &self.delivery_error {
                return Err(error.clone());
            }
            let mut resources = self.bytes_seen_by(session, &change.records, &view)?;
            {
                // One copy, which the submission and the tracker each hold.
                let mut held = self.bytes.borrow_mut();
                for (id, bytes) in resources.iter_mut() {
                    match held.get(id) {
                        Some(kept) => *bytes = kept.clone(),
                        None => held.set(id.clone(), bytes.clone()),
                    }
                }
            }
            let mut store = self.store.borrow_mut();
            let queue = store.submissions.as_mut().expect("a server-ordered store");
            submission_id =
                Some(queue.add(op_id, base, &change.records, resources, services.ids)?);
        }
        let store = self.store.borrow();
        let plan = plan_local_change(SyncLocalChangeInput {
            state: &store.state,
            change: &change,
            // Client order keeps the operation id, which enters no index.
            submission_id: if queued { submission_id.as_deref() } else { Some(op_id) },
            document: &view,
            limits: None,
        });
        drop(store);
        let plan = plan?;
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        let carry = CarryOut { new_submission: submission_id.is_some(), ..CarryOut::default() };
        let (settled, mut collected) =
            self.carry_out(session, &plan, view, cancel, carry, services)?;
        if queued {
            if submission_id.is_some() || !settled.is_empty() {
                self.pending = Some(SyncLocalWrite {
                    op_id: op_id.to_owned(),
                    enqueued: submission_id.is_some(),
                    base: None,
                    records: Vec::new(),
                    resources: IndexMap::new(),
                    settled,
                });
            }
            return Ok(());
        }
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
            enqueued: false,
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
        let queued = self.store.borrow().submissions.is_some();
        if queued {
            if author.is_some() {
                return Err(EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    "sync: server rows must be authoritative",
                ));
            }
            // Broadcasts are self-contained even when this device holds a
            // matching pending resource.
            let base = self.base(session)?;
            let input = serde_json::json!({
                "base": base_value(&base),
                "records": records.iter().map(|record| record.as_value().clone()).collect::<Vec<_>>(),
            });
            assert_sync_input(&input, Some(resources), SyncInputCheck::Manifest)?;
        }
        self.receive_resources(resources, author.is_some() || queued, cancel)?;
        // A single update needs only its target. Deletes also look for
        // linked annotations.
        let single = records.len() == 1 && records[0].data().is_some();
        let view = self.view(session, cancel, single);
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
        let (written, _) = self.carry_out(
            session,
            &plan,
            view,
            cancel,
            CarryOut { limits, to_validate: None, new_submission: false },
            services,
        )?;
        Ok(SyncApplied { result: plan.result, written })
    }

    /// The submissions of a server-ordered document (`requireSubmissions`).
    fn require_submissions(&self) -> Result<(), EngineError> {
        if self.store.borrow().submissions.is_none() {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "sync: this document uses client ordering",
            ));
        }
        Ok(())
    }

    /// A copy of every unanswered submission, in commit order
    /// (`pendingSubmissions`).
    pub fn pending_submissions(
        &self,
        cancel: &CancelToken,
    ) -> Result<Vec<SyncSubmission>, EngineError> {
        cancel.check()?;
        self.require_submissions()?;
        let store = self.store.borrow();
        Ok(store.submissions.as_ref().map(SyncSubmissions::pending).unwrap_or_default())
    }

    /// Records of another file name other annotations: none is applied. A
    /// copy opened with another saved layer, or with none, is another file
    /// (`checkBase`).
    pub fn check_base(
        &mut self,
        session: &DocumentSession,
        expected: &SyncBase,
    ) -> Result<(), EngineError> {
        let actual = self.base(session)?;
        if actual != *expected {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                "sync: the records belong to another version of the file",
            )
            .with_details(serde_json::json!({
                "reason": "other-version",
                "expected": base_value(expected),
                "actual": base_value(&actual),
            })));
        }
        Ok(())
    }

    /// A server's answer to one submission, as a request carries it:
    /// `answer` without its bytes, which are `resources` (`answer`). A
    /// broadcast never settles a submission; only an answer for this exact
    /// base and id can. One for no waiting submission is ignored.
    pub fn answer(
        &mut self,
        session: &DocumentSession,
        answer: &Value,
        resources: SyncResources,
        cancel: &CancelToken,
        services: &SyncServices<'_>,
    ) -> Result<SyncAnswered, EngineError> {
        cancel.check()?;
        self.require_submissions()?;
        let submission_id = answer.get("submissionId").and_then(Value::as_str).unwrap_or_default();
        let change = self
            .store
            .borrow()
            .submissions
            .as_ref()
            .and_then(|queue| queue.get(submission_id).cloned());
        let answer = sync_answer_of(
            answer,
            resources,
            &DEFAULT_BUNDLE_LIMITS,
            change.as_ref().map(|change| &change.resources),
        )?;
        self.check_base(session, &answer.base)?;
        let Some(change) = change else {
            return Ok(SyncAnswered { status: SyncAnswerStatus::Ignored, written: Vec::new() });
        };
        let keys: Vec<SyncKey> =
            change.records.iter().filter_map(|record| record.key().cloned()).collect();
        let view = self.view(session, cancel, change.records.len() == 1);
        let store = self.store.borrow();
        let plan = plan_sync_answer(SyncAnswerInput {
            state: &store.state,
            submission_id: &answer.submission_id,
            keys: &keys,
            answer: answer.rows(),
            document: &view,
            limits: None,
        });
        drop(store);
        let plan = plan?;
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        self.receive_resources(&answer.resources, true, cancel)?;
        // An answer can leave out bytes its submission sent: the submission
        // holds them until it is answered (upstream retains them in the
        // tracker's bytes).
        self.receive_resources(&change.resources, false, cancel)?;
        if let Some(queue) = self.store.borrow_mut().submissions.as_mut() {
            queue.remove(&answer.submission_id);
        }
        // A row held behind another edit must be writable when that later
        // edit settles.
        let (written, _) = self.carry_out(
            session,
            &plan,
            view,
            cancel,
            CarryOut { limits: None, to_validate: Some(&answer.records), new_submission: false },
            services,
        )?;
        Ok(SyncAnswered { status: SyncAnswerStatus::Settled, written })
    }

    /// Everything that differs from the file as opened: a record for each
    /// key written since it opened, shown, waiting or deleted, and the bytes
    /// they name (`snapshot`).
    pub fn snapshot(
        &self,
        session: &DocumentSession,
        cancel: &CancelToken,
    ) -> Result<Snapshot, EngineError> {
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
        options: CarryOut<'_>,
        services: &SyncServices<'_>,
    ) -> Result<(Vec<SyncWritten>, Option<ResourceCollector>), EngineError> {
        let CarryOut { limits, to_validate, new_submission } = options;
        // What waits, and what a server row kept aside, by default.
        let held: Vec<SyncRecord>;
        let to_validate = match to_validate {
            Some(records) => records,
            None if plan.result.kept_aside.is_empty() => &plan.result.waiting,
            None => {
                held = plan.result.waiting.iter().chain(&plan.result.kept_aside).cloned().collect();
                &held
            }
        };
        let mut written = Vec::new();
        if !plan.writes.is_empty() || !to_validate.is_empty() {
            let sync_session = self.sync_session.clone();
            // Each lookup borrows the tables for itself: a write can keep an
            // original or bytes as it runs.
            let session_of = |key: &str| -> String {
                let record = match plan.accepted.get(key) {
                    Some(accepted) => accepted.clone(),
                    None => self.store.borrow().get(key).cloned(),
                };
                // `||`: an empty session falls back to this one's.
                record
                    .and_then(|record| record.rev().map(|rev| rev.session.clone()))
                    .filter(|session| !session.is_empty())
                    .unwrap_or_else(|| sync_session.clone())
            };
            let bytes_of = |id: &str| -> Option<Vec<u8>> {
                let held = self.bytes.borrow().get(&id.to_owned()).cloned();
                held.or_else(|| view.resources.borrow().bytes_of(id).map(<[u8]>::to_vec))
            };
            let changing = |reference: &AnnotationRef| -> Result<(), EngineError> {
                self.before_change(session, reference, cancel, None)
            };
            let removing = |members: &[Value]| -> Result<(), EngineError> {
                self.note_removing(session, members, cancel)
            };
            // A recreated object has no native capture to put it back in the
            // page stack (`placeCreated`).
            let recreated: RefCell<IndexMap<String, AnnotationRef>> = RefCell::default();
            let place_created = |key: &str, reference: &AnnotationRef| {
                if self.checkpoints.borrow().is_none() || self.keys.borrow().file_keys.contains(key)
                {
                    return;
                }
                let store = self.store.borrow();
                let state = &store.state;
                let unanswered =
                    state.server.as_ref().is_some_and(|server| server.unanswered.contains_key(key));
                let linked = || {
                    state.waiting.get(key).and_then(|waiting| waiting.data()).is_some_and(|data| {
                        let recreated = recreated.borrow();
                        sync_links_of(data).iter().any(|link| recreated.contains_key(link))
                    })
                };
                if unanswered || linked() {
                    recreated.borrow_mut().insert(key.to_owned(), reference.clone());
                }
            };
            written = write_sync_plan(WritePlanInput {
                session,
                keys: &self.keys,
                store: &self.store,
                view: &view,
                writes: &plan.writes,
                to_validate,
                session_of: &session_of,
                bytes_of: &bytes_of,
                changing: &changing,
                removing: &removing,
                place_created: &place_created,
                services: WriteServices {
                    fonts: services.fonts,
                    clock: services.clock,
                    ids: services.ids,
                    watch: Some(&self.watch),
                },
                cancel,
            })?;
            let recreated = recreated.into_inner();
            if !recreated.is_empty() {
                self.place_recreated(session, &recreated, plan)?;
            }
        }
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        self.take_removed();
        self.store.borrow_mut().commit(plan);
        self.retain_resources(&view, limits.unwrap_or(DEFAULT_BUNDLE_LIMITS), new_submission)?;
        if let Some(error) = view.take_error() {
            return Err(error);
        }
        if let Some(checkpoints) = self.checkpoints.borrow_mut().as_mut() {
            let before = self.state_before_job.as_ref().and_then(Option::as_ref);
            let store = self.store.borrow();
            let mut bytes_of = |records: &[&SyncRecord]| {
                self.bytes_of(session, records.iter().copied(), &mut None)
            };
            *self.prepared.borrow_mut() = checkpoints.changes(before, &store, &mut bytes_of)?;
        }
        let collected = view.resources.into_inner();
        Ok((written, Some(collected)))
    }

    /// After a restart a refused delete can bring back a whole thread
    /// without native captures. A child stored early appears when its last
    /// link does. Ties keep creation order, with the parent before its
    /// replies (`placeRecreated`).
    fn place_recreated(
        &self,
        session: &DocumentSession,
        created: &IndexMap<String, AnnotationRef>,
        plan: &SyncPlan,
    ) -> Result<(), EngineError> {
        let Some(mut positions) = self.checkpoints.borrow().as_ref().map(|c| c.positions()) else {
            return Ok(());
        };
        // By page object number: each recreated ref and where it goes.
        let mut pages: IndexMap<u32, Vec<(AnnotationRef, usize)>> = IndexMap::new();
        for (key, reference) in created {
            let row = match plan.accepted.get(key) {
                Some(accepted) => accepted.clone(),
                None => self.store.borrow().get(key).cloned(),
            };
            let Some(data) = row.as_ref().and_then(|row| row.data()) else { continue };
            if !self.keys.borrow().key_refs.contains_key(key) {
                continue;
            }
            // `positions.get(link) ?? -1`: a link with no place moves nothing.
            let mut at = positions.get(key).copied().unwrap_or(positions.len());
            for link in sync_links_of(data) {
                if let Some(&linked) = positions.get(&link) {
                    at = at.max(linked);
                }
            }
            positions.insert(key.clone(), at);
            pages.entry(reference.page().get()).or_default().push((reference.clone(), at));
        }
        let owned = session.document()?;
        let document = owned.document();
        for group in pages.values_mut() {
            group.sort_by_key(|(_, at)| *at);
            let page = group[0].0.page();
            let page_index = owned.page_index(page)?;
            let mut stack = read_page_stack(document, page_index, page)?;
            let mut next = 0;
            // The next stored row can itself be an early reply. Find the
            // first successor in the actual page stack, and move adjacent
            // rows together.
            for before in family_order(&stack, AnnotationFamily::Annotations) {
                let Some(key) = SyncKeys::key_of_ref(&self.keys, session, &before)? else {
                    continue;
                };
                let text = encode_sync_key(&key);
                if created.contains_key(&text) || self.keys.borrow().file_keys.contains(&text) {
                    continue;
                }
                let Some(&at) = positions.get(&text) else { continue };
                let start = next;
                while next < group.len() && group[next].1 < at {
                    next += 1;
                }
                if start == next {
                    continue;
                }
                let refs: Vec<AnnotationRef> =
                    group[start..next].iter().map(|(reference, _)| reference.clone()).collect();
                let planned = plan_reorder(
                    stack,
                    AnnotationFamily::Annotations,
                    &refs,
                    &ListPosition::Before { before },
                )?;
                apply_reorder(document, &planned)?;
                stack = read_page_stack(document, page_index, page)?;
                if next == group.len() {
                    break;
                }
            }
            // There is no successor for a deletion at the top. A reversed
            // batch can still have created the last two objects in the wrong
            // order.
            if next < group.len() {
                let refs: Vec<AnnotationRef> =
                    group[next..].iter().map(|(reference, _)| reference.clone()).collect();
                let order = family_order(&stack, AnnotationFamily::Annotations);
                let tail = &order[order.len().saturating_sub(refs.len())..];
                let in_place = tail.len() == refs.len()
                    && refs
                        .iter()
                        .zip(tail)
                        .all(|(reference, shown)| reference.key() == shown.key());
                if !in_place {
                    let planned = plan_reorder(
                        stack,
                        AnnotationFamily::Annotations,
                        &refs,
                        &ListPosition::End(End::End),
                    )?;
                    apply_reorder(document, &planned)?;
                }
            }
        }
        Ok(())
    }

    /// Bytes sent beside records, each kept unless bytes are held under its
    /// id already: a duplicate or superseded change cannot replace them
    /// (`receiveResources`). With `check`, each must hash to its id.
    fn receive_resources(
        &self,
        resources: &SyncResources,
        check: bool,
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        for (id, bytes) in resources {
            if check {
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
        Ok(())
    }

    /// [`Self::bytes_of`] with what `view` read so far (`bytesOf(records,
    /// view, 'retain')`).
    fn bytes_seen_by(
        &self,
        session: &DocumentSession,
        records: &[SyncRecord],
        view: &SessionView<'_>,
    ) -> Result<IndexMap<String, Vec<u8>>, EngineError> {
        let seen =
            std::mem::replace(&mut *view.resources.borrow_mut(), ResourceCollector::unlimited());
        let mut collector = Some(seen);
        let found = self.bytes_of(session, records, &mut collector);
        if let Some(seen) = collector {
            *view.resources.borrow_mut() = seen;
        }
        found
    }

    /// The bytes `records` name, each once, from the document or from what
    /// was kept (`bytesOf`).
    fn bytes_of<'r>(
        &self,
        session: &DocumentSession,
        records: impl IntoIterator<Item = &'r SyncRecord>,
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

    /// The PDF owns visible bytes. Everything else names its buffers here
    /// once by id: what waits, what a server row kept aside, what the
    /// submissions and the originals a refusal needs (`retainResources`).
    /// Each writer's waiting allowance counts these buffers through the
    /// view's `resource_bytes_of` (`sync::waiting`); only a buffer's own
    /// size is checked here, and the pending budget when the plan comes
    /// with a new submission.
    fn retain_resources(
        &self,
        view: &SessionView<'_>,
        limits: BundleLimits,
        new_submission: bool,
    ) -> Result<(), EngineError> {
        let mut store = self.store.borrow_mut();
        let mut needed: indexmap::IndexSet<String> = store.waiting_resources().cloned().collect();
        if let Some(server) = &store.state.server {
            for record in server.kept_aside.values() {
                for id in record.resources().values().filter_map(Value::as_str) {
                    if !id.is_empty() {
                        needed.insert(id.to_owned());
                    }
                }
            }
        }
        // A confirmed row may share a buffer with a pending edit. Keep one
        // copy, and charge the queue once only while that edit still needs
        // it.
        let mut pending: Option<indexmap::IndexSet<String>> =
            new_submission.then(indexmap::IndexSet::new);
        let mut pending_bytes = 0u64;
        if store.submissions.is_some() {
            let queued = match (&store.submissions, pending.as_mut()) {
                (Some(queue), Some(pending)) => queue.retain(pending),
                (Some(queue), None) => queue.retain(&mut needed),
                (None, _) => 0,
            };
            pending_bytes =
                queued + self.retain_originals(&mut store, &mut needed, pending.as_mut());
            if let Some(pending) = &pending {
                needed.extend(pending.iter().cloned());
            }
        }
        drop(store);
        let kind = BundleKind::Annotation;
        let mut held = self.bytes.borrow_mut();
        for id in &needed {
            let bytes = held
                .get(id)
                .cloned()
                .or_else(|| view.resources.borrow().bytes_of(id).map(<[u8]>::to_vec))
                .ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("sync: missing retained resource {id}"),
                    )
                })?;
            assert_within_limit(kind, &limits, Limit::ResourceBytes, bytes.len() as u64)?;
            if pending.as_ref().is_some_and(|pending| pending.contains(id)) {
                pending_bytes += bytes.len() as u64;
            }
            if !held.contains_key(id) {
                held.set(id.clone(), bytes);
            }
        }
        // Only a new submission needs room. A correction can itself hide a
        // pending child.
        if pending.is_some() && pending_bytes > limits.bundle_bytes {
            return Err(pending_full("bundleBytes", limits.bundle_bytes, pending_bytes));
        }
        let unnamed: Vec<String> =
            held.keys().filter(|id| !needed.contains(*id)).cloned().collect();
        for id in unnamed {
            held.delete(&id);
        }
        Ok(())
    }

    /// Drop each original no refusal can need any more, and name the bytes
    /// of the rest. Answers what the originals of unanswered edits take in
    /// the pending budget, charged to `pending` when there is one
    /// (`retainOriginals`). One order shared by several deletes counts
    /// once.
    fn retain_originals(
        &self,
        store: &mut SyncRecordStore,
        needed: &mut indexmap::IndexSet<String>,
        mut pending: Option<&mut indexmap::IndexSet<String>>,
    ) -> u64 {
        let SyncRecordStore { state, originals, .. } = store;
        let (Some(originals), Some(server)) = (originals.as_mut(), state.server.as_ref()) else {
            return 0;
        };
        let mut positions: Vec<Rc<IndexMap<String, usize>>> = Vec::new();
        let mut retained = 0u64;
        let keys: Vec<String> = originals.keys().cloned().collect();
        for key in keys {
            let Some(original) = originals.get(&key).cloned() else { continue };
            let unanswered = server.unanswered.contains_key(&key);
            if !unanswered && !state.waiting.contains_key(&key) {
                originals.delete(&key);
                continue;
            }
            let charged = unanswered && pending.is_some();
            if let Some(file) = &original.file {
                if charged {
                    retained += file.dictionary.len() as u64 + file.manifest_bytes;
                }
                let named: &mut indexmap::IndexSet<String> = match pending.as_deref_mut() {
                    Some(pending) if charged => pending,
                    _ => needed,
                };
                for id in file.shown.resources.values().filter_map(Value::as_str) {
                    if !id.is_empty() {
                        named.insert(id.to_owned());
                    }
                }
            }
            if let Some(removed) = &original.removed {
                if self.keys.borrow().key_refs.contains_key(&key) {
                    match &original.file {
                        Some(file) => originals.set(
                            key,
                            SyncOriginal {
                                reference: original.reference.clone(),
                                file: Some(file.clone()),
                                removed: None,
                            },
                        ),
                        None => {
                            originals.delete(&key);
                        }
                    }
                } else if charged {
                    retained += removed.capture.len() as u64;
                    if !positions.iter().any(|known| Rc::ptr_eq(known, &removed.positions)) {
                        positions.push(removed.positions.clone());
                    }
                }
            }
        }
        for order in positions {
            let entries: Vec<Value> =
                order.iter().map(|(key, at)| serde_json::json!([key, at])).collect();
            retained +=
                crate::features::transfer::limits::manifest_bytes_of(&Value::Array(entries));
        }
        retained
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
