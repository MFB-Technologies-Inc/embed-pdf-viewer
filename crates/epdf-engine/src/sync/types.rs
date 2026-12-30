//! The records sync exchanges (`core/src/sync/types.ts`).
//!
//! The record and the annotation it carries are JSON, held as they came:
//! the planner takes records as an app sends them and drops what is
//! malformed one record at a time, as upstream does, so a record cannot be
//! a struct that refuses a malformed one whole. Held as JSON, a record
//! written again is the text it was read from (Review Focus 1). The keys,
//! revisions and owners a record names are typed, read from it once.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::features::annotation::vocabulary::AnnotationReplyType;
use crate::identity::{AnnotationRef, PageRef};

/// `ResourceId`: `sha256-` and the hex of the bytes' hash.
pub type ResourceId = String;

/// An annotation as a record carries it (`SyncAnnotation`): as a read
/// returns it, without its ref, and every link to another annotation by its
/// key. A note's `popup` is left out, so each link is in the record of the
/// annotation that points. Its `nm` is the `/NM` it has now: its key's
/// name, another name, or `null`.
///
/// A JSON object, as the engine's change layer holds an annotation.
pub type SyncAnnotation = Map<String, Value>;

/// The bytes beside a record's data, by role (`appearance`, `file`): each
/// a [`ResourceId`].
pub type SyncResourceRoles = Map<String, Value>;

/// Bytes by [`ResourceId`], each once, in the order they were given.
pub type SyncResources = IndexMap<ResourceId, Vec<u8>>;

/// The name of an annotation that is the same on every copy of one file
/// (`SyncKey`). It is fixed when the annotation is made and never changes.
///
/// `Named`: a name on the annotation's page. For one that came with the
/// file, its `/NM` in the file as opened. For one a session made, a name the
/// engine minted. `Base`: an annotation that came with the file without a
/// name, or with a name another annotation on its page shared in the file
/// as opened: its ref in that file, by object number or base index.
///
/// [`crate::sync::encode_sync_key`] gives each key one string form, which is
/// what rows are indexed by.
#[derive(Debug, Clone, PartialEq)]
pub enum SyncKey {
    Named { page: PageRef, name: String },
    Base { annotation_ref: AnnotationRef },
}

impl Serialize for SyncKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(s)
    }
}

impl<'de> Deserialize<'de> for SyncKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(d)?;
        SyncKey::from_value(&value).ok_or_else(|| serde::de::Error::custom("not a sync key"))
    }
}

/// Where a record stands among the records of its key (`SyncRevision`).
/// A record replaces another only when its `n` is higher, or equal with the
/// greater `session` ([`crate::sync::compare_sync_revisions`]).
///
/// `n` is a JavaScript number: a record from elsewhere may carry any, and
/// [`SyncRevision::is_valid`] says whether one may stand.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncRevision {
    /// A positive whole number JavaScript holds exactly; the file's own
    /// state is 0.
    pub n: f64,
    /// The session that wrote, as events name it in `origin.sessionId`.
    pub session: String,
}

impl Serialize for SyncRevision {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(s)
    }
}

impl<'de> Deserialize<'de> for SyncRevision {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(d)?;
        SyncRevision::from_value(&value)
            .ok_or_else(|| serde::de::Error::custom("not a sync revision: { n, session }"))
    }
}

impl SyncRevision {
    /// `{ n, session }`, `n` written as JavaScript writes the number.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("n".into(), js_number(self.n));
        map.insert("session".into(), Value::String(self.session.clone()));
        Value::Object(map)
    }

    /// A revision's shape: a number and a session string. Whether it may
    /// stand is [`SyncRevision::is_valid`].
    pub fn from_value(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let n = map.get("n")?.as_f64()?;
        let session = map.get("session")?.as_str()?.to_owned();
        Some(Self { n, session })
    }
}

/// A reply's link, as a record carries it: to its parent's key
/// (`SyncReply`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncReply {
    pub to: SyncKey,
    #[serde(rename = "type")]
    pub reply_type: AnnotationReplyType,
}

