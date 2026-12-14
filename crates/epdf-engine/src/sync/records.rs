//! The records a local change sends (`core/src/sync/records.ts`): one per
//! annotation it wrote, each fact in exactly one record, so applying
//! records in any order ends the same.
//!
//! Events and annotations are the JSON the engine publishes: an event is
//! `{ type, ... }`, an annotation is a read's object with its `ref`.

use indexmap::IndexMap;
use serde_json::{Map, Value};

use super::key::encode_sync_key;
use super::owner::sync_owner_of;
use super::revision::next_sync_revision;
use super::state::{SyncShown, SyncState, highest_seen_of};
use super::types::{SyncAnnotation, SyncKey, SyncOwner, SyncRecord, SyncResourceRoles};
use crate::identity::AnnotationRef;

/// An annotation as a read returns it, with its `ref` and its links by ref.
pub(crate) type Annotation = Map<String, Value>;

/// What a local change's keys are worked out from (`KeyContext`).
pub(crate) trait SyncKeyContext {
    /// The key an annotation has, or had when it was last in the document;
    /// `None` for one the change made, or a widget.
    fn key_of(&self, reference: &AnnotationRef) -> Option<SyncKey>;
    /// Whether the engine minted the `/NM` of an annotation the change
    /// made; `false` when the caller passed one. A minted `/NM` is its key's
    /// name too.
    fn engine_minted_name(&self, reference: &AnnotationRef, name: &str) -> bool;
    /// A new key name, as the engine mints a `/NM`: no other key has it, and
    /// with a name prefix it is under the prefix.
    fn mint_name(&self) -> String;
}

/// The document around one local change, as the records of the change need
/// it (`SyncLocalContext`).
pub(crate) trait SyncLocalContext: SyncKeyContext {
    /// The session that made the change; its records carry it.
    fn session(&self) -> String;
    /// An annotation as the document holds it after the change; one that is
    /// gone, as it was when it was last in the document.
    fn annotation_of(&self, reference: &AnnotationRef) -> Option<Annotation>;
    /// The note whose open flag a new popup changed. Linking alone needs no
    /// note record.
    fn note_changed_by_popup(&self, _popup: &AnnotationRef) -> Option<AnnotationRef> {
        None
    }
    /// The ids of the bytes beside an annotation: a stamp's drawing, an
    /// attached file.
    fn resources_of(&self, annotation: &Annotation) -> SyncResourceRoles;
}

/// The key an annotation has after a change; `None` when the change removed
/// it (`SyncKeyAssignment`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyncKeyAssignment {
    pub reference: AnnotationRef,
    pub key: Option<SyncKey>,
}

/// An annotation removed with its parent, as it stands, under its key.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyncRemoved {
    pub key: SyncKey,
    pub data: SyncAnnotation,
    pub resources: SyncResourceRoles,
}

/// What a local change means for sync (`SyncLocalChange`).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct SyncLocalChange {
    /// One record per key the change wrote, with its last state in the
    /// change.
    pub records: Vec<SyncRecord>,
    /// The keys the change gave or took: an annotation made, brought back or
    /// removed.
    pub keys: Vec<SyncKeyAssignment>,
    /// The annotations removed with their parent. A child written in this
    /// change also has its own record, which takes precedence.
    pub removed: Vec<SyncRemoved>,
    /// The annotations an undo brought back with the one it named: no
    /// record of their own.
    pub restored: Vec<SyncKey>,
    /// What the annotations a delete named linked to: where it deleted a
    /// popup, another popup that waits for that place may now show.
    pub unlinked: Vec<SyncKey>,
}