/// Whose annotation a delete removed (`SyncOwner`): the facts a scope check
/// reads of an annotation, kept after it is gone so a later record for its
/// key is checked against the same person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOwner {
    pub author: Option<String>,
    pub user_id: Option<String>,
    pub created_by: Option<String>,
    pub group_id: Option<String>,
}

/// What a device knows of the annotation a key names, to check a record for
/// it as its author's write (`SyncExisting`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncExisting {
    pub owner: SyncOwner,
}

/// One annotation's whole state (`SyncRecord`): `{ type: 'annotation',
/// key, rev, data, owner?, resources }`. What travels and what an app
/// stores are the same thing: one row per key, applied twice or late to no
/// harm. `data` is `null` for a delete; a deleted key keeps its revision,
/// so an older record can't bring it back. `owner`, on a delete only, says
/// whose annotation it was.
///
/// Held as the JSON it is, in the order its fields came, malformed or not:
/// [`crate::sync::problem_of`] says what is wrong with one. The key and the
/// revision are read once, when the record is made.
#[derive(Debug, Clone)]
pub struct SyncRecord {
    value: Value,
    key: Option<SyncKey>,
    key_text: Option<String>,
    rev: Option<SyncRevision>,
}

impl PartialEq for SyncRecord {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Serialize for SyncRecord {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.value.serialize(s)
    }
}

impl<'de> Deserialize<'de> for SyncRecord {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::from_value(Value::deserialize(d)?))
    }
}

impl SyncRecord {
    /// A record as it came, whatever it holds.
    pub fn from_value(value: Value) -> Self {
        let key = value.get("key").and_then(SyncKey::from_value);
        let key_text = key.as_ref().map(crate::sync::key::encode_sync_key);
        let rev = value.get("rev").and_then(SyncRevision::from_value);
        Self { value, key, key_text, rev }
    }

    /// `{ type: 'annotation', key, rev, data, resources }`: a record with
    /// data, or a delete without an owner.
    pub fn new(
        key: &SyncKey,
        rev: &SyncRevision,
        data: Option<SyncAnnotation>,
        resources: SyncResourceRoles,
    ) -> Self {
        let mut map = Map::new();
        map.insert("type".into(), Value::String("annotation".into()));
        map.insert("key".into(), key.to_value());
        map.insert("rev".into(), rev.to_value());
        map.insert("data".into(), data.map_or(Value::Null, Value::Object));
        map.insert("resources".into(), Value::Object(resources));
        Self::from_value(Value::Object(map))
    }

    /// `{ type: 'annotation', key, rev, data: null, owner?, resources }`: a
    /// delete, with whose annotation it was when that is known.
    pub fn deleted(
        key: &SyncKey,
        rev: &SyncRevision,
        owner: Option<&SyncOwner>,
        resources: SyncResourceRoles,
    ) -> Self {
        let mut map = Map::new();
        map.insert("type".into(), Value::String("annotation".into()));
        map.insert("key".into(), key.to_value());
        map.insert("rev".into(), rev.to_value());
        map.insert("data".into(), Value::Null);
        if let Some(owner) = owner {
            map.insert("owner".into(), owner.to_value());
        }
        map.insert("resources".into(), Value::Object(resources));
        Self::from_value(Value::Object(map))
    }

    pub fn as_value(&self) -> &Value {
        &self.value
    }

    pub fn into_value(self) -> Value {
        self.value
    }