/// The records of one local change, from its events (`recordsOf`). Each
/// annotation made, changed or deleted is one record, its whole state, under
/// its key; a made annotation gets a key the engine mints; a key never
/// changes; a delete is a record for the annotation it names only, with
/// whose annotation it was; an undo of a delete is a record for the
/// annotation it names; a popup that wrote its note's open flag sends the
/// note's record too; widgets, stacking order and whole-document changes
/// send nothing. Each record's revision is one more than the highest `n` the
/// device has seen for its key.
pub(crate) fn records_of(
    events: &[Value],
    state: &SyncState,
    context: &dyn SyncLocalContext,
) -> SyncLocalChange {
    let annotation_of = |reference: &AnnotationRef| context.annotation_of(reference);
    let note_changed = |popup: &AnnotationRef| context.note_changed_by_popup(popup);
    let written = local_writes_of(events, context, Some(&annotation_of), Some(&note_changed));
    let key_of = |reference: &AnnotationRef| written.key_of(reference, context);
    let shown_of = |annotation: &Annotation| SyncShown {
        data: sync_annotation_of(annotation, &key_of, &annotation_of),
        resources: context.resources_of(annotation),
    };
    let session = context.session();
    let records = written
        .latest
        .iter()
        .map(|(text, write)| {
            let rev = next_sync_revision(highest_seen_of(state, text), &session);
            match &write.annotation {
                None => SyncRecord::deleted(&write.key, &rev, write.owner.as_ref(), Map::new()),
                Some(annotation) => {
                    let shown = shown_of(annotation);
                    SyncRecord::new(&write.key, &rev, Some(shown.data), shown.resources)
                }
            }
        })
        .collect();
    let removed = written
        .removed
        .values()
        .map(|(key, annotation)| {
            let shown = shown_of(annotation);
            SyncRemoved { key: key.clone(), data: shown.data, resources: shown.resources }
        })
        .collect();
    SyncLocalChange {
        records,
        keys: written.keys(),
        removed,
        restored: written.restored.values().cloned().collect(),
        unlinked: written.unlinked.values().cloned().collect(),
    }
}

/// A key's last write in a change: the annotation as the change left it, or
/// `None` for a delete, with whose annotation it was.
struct LatestWrite {
    key: SyncKey,
    annotation: Option<Annotation>,
    owner: Option<SyncOwner>,
}

/// What a local change wrote, by key, before any record is made of it
/// (`SyncLocalWrites`).
struct SyncLocalWrites {
    latest: IndexMap<String, LatestWrite>,
    /// By ref string, the keys the change gave; a removed annotation keeps
    /// its key for the links of what waits for it.
    assigned: IndexMap<String, (AnnotationRef, SyncKey)>,
    gone: IndexMap<String, AnnotationRef>,
    removed: IndexMap<String, (SyncKey, Annotation)>,
    restored: IndexMap<String, SyncKey>,
    unlinked: IndexMap<String, SyncKey>,
}

impl SyncLocalWrites {
    /// The key an annotation has after the change, or had when it was last
    /// in the document.
    fn key_of(&self, reference: &AnnotationRef, context: &dyn SyncKeyContext) -> Option<SyncKey> {
        match self.assigned.get(&reference.key()) {
            Some((_, key)) => Some(key.clone()),
            None => context.key_of(reference),
        }
    }

    fn keys(&self) -> Vec<SyncKeyAssignment> {
        // Remember even a new child's key before releasing its ref, so undo
        // can bring the child back under the same key.
        self.assigned
            .values()
            .map(|(reference, key)| SyncKeyAssignment {
                reference: reference.clone(),
                key: Some(key.clone()),
            })
            .chain(
                self.gone
                    .values()
                    .map(|reference| SyncKeyAssignment { reference: reference.clone(), key: None }),
            )
            .collect()
    }
}

/// After a base change only ref and key lookups survive; the events supply
/// all the data they need (`localKeyAssignmentsOf`).
// The engine's sync feature calls it (CU-C6); upstream has no test of it.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn local_key_assignments_of(
    events: &[Value],
    context: &dyn SyncKeyContext,
) -> Vec<SyncKeyAssignment> {
    local_writes_of(events, context, None, None).keys()
}

type AnnotationOf<'a> = &'a dyn Fn(&AnnotationRef) -> Option<Annotation>;
type NoteChangedBy<'a> = &'a dyn Fn(&AnnotationRef) -> Option<AnnotationRef>;

fn ref_of(value: Option<&Value>) -> Option<AnnotationRef> {
    value.and_then(|value| serde_json::from_value(value.clone()).ok())
}

fn subtype_of(annotation: &Annotation) -> Option<&str> {
    annotation.get("subtype").and_then(Value::as_str)
}

/// Whether an annotation of this kind travels in sync: widgets travel with
/// their field.
fn is_synced(annotation: &Annotation) -> bool {
    !matches!(subtype_of(annotation), Some("widget") | Some("unsupported"))
}

/// Use the same key rules for local edits whether or not the document can
/// exchange records (`localWritesOf`).
fn local_writes_of(
    events: &[Value],
    context: &dyn SyncKeyContext,
    annotation_of: Option<AnnotationOf<'_>>,
    note_changed_by_popup: Option<NoteChangedBy<'_>>,
) -> SyncLocalWrites {
    let mut writes = SyncLocalWrites {
        latest: IndexMap::new(),
        assigned: IndexMap::new(),
        gone: IndexMap::new(),
        removed: IndexMap::new(),
        restored: IndexMap::new(),
        unlinked: IndexMap::new(),
    };
    fn assign(writes: &mut SyncLocalWrites, reference: &AnnotationRef, key: SyncKey) {
        writes.assigned.insert(reference.key(), (reference.clone(), key));
        writes.gone.shift_remove(&reference.key());
    }
    fn write(
        writes: &mut SyncLocalWrites,
        key: SyncKey,
        annotation: Option<Annotation>,
        owner: Option<SyncOwner>,
    ) {
        let text = encode_sync_key(&key);
        writes.latest.shift_remove(&text);
        writes.latest.insert(text, LatestWrite { key, annotation, owner });
    }
    // A popup's shared open flag travels on the note. Undoing a move can
    // change the note the popup just left.
    let write_note = |writes: &mut SyncLocalWrites, reference: &AnnotationRef| {
        let Some(note) = annotation_of.and_then(|of| of(reference)) else { return };
        if subtype_of(&note) != Some("text") {
            return;
        }
        if let Some(key) = writes.key_of(reference, context) {
            write(writes, key, Some(note), None);
        }
    };

    for event in events {
        match event.get("type").and_then(Value::as_str) {
            Some("annotations.created") => {
                let Some(annotation) = event.get("annotation").and_then(Value::as_object) else {
                    continue;
                };
                let Some(reference) = ref_of(annotation.get("ref")) else { continue };
                if !is_synced(annotation) {
                    continue;
                }
                let nm = annotation.get("nm").and_then(Value::as_str);
                let name = match nm {
                    Some(nm) if context.engine_minted_name(&reference, nm) => nm.to_owned(),
                    _ => context.mint_name(),
                };
                let key =
                    SyncKey::Named { page: crate::identity::PageRef::new(reference.page()), name };
                assign(&mut writes, &reference, key.clone());
                if annotation_of.is_none() {
                    continue;
                }
                write(&mut writes, key, Some(annotation.clone()), None);
                if subtype_of(annotation) == Some("popup")
                    && let Some(note) = note_changed_by_popup.and_then(|of| of(&reference))
                {
                    write_note(&mut writes, &note);
                }
            }
            Some("annotations.updated") => {
                if annotation_of.is_none() {
                    continue;
                }
                let Some(annotation) = event.get("annotation").and_then(Value::as_object) else {
                    continue;
                };
                let Some(reference) = ref_of(annotation.get("ref")) else { continue };
                let current =
                    if is_synced(annotation) { writes.key_of(&reference, context) } else { None };
                let Some(current) = current else { continue };
                write(&mut writes, current, Some(annotation.clone()), None);
                if subtype_of(annotation) == Some("popup") {
                    let changed = event
                        .pointer("/meta/changedRefs")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    for changed in changed {
                        let Some(changed) = ref_of(Some(&changed)) else { continue };
                        if changed.key() == reference.key() {
                            continue;
                        }
                        write_note(&mut writes, &changed);
                    }
                }
            }
            Some("annotations.deleted") => {
                let refs: Vec<AnnotationRef> = event
                    .get("deleted")
                    .and_then(Value::as_array)
                    .map(|refs| refs.iter().filter_map(|r| ref_of(Some(r))).collect())
                    .unwrap_or_default();
                let Some((named, members)) = refs.split_first() else { continue };
                let Some(key) = writes.key_of(named, context) else { continue };
                writes.gone.insert(named.key(), named.clone());
                for member in members {
                    writes.gone.insert(member.key(), member.clone());
                }
                let Some(annotation_of) = annotation_of else { continue };
                let deleted = annotation_of(named);
                write(&mut writes, key, None, deleted.as_ref().map(sync_owner_of));
                let links = deleted
                    .as_ref()
                    .map(|deleted| links_of(deleted, |r| writes.key_of(r, context)))
                    .unwrap_or_default();
                for link in links {
                    writes.unlinked.insert(encode_sync_key(&link), link);
                }
                for member in members {
                    let (Some(member_key), Some(data)) =
                        (writes.key_of(member, context), annotation_of(member))
                    else {
                        continue;
                    };
                    let text = encode_sync_key(&member_key);
                    writes.removed.insert(text.clone(), (member_key, data));
                    writes.restored.shift_remove(&text);
                }
            }
            Some("annotations.restored") => {
                let annotations: Vec<Annotation> = event
                    .get("annotations")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().filter_map(|a| a.as_object().cloned()).collect())
                    .unwrap_or_default();
                let Some((named, members)) = annotations.split_first() else { continue };
                let Some(named_ref) = ref_of(named.get("ref")) else { continue };
                let key = if is_synced(named) { writes.key_of(&named_ref, context) } else { None };
                let Some(key) = key else { continue };
                if annotation_of.is_some() {
                    write(&mut writes, key.clone(), Some(named.clone()), None);
                }
                assign(&mut writes, &named_ref, key);
                for member in members {
                    let Some(member_ref) = ref_of(member.get("ref")) else { continue };
                    let Some(member_key) = writes.key_of(&member_ref, context) else { continue };
                    assign(&mut writes, &member_ref, member_key.clone());
                    if annotation_of.is_none() {
                        continue;
                    }
                    let text = encode_sync_key(&member_key);
                    writes.restored.insert(text.clone(), member_key);
                    writes.removed.shift_remove(&text);
                }
            }
            _ => {}
        }
    }
    writes
}