    /// A field as the record holds it.
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.value.get(name)
    }

    /// `type`: `"annotation"` for every record this format has.
    pub fn record_type(&self) -> Option<&str> {
        self.field("type").and_then(Value::as_str)
    }

    /// The key, when the record names one.
    pub fn key(&self) -> Option<&SyncKey> {
        self.key.as_ref()
    }

    /// The key's string form ([`crate::sync::encode_sync_key`]).
    pub fn key_text(&self) -> Option<&str> {
        self.key_text.as_deref()
    }

    /// The revision, when the record has one of the right shape.
    pub fn rev(&self) -> Option<&SyncRevision> {
        self.rev.as_ref()
    }

    /// `data` as the record holds it; `None` when it has none.
    pub fn data_value(&self) -> Option<&Value> {
        self.field("data")
    }

    /// The annotation, when `data` is one: an object.
    pub fn data(&self) -> Option<&SyncAnnotation> {
        self.data_value().and_then(Value::as_object)
    }

    /// Whether `data` is `null`: a delete.
    pub fn is_delete(&self) -> bool {
        self.data_value().is_some_and(Value::is_null)
    }

    /// The owner a delete names, when it is one.
    pub fn owner(&self) -> Option<SyncOwner> {
        self.field("owner")
            .filter(|owner| crate::sync::owner::is_sync_owner(owner))
            .and_then(|owner| serde_json::from_value(owner.clone()).ok())
    }

    /// The bytes beside the data, by role; empty when the record names none.
    pub fn resources(&self) -> SyncResourceRoles {
        self.field("resources").and_then(Value::as_object).cloned().unwrap_or_default()
    }

    /// The record with `name` set to `value`, as `{ ...record, name: value }`
    /// sets it: in its place when the record has it, else last.
    pub fn with(&self, name: &str, value: Value) -> Self {
        let mut map = self.value.as_object().cloned().unwrap_or_default();
        map.insert(name.to_owned(), value);
        Self::from_value(Value::Object(map))
    }

    /// The record without `name`, the other fields in their order.
    pub fn without(&self, name: &str) -> Self {
        let mut map = self.value.as_object().cloned().unwrap_or_default();
        map.shift_remove(name);
        Self::from_value(Value::Object(map))
    }
}

impl SyncOwner {
    /// `{ author, userId, createdBy, groupId }`, `null` where it has none.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// `SYNC_CHANGE_FORMAT`.
pub const SYNC_CHANGE_FORMAT: &str = "embedpdf/sync";
/// `SYNC_CHANGE_VERSION`.
pub const SYNC_CHANGE_VERSION: u32 = 1;

/// The file a document's records belong to, as the document was opened
/// (`SyncBase`): its saved bytes, as `doc.version()` names them, and the
/// saved layer it was opened with, if any. Page refs, `base` keys and
/// revisions are relative to both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncBase {
    pub sha256: String,
    pub size_bytes: u64,
    /// SHA-256 of the saved layer the document was opened with, in
    /// lowercase hex. Left out when it was opened with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_sha256: Option<String>,
}

/// The records one local change wrote, and the bytes they name
/// (`SyncChange`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncChange {
    /// [`SYNC_CHANGE_FORMAT`].
    pub format: String,
    /// [`SYNC_CHANGE_VERSION`].
    pub version: u32,
    /// The file the records belong to.
    pub base: SyncBase,
    pub op_id: String,
    pub records: Vec<SyncRecord>,
    /// Bytes by SHA-256, each once, however many records name it.
    pub resources: SyncResources,
}

impl SyncChange {
    /// A change of this format and version.
    pub fn new(
        base: SyncBase,
        op_id: String,
        records: Vec<SyncRecord>,
        resources: SyncResources,
    ) -> Self {
        Self {
            format: SYNC_CHANGE_FORMAT.to_owned(),
            version: SYNC_CHANGE_VERSION,
            base,
            op_id,
            records,
            resources,
        }
    }
}

/// Records an app loads from its rows, or everything that differs from the
/// file (`SyncSnapshot`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncSnapshot {
    pub base: SyncBase,
    pub records: Vec<SyncRecord>,
    pub resources: SyncResources,
}

/// A change and the id it is sent under (`SyncSubmission`). A retry sends
/// the same id and the same change, even after later edits.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncSubmission {
    pub submission_id: String,
    pub change: SyncChange,
}

/// `SYNC_ANSWER_FORMAT`.
pub const SYNC_ANSWER_FORMAT: &str = "embedpdf/sync-answer";
/// `SYNC_ANSWER_VERSION`.
pub const SYNC_ANSWER_VERSION: u32 = 1;

/// The rows of an answer (`SyncAnswerRows`): the server must decide every
/// submitted key exactly once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncAnswerRows<'a> {
    pub records: &'a [SyncRecord],
    /// Keys of that change the server has no row for.
    pub none: &'a [SyncKey],
}

/// A server's answer to one submission on this exact file and saved layer
/// (`SyncAnswer`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyncAnswer {
    /// [`SYNC_ANSWER_FORMAT`].
    pub format: String,
    /// [`SYNC_ANSWER_VERSION`].
    pub version: u32,
    /// The file the rows belong to.
    pub base: SyncBase,
    /// The submission this answers.
    pub submission_id: String,
    pub records: Vec<SyncRecord>,
    /// Keys of that change the server has no row for.
    pub none: Vec<SyncKey>,
    /// Bytes named by the submission itself can be omitted from this answer.
    pub resources: SyncResources,
}

impl SyncAnswer {
    /// An answer of this format and version.
    pub fn new(
        base: SyncBase,
        submission_id: String,
        records: Vec<SyncRecord>,
        none: Vec<SyncKey>,
        resources: SyncResources,
    ) -> Self {
        Self {
            format: SYNC_ANSWER_FORMAT.to_owned(),
            version: SYNC_ANSWER_VERSION,
            base,
            submission_id,
            records,
            none,
            resources,
        }
    }

    /// Its rows: what it decides for each submitted key.
    pub fn rows(&self) -> SyncAnswerRows<'_> {
        SyncAnswerRows { records: &self.records, none: &self.none }
    }
}

/// Why an incoming record was left out (`SyncDropReason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SyncDropReason {
    /// Its `n` is not a positive whole number JavaScript holds exactly, or
    /// it names no session.
    InvalidRevision,
    /// Its key can't be: a `base` key the file as opened doesn't hold, or
    /// data on another page than its key's.
    InvalidKey,
    /// It links to itself, or to an annotation on another page.
    InvalidLink,
    /// An owner on a record that is no delete, or one that isn't an owner.
    InvalidOwner,
    /// A widget or a kind the engine doesn't model.
    UnsupportedKind,
    /// Applied as an author, whose scope doesn't allow it.
    PermissionDenied,
    /// Applied as an author, and a signature in the document forbids
    /// changing annotations.
    ProtectedDocument,
    /// A checked input needs more room to wait than the limits allow.
    WaitingFull,
}

impl SyncDropReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRevision => "invalid-revision",
            Self::InvalidKey => "invalid-key",
            Self::InvalidLink => "invalid-link",
            Self::InvalidOwner => "invalid-owner",
            Self::UnsupportedKind => "unsupported-kind",
            Self::PermissionDenied => "permission-denied",
            Self::ProtectedDocument => "protected-document",
            Self::WaitingFull => "waiting-full",
        }
    }
}

/// A record left out, and why (`SyncDrop`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDrop {
    pub record: SyncRecord,
    pub reason: SyncDropReason,
    /// The author's `identity.user_id` from the apply that brought the
    /// record, or `None` (`null`) for trusted input. A later call can report
    /// the refusal, once the annotation arrives.
    pub author_id: Option<String>,
}

/// What one apply did with its records (`SyncApplyResult`): those it
/// wrote, those that wait, those kept aside for an annotation with an
/// unanswered local write, those an equal or later record already replaced,
/// and those it left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncApplyResult {
    pub applied: Vec<SyncRecord>,
    pub waiting: Vec<SyncRecord>,
    pub kept_aside: Vec<SyncRecord>,
    pub superseded: Vec<SyncRecord>,
    pub dropped: Vec<SyncDrop>,
}

/// A number as JavaScript holds it, for JSON: a whole number as an integer,
/// so `serde_json` writes `1` where JavaScript does, and `null` for NaN and
/// the infinities, as `JSON.stringify` writes them.
pub(crate) fn js_number(n: f64) -> Value {
    const SAFE: f64 = 9_007_199_254_740_991.0;
    if n.fract() == 0.0 && n.abs() <= SAFE {
        // -0 is 0 to `JSON.stringify`.
        return Value::from(n as i64);
    }
    serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
}