/// The keys of what `annotation` links to: what it replies to, and the
/// annotation a popup shows (`linksOf`).
fn links_of(
    annotation: &Annotation,
    key_of: impl Fn(&AnnotationRef) -> Option<SyncKey>,
) -> Vec<SyncKey> {
    let reply_to = ref_of(annotation.get("reply").and_then(|reply| reply.get("to")));
    let parent = if subtype_of(annotation) == Some("popup") {
        ref_of(annotation.get("parent"))
    } else {
        None
    };
    [reply_to, parent].into_iter().flatten().filter_map(|reference| key_of(&reference)).collect()
}

/// `annotation` as a record carries it: without its ref, its links by key,
/// and without the facts another record carries: a note's `popup`, and the
/// open flag of a note's popup (`syncAnnotationOf`).
///
/// The fields keep their order, with `reply` moved last, as upstream's
/// `{ ...rest, reply }` puts it.
pub(crate) fn sync_annotation_of(
    annotation: &Annotation,
    key_of: &dyn Fn(&AnnotationRef) -> Option<SyncKey>,
    annotation_of: &dyn Fn(&AnnotationRef) -> Option<Annotation>,
) -> SyncAnnotation {
    let mut data = annotation.clone();
    data.shift_remove("ref");
    data.shift_remove("popup");
    let reply = data.shift_remove("reply");
    let reply_value = match reply.as_ref().filter(|reply| truthy(reply)) {
        Some(reply) => match ref_of(reply.get("to")).and_then(|to| key_of(&to)) {
            Some(to) => {
                let mut link = Map::new();
                link.insert("to".into(), to.to_value());
                link.insert("type".into(), reply.get("type").cloned().unwrap_or(Value::Null));
                Value::Object(link)
            }
            None => Value::Null,
        },
        None => Value::Null,
    };
    data.insert("reply".into(), reply_value);
    if subtype_of(annotation) == Some("popup") {
        let parent = annotation.get("parent").filter(|parent| truthy(parent));
        let parent_ref = parent.and_then(|parent| ref_of(Some(parent)));
        let parent_key = parent_ref.as_ref().and_then(key_of);
        data.insert("parent".into(), parent_key.map_or(Value::Null, |key| key.to_value()));
        let shows = parent_ref.as_ref().and_then(annotation_of);
        if shows.as_ref().and_then(subtype_of) == Some("text") {
            data.shift_remove("open");
        }
    }
    data
}

/// JavaScript's truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}
