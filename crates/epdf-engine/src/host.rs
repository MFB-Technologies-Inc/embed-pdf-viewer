//! The wire boundary: one request in, one response out.
//!
//! Every binding crate is a thin shell over this. `epdf-wasm` hands it bytes
//! from linear memory, `epdf-uniffi` hands it a string from Swift or Kotlin,
//! `epdf-node` hands it a Buffer. None of them knows what an operation
//! means, and none of them has a second copy of the routing.
//!
//! # Why one entry point rather than one export per operation
//!
//! There are eighty-nine wire kinds. Three bindings times eighty-nine exports
//! is two hundred and sixty-seven places for a signature to drift, and the
//! drift would be silent: a Kotlin binding that forgot an argument compiles.
//! One entry point moves all of that into one match that the compiler checks
//! exhaustively, and leaves each binding with a single function to get right.
//!
//! # The split between JSON and payloads
//!
//! A request is JSON plus a list of BINARY payloads, and a response is the
//! same. That is not a convenience: a PDF, a raster and a font are megabytes
//! that must not be base64'd through a string, and the TypeScript wire
//! already separates them the same way, as `wirePack(payload, transfer)`.
//!
//! Payloads are positional. A request that carries two of them means the
//! first and the second, named by the operation rather than by a key,
//! because the transfer list on the other side is an array.
//!
//! # What this does NOT do
//!
//! No threading, no queue, no cancellation plumbing. A host calls this on
//! the thread that owns the engine and gets an answer back; running that
//! thread is [`crate::dispatch::OwnerThread`]'s job, and deciding when to
//! cancel is the host's. The token here is per call and is never set,
//! because nothing can set it between the call starting and returning.

use serde::{Deserialize, Serialize};

use crate::access::DocumentAccess;
use crate::auth::scope::{DocCapability, IdentityClaims};
use crate::cancel::CancelToken;
use crate::error::{EngineError, EngineErrorCode};
use crate::session::authority::SessionAuthority;
use crate::session::registry::{SessionKey, SessionRegistry};

/// One call's binary payloads, in the order the operation names them.
pub type Payloads = Vec<Vec<u8>>;

/// What a call produced.
#[derive(Debug)]
pub struct HostResponse {
    /// The JSON body, which is either `{"result": …}` or `{"error": …}`.
    /// One envelope for both outcomes, so a host has one parse and one
    /// branch rather than a status code beside a body.
    pub json: String,
    /// Binary outputs, positional on the same terms as the inputs.
    pub payloads: Payloads,
}

/// The envelope every response carries.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Envelope<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a EngineError>,
    /// A notice an answer publishes beside a result that is not a
    /// mutation's (`signatures.prepared`, `signatures.cancelled`). A mutation's
    /// event rides inside its result instead, as `{result,
    /// mutationSequence, event}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    event: Option<serde_json::Value>,
    /// What a committed write of a storage-backed document changes in its
    /// checkpoint (`resolve.checkpoint`): `null` when the write ended the
    /// claim (a new base), absent when it changed nothing storage holds.
    /// Spelled as ordered pairs, its bytes payloads after the result's own
    /// (decisions.md CU-C4d-D1).
    #[serde(skip_serializing_if = "Option::is_none")]
    checkpoint: Option<serde_json::Value>,
}

/// An answer before its envelope is written. The page-space boundary
/// converts its `result` in place, and [`Host::route_job`] prints it once.
#[derive(Debug)]
pub(crate) struct Reply {
    /// The envelope's `result`.
    pub(crate) result: serde_json::Value,
    /// The envelope's `event`.
    pub(crate) event: Option<serde_json::Value>,
    /// Binary outputs, positional on the same terms as the inputs.
    pub(crate) payloads: Payloads,
    /// What the job changed in its document's checkpoint (`resolve`'s
    /// `checkpoint`): `Some(None)` is upstream's `null`.
    pub(crate) checkpoint: Option<Option<crate::sync::SyncCheckpointChanges>>,
}

impl Reply {
    /// `result` with its payloads and no notice.
    pub(crate) fn new(result: serde_json::Value, payloads: Payloads) -> Self {
        Self { result, event: None, payloads, checkpoint: None }
    }

    /// The envelope as text. A checkpoint's bytes go after the result's own
    /// payloads, as upstream transfers them after the result's.
    fn print(mut self) -> HostResponse {
        let checkpoint =
            self.checkpoint.map(|changes| checkpoint_wire(changes, &mut self.payloads));
        let json = serde_json::to_string(&Envelope {
            result: Some(self.result),
            error: None,
            event: self.event,
            checkpoint,
        })
        .unwrap_or_else(|_| String::from(r#"{"error":{"code":"Unknown","message":"Unknown"}}"#));
        HostResponse { json, payloads: self.payloads }
    }
}

/// The fields every request shares.
///
/// Deserialized separately from the operation's own arguments so that a
/// malformed argument still reports which document and which job it was
/// for: a host correlating responses needs the job id even when the body
/// was nonsense.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestHeader {
    kind: String,
    #[serde(default)]
    doc_id: Option<String>,
    #[serde(default)]
    layer_name: Option<String>,
}

impl RequestHeader {
    /// Which session this request addresses.
    ///
    /// A layer name promotes the key, which is how one document id can hold
    /// a base view and several layer views at once.
    fn key(&self) -> Result<SessionKey, EngineError> {
        let doc_id = self.doc_id.as_deref().ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("the '{}' request names no document", self.kind),
            )
        })?;
        Ok(match self.layer_name.as_deref() {
            Some(layer) => SessionKey::layer(doc_id, layer),
            None => SessionKey::document(doc_id),
        })
    }
}

/// The kinds that carry `WriteJobFields` (`worker-protocol.ts`): an `opId`
/// and an optional `objectNumberFloor`.
pub const WRITE_KINDS: &[&str] = &[
    "sync.apply",
    "sync.answer",
    "annotations.create",
    "annotations.delete",
    "annotations.flatten",
    "annotations.import",
    "annotations.reorder",
    "annotations.update",
    "document.apply",
    "forms.addWidget",
    "forms.createField",
    "forms.deleteField",
    "forms.deleteWidget",
    "forms.detachWidget",
    "forms.import",
    "forms.importValues",
    "forms.reorderCalculations",
    "forms.reorderWidgets",
    "forms.repair",
    "forms.reset",
    "forms.setSignatureAppearance",
    "forms.setValue",
    "forms.updateField",
    "forms.updateWidget",
    "measure.setScale",
    "metadata.update",
    "metadata.updateCustom",
    "pages.flatten",
    "pages.removeName",
    "pages.setName",
    "pieceInfo.delete",
    "pieceInfo.update",
    "redaction.apply",
    "signatures.addValidationInfo",
    "signatures.complete",
];

/// `document.applyChanges` takes an `objectNumberFloor` without being a
/// `WriteJobFields` kind: each change it carries has its own `opId`.
pub const FLOOR_ONLY_KINDS: &[&str] = &["document.applyChanges"];

/// The kinds whose request carries an `authority`: an `AnnotationAuthority`
/// or a `ChangeAuthority` (`auth/scope/authority.ts`).
pub const AUTHORITY_KINDS: &[&str] = &[
    "annotations.create",
    "annotations.delete",
    "annotations.reorder",
    "annotations.update",
    "document.apply",
    "forms.createField",
    "forms.import",
    "forms.importValues",
    "forms.reset",
    "forms.setSignatureAppearance",
    "forms.setValue",
    "forms.updateField",
    "signatures.complete",
    "signatures.prepare",
];

/// `RequestEffect` (`worker-protocol.ts`, f550e9e5f): what a job does to its
/// document, which upstream's worker queue orders jobs by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RequestEffect {
    Read,
    Snapshot,
    Session,
    Write,
    ContentWrite,
    RuntimeWrite,
    Open,
    Close,
}

impl RequestEffect {
    /// The effect a `kind` request states (`effect: '…'` in its
    /// `worker-protocol.ts` interface); `None` for the control frames
    /// (`abort`, `shutdown`, `pages.workingSet`) and a kind the wire does not
    /// have.
    pub fn of(kind: &str) -> Option<Self> {
        use RequestEffect::*;
        Some(match kind {
            "actions.read" => Read,
            "annotations.create" => Write,
            "annotations.delete" => Write,
            "annotations.export" => Snapshot,
            "annotations.exportAppearance" => Snapshot,
            "annotations.flatten" => ContentWrite,
            "annotations.import" => Write,
            "annotations.list" => Read,
            "annotations.readAppearance" => Read,
            "annotations.readFile" => Read,
            "annotations.renderAppearances" => Read,
            "annotations.renderAppearancesEncoded" => Read,
            "annotations.reorder" => Write,
            "annotations.update" => Write,
            "attachments.list" => Read,
            "attachments.readFile" => Read,
            "close" => Close,
            "document.apply" => Write,
            "document.applyChanges" => Write,
            "document.checkPasswordPermissions" => Open,
            "document.fonts.list" => Read,
            "document.fonts.program" => Read,
            "document.fonts.resolve" => Read,
            "document.probeSecurityFile" => Read,
            "document.renderPageFile" => Read,
            "document.renderPageFileEncoded" => Read,
            "document.saveBuffer" => Snapshot,
            "document.saveFile" => Snapshot,
            "document.saveLayerBuffer" => Snapshot,
            "document.setFontSettings" => Session,
            "document.version" => Read,
            "fonts.addFallback" => RuntimeWrite,
            "fonts.authorizeEditing" => RuntimeWrite,
            "fonts.clear" => RuntimeWrite,
            "fonts.clearFallbacks" => RuntimeWrite,
            "fonts.list" => Read,
            "fonts.program" => Read,
            "fonts.register" => RuntimeWrite,
            "forms.addWidget" => Write,
            "forms.createField" => Write,
            "forms.deleteField" => Write,
            "forms.deleteWidget" => Write,
            "forms.detachWidget" => Write,
            "forms.export" => Snapshot,
            "forms.import" => Write,
            "forms.importValues" => Write,
            "forms.list" => Read,
            "forms.reorderCalculations" => Write,
            "forms.reorderWidgets" => Write,
            "forms.repair" => Write,
            "forms.reset" => Write,
            "forms.setSignatureAppearance" => Write,
            "forms.setValue" => Write,
            "forms.updateField" => Write,
            "forms.updateWidget" => Write,
            "layer.close" => Close,
            "measure.setScale" => Write,
            "measure.viewports" => Read,
            "metadata.read" => Read,
            "metadata.readCustom" => Read,
            "metadata.update" => Write,
            "metadata.updateCustom" => Write,
            "objectNumbers.reserve" => Session,
            "open.fatMem" => Open,
            "open.layerFileBase" => Open,
            "open.layerMemBase" => Open,
            "outline.read" => Read,
            "pages.extract" => Snapshot,
            "pages.flatten" => ContentWrite,
            "pages.geometry" => Read,
            "pages.list" => Read,
            "pages.removeName" => Write,
            "pages.render" => Read,
            "pages.renderEncoded" => Read,
            "pages.setName" => Write,
            "pages.text" => Read,
            "pieceInfo.applications" => Read,
            "pieceInfo.delete" => Write,
            "pieceInfo.read" => Read,
            "pieceInfo.update" => Write,
            "redaction.apply" => ContentWrite,
            "search.query" => Read,
            "signatures.analyze" => Read,
            "signatures.cancel" => Session,
            "signatures.complete" => ContentWrite,
            "signatures.contents" => Read,
            "signatures.digest" => Read,
            "signatures.finalizeCandidate" => Read,
            "signatures.list" => Read,
            "signatures.prepare" => Snapshot,
            "signatures.revisionBytes" => Read,
            "signatures.validationInfo" => Read,
            "signatures.addValidationInfo" => Write,
            "sync.answer" => Write,
            "sync.apply" => Write,
            "sync.keyOf" => Read,
            "sync.pending" => Snapshot,
            "sync.refOf" => Read,
            "sync.restore" => Open,
            "sync.snapshot" => Snapshot,
            _ => return None,
        })
    }

    /// The wire's spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Snapshot => "snapshot",
            Self::Session => "session",
            Self::Write => "write",
            Self::ContentWrite => "contentWrite",
            Self::RuntimeWrite => "runtimeWrite",
            Self::Open => "open",
            Self::Close => "close",
        }
    }
}

/// `WorkerJobId`: a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct JobId(pub u64);

impl std::fmt::Display for JobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// `ChangeAuthority`, or an `AnnotationAuthority` (the same without
/// `protection`): who a write acts for and what it is checked against.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireAuthority {
    pub identity: WireAuthorityIdentity,
    /// `null` when nothing is checked (a tenant writing its own document).
    /// Required, as upstream's `grants: … | null` is: an authority that
    /// leaves it out is not one.
    #[serde(deserialize_with = "nullable")]
    pub grants: Option<WireGrants>,
    /// What the document's signatures forbid; absent on an
    /// `AnnotationAuthority`, `null` when nothing is enforced.
    #[serde(default)]
    pub protection: Option<crate::features::signature::types::DocumentProtection>,
}

/// `Identity` (`auth/scope/types.ts`), as an authority names it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireAuthorityIdentity {
    pub user_id: Option<String>,
    pub display_name: Option<String>,
    pub email: Option<String>,
    pub title: Option<String>,
    pub organization: Option<String>,
    pub organizational_unit: Option<String>,
    pub group_id: Option<String>,
}

/// An authority's `grants`: the caller's scope and what the file's
/// permissions allow (`permissionFlags`, a780243ba).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireGrants {
    pub scope: Vec<String>,
    pub permission_flags: crate::auth::scope::types::PdfPermissionFlags,
}

/// `grants`: present, and `null` or the grants.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

/// The fields a job request carries beside its kind's own arguments, as
/// `worker-protocol.ts` requires them: every job names its `jobId` and
/// states its kind's `effect` (the control frames state none); a write
/// names its `opId`, and a kind that takes an `authority` carries one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JobEnvelope {
    /// `None` for a control frame only.
    pub effect: Option<RequestEffect>,
    pub job_id: Option<JobId>,
    /// Read for [`WRITE_KINDS`] only, where it is required.
    pub op_id: Option<String>,
    /// Read for [`WRITE_KINDS`] and [`FLOOR_ONLY_KINDS`] only.
    pub object_number_floor: Option<u32>,
    /// Read for [`AUTHORITY_KINDS`] only, where it is required.
    pub authority: Option<WireAuthority>,
}

impl JobEnvelope {
    /// The envelope of a `kind` request whose JSON is `body`.
    ///
    /// A field the kind does not take is ignored, as `WorkerHost` ignores
    /// it. A field it takes that is missing, or in the wrong shape, is
    /// `WireFormat`, as any malformed argument is. A kind the wire does not have has no
    /// envelope to read: its arm refuses it.
    pub fn parse(kind: &str, body: &serde_json::Value) -> Result<Self, EngineError> {
        if crate::page_space::boundary::WireKind::of(kind).is_none() {
            return Ok(Self::default());
        }
        let writes = WRITE_KINDS.contains(&kind);
        let floor = writes || FLOOR_ONLY_KINDS.contains(&kind);
        let required = |name: &str| {
            if body.get(name).is_some_and(|v| !v.is_null()) {
                Ok(())
            } else {
                Err(EngineError::with_message(
                    EngineErrorCode::WireFormat,
                    format!("the '{kind}' request has no '{name}'"),
                ))
            }
        };
        required("jobId")?;
        // Required, and read as one of the eight values, but not checked
        // against the kind's: upstream's worker never reads `effect` at run
        // time (its types are what keep it right).
        let effect = match RequestEffect::of(kind) {
            None => None,
            Some(_) => {
                required("effect")?;
                Some(field(body, "effect")?)
            }
        };
        if writes {
            required("opId")?;
        }
        let authority = if AUTHORITY_KINDS.contains(&kind) {
            required("authority")?;
            Some(field(body, "authority")?)
        } else {
            None
        };
        Ok(Self {
            effect,
            job_id: Some(field(body, "jobId")?),
            op_id: if writes { Some(field(body, "opId")?) } else { None },
            object_number_floor: if floor { optional(body, "objectNumberFloor")? } else { None },
            authority,
        })
    }

    /// The request's `authority` as a `ChangeAuthority`. [`Self::parse`]
    /// requires one for every [`AUTHORITY_KINDS`] kind, so a handler of
    /// one always has it; anything else is `WireFormat`, as a missing
    /// field is there.
    fn change_authority(
        &self,
    ) -> Result<crate::features::changes::applier::ChangeAuthority, EngineError> {
        match &self.authority {
            Some(wire) => change_authority(wire),
            None => Err(EngineError::with_message(
                EngineErrorCode::WireFormat,
                "the request has no 'authority'",
            )),
        }
    }
}

/// `WorkerHost`'s refusal of a kind it has no case for.
fn unknown_kind(kind: &str) -> EngineError {
    EngineError::with_message(EngineErrorCode::InvalidArg, format!("unknown request kind: {kind}"))
}

/// The engine, as a host sees it.
///
/// Holds every open session. Not `Send`: every handle beneath it is
/// thread-confined, and a host that wants to call from another thread goes
/// through [`crate::dispatch::OwnerThread`].
pub struct Host {
    sessions: SessionRegistry,
    /// Fonts this host registered, shared by every session it holds.
    ///
    /// Claimed on first use rather than at construction, and `None` until
    /// then. PDFium's registry is THREAD-global and
    /// [`crate::features::fonts::FontRegistry`] enforces one owner per
    /// thread, so building one here eagerly would make "one host per thread"
    /// a hard rule. A server pool holding two engines on one thread is a
    /// reasonable thing to do, and only the one that actually registers a
    /// font needs the registry; the second gets the registry's own refusal
    /// if it tries, which says what the conflict is.
    fonts: Option<crate::features::fonts::FontRegistry>,
    /// This host's hold on the thread's last-resort font, taken at
    /// construction as `WorkerHost` builds its `FontRegistrar`. Counted per
    /// thread, so a second host on the thread shares it rather than
    /// registering over the first's. `None` only when it didn't register;
    /// the first font kind then reports the refusal.
    _last_resort: Option<crate::features::fonts::LastResortHold>,
    /// `WorkerHostOptions.reportEveryFontChange`: every write says whether
    /// it changed the fonts the document's list shows (`fontsChanged`), from
    /// a session's first write on, not only once its fonts were listed.
    report_every_font_change: bool,
    clock: Box<dyn crate::clock::Clock>,
    ids: Box<dyn crate::ids::IdSource>,
    /// Set by a host that can turn a raster into a PNG or a JPEG.
    ///
    /// Absent here by design. Encoding is codec work with its own
    /// dependencies and its own failure modes, and every host that needs it
    /// already has one; an engine that bundled a second copy would be
    /// choosing the codec on the host's behalf. The `*Encoded` kinds refuse
    /// while this is `None`, saying so.
    encoder: Option<Box<dyn crate::features::server::ImageEncoder>>,
    /// The running write's `artifactPath`: where its layer artifact goes
    /// instead of a payload. Set for the length of one call.
    artifact_path: Option<String>,
    /// The sync a locked session keeps once it is unlocked, by session key
    /// (`lockedSync`).
    locked_sync: std::collections::BTreeMap<SessionKey, SyncOpen>,
    /// The writer whose stored checkpoint each fresh authorized open or
    /// unlock may restore, once (`restoring`).
    restoring: std::collections::BTreeMap<SessionKey, String>,
}

/// What an open asks of the document's sync (`SyncOpenRequest`), and the
/// saved layer it opened with, to hash at the first need.
#[derive(Debug, Clone)]
struct SyncOpen {
    session: String,
    layer: crate::features::sync::LayerHashSource,
    order: crate::sync::state::SyncOrdering,
    /// `recovery`, as the open sent it: checked once the session opens.
    recovery: Option<serde_json::Value>,
}

impl Default for Host {
    fn default() -> Self {
        Self::new()
    }
}

/// Written by hand because an encoder is a host's own type with no `Debug`.
///
/// What is printed is what a host debugging a dispatch actually wants: how
/// many sessions are open, how many fonts are registered, and whether the
/// encoded kinds will work at all.
impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("sessions", &self.sessions.len())
            .field("fonts", &self.fonts.as_ref().map_or(0, |f| f.len()))
            .field("encoder", &self.encoder.is_some())
            .finish()
    }
}

impl Host {
    pub fn new() -> Self {
        Self {
            sessions: SessionRegistry::new(),
            fonts: None,
            _last_resort: crate::features::fonts::LastResortHold::acquire().ok(),
            report_every_font_change: false,
            clock: Box::new(crate::clock::SystemClock),
            ids: Box::new(crate::ids::SystemIdSource),
            encoder: None,
            artifact_path: None,
            locked_sync: std::collections::BTreeMap::new(),
            restoring: std::collections::BTreeMap::new(),
        }
    }

    /// Keep at most `bytes` of parsed pages between calls, across every
    /// document this host holds (`WorkerHostOptions.parsedPageBudgetBytes`;
    /// 384 MB by default). 0 keeps none.
    pub fn with_parsed_page_budget(self, bytes: u64) -> Self {
        let residency = self.sessions.residency();
        let policy = residency.borrow().policy();
        residency.borrow_mut().set_policy(crate::session::residency::PageResidencyPolicy {
            budget_bytes: bytes,
            ..policy
        });
        self
    }

    /// Report on every write whether it changed the fonts the document's
    /// list shows (`WorkerHostOptions.reportEveryFontChange`, which the
    /// server sets).
    pub fn with_report_every_font_change(mut self, report: bool) -> Self {
        self.report_every_font_change = report;
        self
    }

    /// Install the host's image encoder, enabling the `*Encoded` kinds.
    pub fn with_encoder(mut self, encoder: Box<dyn crate::features::server::ImageEncoder>) -> Self {
        self.encoder = Some(encoder);
        self
    }

    /// Install a fixed clock and a seeded id source.
    ///
    /// For a conformance run, where a `/M` timestamp and a generated `/NM`
    /// would otherwise differ on every invocation and make a comparison
    /// against a recorded vector impossible.
    pub fn with_determinism(
        mut self,
        clock: Box<dyn crate::clock::Clock>,
        ids: Box<dyn crate::ids::IdSource>,
    ) -> Self {
        self.clock = clock;
        self.ids = ids;
        self
    }

    /// The registry, for a host that needs to reach past the wire.
    ///
    /// Exposed because the binding crates' tests assert against session
    /// state that no response carries, such as how many are open after a
    /// close. Not part of the wire.
    pub fn sessions(&self) -> &SessionRegistry {
        &self.sessions
    }

    /// The registry, mutably.
    ///
    /// For a host that supervises the engine rather than using it: a server
    /// pool closing everything between checkouts, or a test asserting on
    /// state after a shutdown. Not part of the wire, and not a way around
    /// an operation that the wire refuses.
    pub fn sessions_mut(&mut self) -> &mut SessionRegistry {
        &mut self.sessions
    }

    /// The envelope a client gives each job, filled in where `request`
    /// leaves it out: the kind's `effect`, a `jobId`, a fresh `opId` for a
    /// write, and, for a kind that takes one, the authority of the session
    /// it names, which is what the client that opened that session with its
    /// scope sends (`LocalEngine`'s queue, `DocumentGuard.changeAuthority`).
    /// A request naming no open session gets an unchecked authority, and
    /// [`Host::call`] refuses it for the session it lacks. Fields `request`
    /// has are kept.
    ///
    /// For a native host that stands in for upstream's client, as
    /// `epdf-viewer-host` does for the kernel. A wire client sends the
    /// envelope itself: wire bindings (wasm, uniffi, node) must not call
    /// this. Task 13 deletes it with the kernel's own envelope.
    #[doc(hidden)]
    pub fn fill_envelope(&self, request: &mut serde_json::Value) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let Some(fields) = request.as_object_mut() else { return };
        let kind = fields.get("kind").and_then(|k| k.as_str()).unwrap_or_default().to_owned();
        if let Some(effect) = RequestEffect::of(&kind) {
            fields.entry("effect").or_insert_with(|| effect.as_str().into());
        }
        if !fields.contains_key("jobId") {
            fields.insert("jobId".into(), NEXT.fetch_add(1, Ordering::Relaxed).into());
        }
        if WRITE_KINDS.contains(&kind.as_str()) && !fields.contains_key("opId") {
            let op_id = format!("client-op-{}", NEXT.fetch_add(1, Ordering::Relaxed));
            fields.insert("opId".into(), op_id.into());
        }
        if AUTHORITY_KINDS.contains(&kind.as_str()) && !fields.contains_key("authority") {
            let doc = fields.get("docId").and_then(|d| d.as_str());
            let key = doc.map(|doc| match fields.get("layerName").and_then(|l| l.as_str()) {
                Some(layer) => SessionKey::layer(doc, layer),
                None => SessionKey::document(doc),
            });
            let authority = key
                .and_then(|key| self.sessions.session(&key).ok().map(|s| s.authority().to_wire()))
                .unwrap_or_else(|| serde_json::json!({ "identity": {}, "grants": null }));
            fields.insert("authority".into(), authority);
        }
    }

    /// The author a checked `sync.apply` carries (`ScopeGuard
    /// .syncAuthorContext`): `author` with the permission flags and the
    /// enforced signature protection of the session `doc_id` and `layer`
    /// name, as the client that opened it holds them. `None` when no such
    /// session is open.
    #[doc(hidden)]
    pub fn sync_author_context(
        &self,
        doc_id: &str,
        layer: Option<&str>,
        author: &serde_json::Value,
    ) -> Option<serde_json::Value> {
        let key = match layer {
            Some(layer) => SessionKey::layer(doc_id, layer),
            None => SessionKey::document(doc_id),
        };
        let authority = self.sessions.session(&key).ok()?.authority();
        Some(serde_json::json!({
            "author": author,
            "permissionFlags": serde_json::to_value(authority.permission_flags()).ok()?,
            "protection": serde_json::to_value(authority.protection()).ok()?,
        }))
    }

    /// Whether the session's authority may hear its sync's changes
    /// (`LocalDocumentSync.onChange`): like an annotation export, a change
    /// can carry files and drawings, so it needs `doc.annotate.read` and
    /// `doc.download`. `NotFound` for a document not open.
    pub fn require_sync_listener(
        &self,
        doc_id: &str,
        layer: Option<&str>,
    ) -> Result<(), EngineError> {
        let key = match layer {
            Some(layer) => SessionKey::layer(doc_id, layer),
            None => SessionKey::document(doc_id),
        };
        let session = self.sessions.session(&key)?;
        session.require(DocCapability::DocAnnotateRead)?;
        session.require(DocCapability::DocDownload)
    }

    /// Whether the session's authority may take a server's answers
    /// (`LocalDocumentSync.answer`'s `assertIncoming`): an answer can
    /// replace annotations, as an import does, so it needs
    /// `doc.annotate.modify` and `doc.annotate.import`. `NotFound` for a
    /// document not open.
    pub fn require_sync_receiver(
        &self,
        doc_id: &str,
        layer: Option<&str>,
    ) -> Result<(), EngineError> {
        let key = match layer {
            Some(layer) => SessionKey::layer(doc_id, layer),
            None => SessionKey::document(doc_id),
        };
        let session = self.sessions.session(&key)?;
        session.require(DocCapability::DocAnnotateModify)?;
        session.require(DocCapability::DocAnnotateImport)
    }

    /// [`Host::call`] with the envelope filled in ([`Host::fill_envelope`]).
    /// A request that is not JSON goes as it came, for [`Host::call`] to
    /// refuse. Not for wire bindings; Task 13 deletes it with
    /// [`Host::fill_envelope`].
    #[doc(hidden)]
    pub fn call_filled(&mut self, request: &str, payloads: Payloads) -> HostResponse {
        match serde_json::from_str::<serde_json::Value>(request) {
            Ok(mut parsed) => {
                self.fill_envelope(&mut parsed);
                self.call(&parsed.to_string(), payloads)
            }
            Err(_) => self.call(request, payloads),
        }
    }

    /// Handle one request.
    ///
    /// Never returns an `Err`: a failure is a response with an `error`
    /// field, because the binding on the other side has one channel and a
    /// host that got no response at all could not tell a refused operation
    /// from a crashed engine.
    pub fn call(&mut self, request: &str, payloads: Payloads) -> HostResponse {
        self.call_with_cancel(request, payloads, &CancelToken::never())
    }

    /// Handles a request using the caller's cooperative cancellation flag.
    pub fn call_with_cancel(
        &mut self,
        request: &str,
        payloads: Payloads,
        cancel: &CancelToken,
    ) -> HostResponse {
        Self::respond(self.route(request, payloads, cancel))
    }

    fn respond(routed: Result<HostResponse, EngineError>) -> HostResponse {
        match routed {
            Ok(response) => response,
            Err(error) => HostResponse {
                json: serde_json::to_string(&Envelope {
                    result: None,
                    error: Some(&error),
                    event: None,
                    checkpoint: None,
                })
                .unwrap_or_else(|_| {
                    // A serializer that cannot write an error has left
                    // the host with nothing to report, so this is the
                    // one place that hand-builds JSON.
                    String::from(r#"{"error":{"code":"Unknown","message":"unserializable"}}"#)
                }),
                payloads: Vec::new(),
            },
        }
    }

    fn route(
        &mut self,
        request: &str,
        payloads: Payloads,
        cancel: &CancelToken,
    ) -> Result<HostResponse, EngineError> {
        let header: RequestHeader = serde_json::from_str(request).map_err(|e| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("the request is not a wire envelope: {e}"),
            )
        })?;
        let body: serde_json::Value = serde_json::from_str(request)
            .map_err(|e| EngineError::with_message(EngineErrorCode::WireFormat, format!("{e}")))?;
        // The residency's idle timer would have fired between calls.
        self.sessions.residency().borrow_mut().tick();
        // `WorkerHost.run`: a write that changes content closes the pages it
        // may change before it runs and after, done or refused, so no change
        // meets a page parsed before it (`pageEffectOf`).
        let effect = PageEffect::of(&header.kind);
        self.close_pages_changed_by(&header, effect);
        let routed = self.route_job(&header, body, payloads, cancel);
        self.close_pages_changed_by(&header, effect);
        routed
    }

    /// [`Host::route`] once the pages a job may change are closed.
    fn route_job(
        &mut self,
        header: &RequestHeader,
        mut body: serde_json::Value,
        payloads: Payloads,
        cancel: &CancelToken,
    ) -> Result<HostResponse, EngineError> {
        // Read so that a malformed envelope is refused before any arm runs.
        let job = JobEnvelope::parse(&header.kind, &body)?;

        // `pageSpaceBoundary`: the places a caller sent in page space
        // convert to the file's coordinates before the handler runs, and the
        // places in its answer convert back after. A kind the wire does not
        // have reaches its arm as it came, and the arm refuses it.
        let kind = crate::page_space::boundary::WireKind::of(&header.kind);
        let key = header.doc_id.is_some().then(|| header.key()).transpose()?;
        if let Some(kind) = kind {
            let mut box_of = crate::page_space::boundary::session_boxes(
                &self.sessions,
                key.clone(),
                &header.kind,
            );
            crate::page_space::boundary::request_in_file_space(kind, &mut body, &mut box_of)?;
        }
        self.artifact_path = optional(&body, "artifactPath")?;
        // A storage-backed document whose write ends its claim answers
        // `checkpoint: null` (`tracking`).
        let tracking = self.tracking_checkpoints_of(header);
        let written = self.begin_write(header, &job, &body);
        let routed = written.and_then(|transacted| {
            let routed = self
                .before_write(header, &body, cancel)
                .and_then(|()| self.route_wire(header, &body, payloads, cancel));
            self.end_write(transacted.as_ref(), routed)
        });
        self.write_ended(header);
        self.artifact_path = None;
        let mut reply = routed?;
        if tracking.is_some_and(|tracker| !tracker.borrow().tracking_checkpoints()) {
            reply.checkpoint = Some(None);
        }
        let reply = match kind {
            Some(kind) => {
                let mut box_of =
                    crate::page_space::boundary::session_boxes(&self.sessions, key, &header.kind);
                crate::page_space::boundary::result_in_page_space(kind, &body, reply, &mut box_of)?
            }
            None => reply,
        };
        Ok(reply.print())
    }

    /// The sync of the open session a write changes, when it counts what
    /// storage holds (`writtenSync.trackingCheckpoints` before the job): any
    /// `write` or `contentWrite` (`sessionWrittenBy`).
    fn tracking_checkpoints_of(
        &self,
        header: &RequestHeader,
    ) -> Option<std::rc::Rc<std::cell::RefCell<crate::features::sync::SyncTracker>>> {
        if !matches!(
            RequestEffect::of(&header.kind),
            Some(RequestEffect::Write | RequestEffect::ContentWrite)
        ) {
            return None;
        }
        let session = self.sessions.session(&header.key().ok()?).ok()?;
        if !session.is_open() {
            return None;
        }
        session.sync_tracker().filter(|tracker| tracker.borrow().tracking_checkpoints()).cloned()
    }

    /// `closePagesChangedBy`: closes the pages a job of `effect` may change,
    /// those no job holds. A content write closes its document's; a runtime
    /// write (fonts) every document's.
    fn close_pages_changed_by(&self, header: &RequestHeader, effect: PageEffect) {
        match effect {
            PageEffect::Runtime => self.sessions.residency().borrow_mut().close_idle(),
            PageEffect::Document => {
                if let Ok(key) = header.key()
                    && let Ok(session) = self.sessions.session(&key)
                    && let Some(pool) = session.page_pool()
                {
                    pool.close_idle();
                }
            }
            PageEffect::None => {}
        }
    }

    /// `WorkerHost.run`, before the arm: a write to an open session runs as
    /// one layer transaction under its request's `opId`. A
    /// parked signing refuses the write before anything else; then the
    /// transaction opens, and the write's own objects go at or above the
    /// floor its caller set, so the layer's last object number is raised to
    /// just below it. Answers the session the transaction is open on; a
    /// write to no open session runs without one, and its arm refuses it.
    fn begin_write(
        &mut self,
        header: &RequestHeader,
        job: &JobEnvelope,
        body: &serde_json::Value,
    ) -> Result<Option<SessionKey>, EngineError> {
        if !TRANSACTED_KINDS.contains(&header.kind.as_str()) {
            return Ok(None);
        }
        let Ok(key) = header.key() else { return Ok(None) };
        if self.sessions.session(&key).is_err() {
            return Ok(None);
        }
        crate::features::signature::mutator::assert_no_pending_signing(
            self.sessions.session(&key)?,
        )?;
        let op_id = self.op_id_of(job)?;
        let session = self.sessions.session_mut(&key)?;
        session.begin_transaction(op_id)?;
        if let Some(floor) = job.object_number_floor
            && let Err(refused) = session.raise_last_object_number(floor.saturating_sub(1))
        {
            session.abort_transaction();
            return Err(refused);
        }
        // The sync a write's document keeps follows its transaction: a
        // dropped one puts the table back as the job found it. A write asked
        // for with no listener, or by a caller who could not listen (a
        // change carries what an export does), sends nothing.
        if let Some(sync) = session.sync_tracker().cloned() {
            let sends_nothing = body.get("syncSendsNothing")
                == Some(&serde_json::Value::Bool(true))
                || session.require(DocCapability::DocAnnotateRead).is_err()
                || session.require(DocCapability::DocDownload).is_err();
            let delivery_error = sync_delivery_error(session, &sync.borrow(), header, body)?;
            sync.borrow_mut().begin_job(sends_nothing, delivery_error);
        }
        Ok(Some(key))
    }

    /// `WorkerHost.run`, once the transaction is open: with
    /// `reportEveryFontChange`, the fonts before a session's first write are
    /// what the next one compares to (`sessionWrittenBy`: any `write` or
    /// `contentWrite` to an open session). Then a write to an open session
    /// starts from no missing characters (`writingSession`).
    fn before_write(
        &mut self,
        header: &RequestHeader,
        body: &serde_json::Value,
        cancel: &CancelToken,
    ) -> Result<(), EngineError> {
        let Ok(key) = header.key() else { return Ok(()) };
        let Ok(session) = self.sessions.session_mut(&key) else { return Ok(()) };
        if !session.is_open() {
            return Ok(());
        }
        let written = matches!(
            RequestEffect::of(&header.kind),
            Some(RequestEffect::Write | RequestEffect::ContentWrite)
        );
        if self.report_every_font_change && written {
            crate::features::fonts::document::track_font_changes(session)?;
        }
        // The sync's keys of each page the write can change are read before
        // it runs, while the page is as the file was opened: unnoted, so they
        // stay read when it is dropped. No other page is read until the job
        // ends.
        if written && let Some(sync) = session.sync_tracker().cloned() {
            let pages = crate::features::sync::pages_written_by(&header.kind, body);
            sync.borrow_mut().before_write(session, &pages, cancel)?;
        }
        if TRANSACTED_KINDS.contains(&header.kind.as_str()) {
            crate::features::changes::applier::clear_missing_characters(session);
        }
        Ok(())
    }

    /// `WorkerHost.run`, after the arm: a write that is done but saved
    /// nothing (it had nothing to do) commits here; any refusal aborts the
    /// transaction, leaving the document as it was. A write that committed
    /// before its artifact was saved stays committed whatever followed. The
    /// change a write staged is kept once its transaction commits, or kept
    /// as the refusal that failed it (`settleChange`).
    fn end_write(
        &mut self,
        transacted: Option<&SessionKey>,
        routed: Result<Reply, EngineError>,
    ) -> Result<Reply, EngineError> {
        let Some(session) = transacted.and_then(|key| self.sessions.entry_mut(key)) else {
            return routed;
        };
        let sync = session.sync_tracker().cloned();
        // What the job changes in storage, read once it committed. Even a
        // settlement with no PDF writes can remove a submission.
        let mut checkpoint = None;
        let committed = routed.and_then(|response| {
            if session.in_transaction() {
                session.commit_transaction()?;
            }
            checkpoint = sync.as_ref().and_then(|sync| sync.borrow().checkpoint_changes());
            Ok(response)
        });
        // A write committed before a failure stays written; its table stays
        // with it.
        match committed {
            Ok(mut response) => {
                if let Some(sync) = sync {
                    sync.borrow_mut().end_job(true);
                }
                response.checkpoint = checkpoint.map(Some);
                Ok(response)
            }
            Err(mut refused) => {
                let dropped = session.in_transaction();
                // A failure after the native commit cannot be retried on
                // this PDF. Never expose its changed state under the
                // previous stored generation.
                let uncertain = !dropped
                    && (checkpoint.is_some()
                        || sync
                            .as_ref()
                            .is_some_and(|sync| sync.borrow().has_checkpoint_changes()));
                // A failed commit can itself be a refusal a retry must get
                // again, such as a full layer (`settleChange`).
                session.settle_change(Some(&refused));
                session.abort_transaction();
                if let Some(sync) = sync {
                    sync.borrow_mut().end_job(!dropped);
                }
                if uncertain {
                    refused.details = Some(
                        serde_json::json!({ "reason": "recovery-required", "outcome": "worker" }),
                    );
                }
                Err(refused)
            }
        }
    }

    /// The write job ended, done or failed (`writeEnded`): the sync reads
    /// pages again.
    fn write_ended(&self, header: &RequestHeader) {
        if let Ok(key) = header.key()
            && let Ok(session) = self.sessions.session(&key)
            && let Some(sync) = session.sync_tracker()
        {
            sync.borrow().write_ended();
        }
    }

    /// The wire's kinds, in the file's coordinates: [`Host::route`] has
    /// converted the request and converts the answer.
    fn route_wire(
        &mut self,
        header: &RequestHeader,
        body: &serde_json::Value,
        payloads: Payloads,
        cancel: &CancelToken,
    ) -> Result<Reply, EngineError> {
        let result = match header.kind.as_str() {
            "open.fatMem" => self.open_fat_memory(header, body, payloads)?,
            "open.layerMemBase" | "open.layerFileBase" => {
                self.open_layer(header, body, payloads)?
            }
            "close" => self.close_document(header)?,
            "layer.close" => self.close_layer(header)?,
            // `WorkerHost.receive`: bookkeeping, taken on arrival and never
            // answered, so a session that is not open ignores it. This entry
            // answers every call, so it answers `null`, which a host drops.
            "pages.workingSet" => {
                self.set_working_set(header, body);
                serde_json::Value::Null
            }
            "shutdown" => {
                self.sessions.shutdown();
                serde_json::Value::Null
            }
            // A cancellation, not an operation. It names the job to stop
            // rather than a document, and it answers whether there was one
            // to stop: a host that aborted a job which had already finished
            // must not report it as cancelled.
            "abort" => {
                let job_id: JobId = field(body, "jobId")?;
                serde_json::json!({ "aborted": self.sessions.abort(&job_id.to_string()) })
            }
            // Fonts belong to the library, not to a document, so these five
            // route before a session is resolved. A document id on one of
            // them would be a lie about the scope of the change.
            //
            // `WorkerHost.handleFontsRegister`: the bytes are payload 0, and
            // `italic` is the C API's number (-1 infer, 0, 1), not a bool.
            // The answer is the key and what the runtime resolved for it;
            // the native id never leaves.
            "fonts.register" => {
                let key = string_field(body, "fontKey")?;
                let fonts = self.fonts()?;
                let description = pdfium::FontDescription {
                    family_name: string_field(body, "familyName")?,
                    weight: field(body, "weight")?,
                    italic: crate::features::fonts::italic_from_wire(field(body, "italic")?),
                };
                let data = payload(&payloads, 0, "the font file")?;
                // `builtIn`: one of the fallback fonts the engine adds on its
                // own; absent for the app's.
                let built_in = body.get("builtIn").and_then(serde_json::Value::as_bool);
                fonts.register_marked(
                    key.clone(),
                    &description,
                    data,
                    built_in.unwrap_or(false),
                )?;
                let identity = fonts.identity_info(&key)?;
                serde_json::json!({ "fontKey": key, "identity": identity })
            }
            // `fonts.addFallback`, `fonts.clearFallbacks` and `fonts.clear`
            // answer nothing but their tag, which this wire spells as a null
            // result (as `document.setFontSettings` does).
            "fonts.addFallback" => {
                let key = string_field(body, "fontKey")?;
                // The TypeScript worker passes `req.tier` through unchecked.
                // Absent takes `FontRegistrar.addFallback`'s default, the host's
                // own tier; anything else is the JavaScript value it was, which
                // the registry coerces as the WebAssembly call does. `null` is
                // not absent there: a default parameter covers only undefined.
                let tier = match body.get("tier") {
                    None => crate::features::fonts::fallback_tier::OWN,
                    given => crate::js_number::to_number(given),
                };
                self.fonts()?.add_fallback_in_tier(&key, tier)?;
                // `WorkerHost.handleFontsAddFallback` answers no payload.
                serde_json::Value::Null
            }
            "fonts.clearFallbacks" => {
                self.fonts()?.clear_fallbacks();
                serde_json::Value::Null
            }
            // `WorkerHost.handleFontsAuthorizeEditing`.
            "fonts.authorizeEditing" => {
                let key = string_field(body, "fontKey")?;
                let identity = self.fonts()?.authorize_editing(&key)?;
                serde_json::json!({ "identity": identity })
            }
            "fonts.clear" => {
                self.fonts()?.clear()?;
                serde_json::Value::Null
            }
            // `{ tag: 'fonts.list', engineFonts, fallbacks }`: the engine's
            // fonts as a font list takes them, and the fallback order.
            "fonts.list" => {
                let fonts = self.fonts()?;
                serde_json::json!({
                    "engineFonts": value(&fonts.engine_font_facts())?,
                    "fallbacks": fonts.fallback_order(),
                })
            }
            // `WorkerHost.handleFontsProgram`: `{ tag, bytes }`, the bytes
            // payload 0. `NotFound` for a font not served.
            "fonts.program" => {
                let sha256 = string_field(body, "sha256")?;
                let bytes = self.fonts()?.served_program(&sha256)?;
                return Ok(payload_response(
                    serde_json::json!({ "bytes": { "payload": 0 } }),
                    bytes,
                ));
            }
            // Both take a path and no session: the point of a probe is to
            // decide whether opening is worth attempting at all.
            "document.probeSecurityFile" => {
                let path = string_field(body, "path")?;
                let password: Option<String> = optional(body, "password")?;
                let probe = self.sessions.probe_security_file(
                    std::path::Path::new(&path),
                    password.as_deref(),
                    self.clock.as_ref(),
                )?;
                // `{ tag: 'document.probeSecurityFile', security }`
                // (`WorkerHost.handleDocumentProbeSecurityFile`).
                serde_json::json!({ "security": value(&probe)? })
            }
            "document.renderPageFile" | "document.renderPageFileEncoded" => {
                let path = string_field(body, "path")?;
                let password: Option<String> = optional(body, "password")?;
                let page_index: u32 = field(body, "pageIndex")?;
                // Page space: no session carried this document to the
                // boundary, so `render_page_file` converts the target on the
                // page it opens.
                let options: crate::features::render::raster::RenderOptions<crate::geom::PageRect> =
                    optional(body, "options")?.unwrap_or_default();
                let rendered = crate::features::server::render_page_file(
                    &pdfium::Library::acquire(),
                    std::path::Path::new(&path),
                    password.as_deref(),
                    page_index,
                    &options,
                    cancel,
                )?;
                // The rendered index's durable identity and the file's page
                // count ride beside the image, as `WorkerHost` answers them:
                // a caller that asked for page zero by index learns which
                // page that was.
                let page = crate::identity::PageRef::new(rendered.page_object_number);
                let page_count = rendered.page_count;
                // `{tag, page, pageCount, raster | image}`
                // (`handleDocumentRenderPageFile`, `encodeRendered`), the
                // pixels or the image's bytes payload 0.
                let mut answer = serde_json::json!({});
                let payload = if header.kind == "document.renderPageFile" {
                    answer["raster"] = raster_json(&rendered.raster, 0);
                    rendered.raster.rgba
                } else {
                    let encode: crate::features::server::RenderEncode = field(body, "encode")?;
                    let encoded = crate::features::server::encode_raster(
                        self.encoder.as_deref(),
                        &rendered.raster,
                        &encode,
                        cancel,
                    )?;
                    answer["image"] = encoded_json(&encoded, 0);
                    encoded.bytes
                };
                answer["page"] = value(&page)?;
                answer["pageCount"] = page_count.into();
                return Ok(Reply::new(answer, vec![payload]));
            }
            // `WorkerHost.handleSignaturesFinalizeCandidate`: session-less,
            // like `document.renderPageFile`. The candidate file is the
            // caller's, patched in place and read back through a document
            // that is never registered as a session.
            "signatures.finalizeCandidate" => {
                let input: crate::features::signature::mutator::FinalizeCandidateInput =
                    Deserialize::deserialize(body).map_err(|e| {
                        EngineError::with_message(
                            EngineErrorCode::WireFormat,
                            format!("signatures.finalizeCandidate is not the shape it takes: {e}"),
                        )
                    })?;
                let cms = payload(&payloads, 0, "the CMS")?;
                value(&crate::features::signature::mutator::finalize_candidate(&input, cms)?)?
            }
            _ => return self.route_session(header, body, payloads, cancel),
        };
        Ok(ok(result))
    }

    /// Everything that acts on an already-open session.
    ///
    /// Resolved per arm rather than once at the top, because the operations
    /// need different things: a read takes the document, a search and an
    /// extract take the session mutably for their own bookkeeping, and a
    /// per-page read takes a page the session opens and closes.
    ///
    /// The argument KEYS are the wire's, not this crate's.
    /// `tooling/engine-conformance/vectors/wire/requests.json` records what
    /// each kind carries, read off the TypeScript union by the compiler, and
    /// `tests/wire_contract.rs` replays it. A dispatcher is the one place
    /// where a misspelled key compiles and then silently reports a missing
    /// argument, so the spelling is pinned rather than reviewed.
    fn route_session(
        &mut self,
        header: &RequestHeader,
        body: &serde_json::Value,
        mut payloads: Payloads,
        cancel: &CancelToken,
    ) -> Result<Reply, EngineError> {
        use crate::features as f;

        let key = header.key()?;
        match header.kind.as_str() {
            // ── Document reads ────────────────────────────────────────
            // `{ tag: 'metadata.read', metadata }` and `{ tag:
            // 'metadata.readCustom', custom }`, without their tags.
            "metadata.read" => {
                let d = self.document(&key)?;
                let metadata = f::metadata::read_metadata(d, cancel)?;
                Ok(ok(serde_json::json!({ "metadata": value(&metadata)? })))
            }
            "metadata.readCustom" => {
                let d = self.document(&key)?;
                let custom = f::metadata::read_custom_metadata(d, cancel)?;
                Ok(ok(serde_json::json!({ "custom": value(&custom)? })))
            }
            "pages.list" => {
                let d = self.document(&key)?;
                Ok(ok(value(&f::pages::list_pages(d, cancel)?)?))
            }
            // `{ tag: 'actions.read', snapshot }`, without its tag.
            "actions.read" => {
                let d = self.document(&key)?;
                let snapshot = f::actions::document::read_document_actions(d, cancel)?;
                Ok(ok(serde_json::json!({ "snapshot": value(&snapshot)? })))
            }
            // `WorkerHost.handleOutlineRead`: every item, depth first, no
            // page loaded. Answers `{ outline }`, the payload
            // `{ tag: 'outline.read', outline }` without its tag.
            "outline.read" => {
                let d = self.document(&key)?;
                let outline = f::outline::read::read_outline(d, cancel)?;
                Ok(ok(serde_json::json!({ "outline": value(&outline)? })))
            }
            "annotations.list" => {
                let pages = match body.get("pages") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(_) => Some(pages_field(body)?),
                };
                let owned = self.sessions.session(&key)?.document()?;
                let list =
                    f::annotation::read::list::list_annotations(owned, pages.as_deref(), cancel)?;
                Ok(ok(value(&list)?))
            }
            "forms.list" => {
                let session = self.sessions.session(&key)?;
                let locks = session.field_locks();
                let d = session.document()?.document();
                let model = d.form_model().ok_or_else(form_model_missing)?;
                let form = f::forms::widgets::read_form(d, &model, locks.as_deref(), cancel)?;
                Ok(ok(value(&form)?))
            }
            // `WorkerHost.handleFormsExport`: the fields a selection takes,
            // as a bundle in page space (7f0b73a3c, which removed FDF and
            // XFDF). A read; the bundle answers as `{ bundle }`, each
            // resource a payload.
            "forms.export" => {
                let selection: f::transfer::form_export::FormExportSelection =
                    field(body, "selection")?;
                let limits: f::transfer::BundleLimits =
                    optional(body, "limits")?.unwrap_or_default();
                let bundle = f::forms::transfer::export_form(
                    self.sessions.session(&key)?,
                    &selection,
                    &limits,
                    cancel,
                )?;
                Ok(bundle_response(bundle))
            }
            // `WorkerHost.handleAnnotationsExport`: the annotations a
            // selection takes and the bytes beside them, as one bundle. A
            // read.
            "annotations.export" => {
                let selection: f::transfer::export_selection::AnnotationExportSelection =
                    field(body, "selection")?;
                let limits: f::transfer::BundleLimits =
                    optional(body, "limits")?.unwrap_or_default();
                let bundle = f::annotation::transfer::export_annotations(
                    self.sessions.session(&key)?,
                    &selection,
                    &limits,
                    cancel,
                )?;
                Ok(bundle_response(bundle))
            }
            // `AttachmentList`, `{ tag: 'attachments.list'; attachments }`
            // without its tag (a9434c0e2).
            "attachments.list" => {
                let d = self.document(&key)?;
                let attachments = f::files::attachments::list_attachments(d, cancel)?;
                Ok(ok(serde_json::json!({ "attachments": value(&attachments)? })))
            }
            "pieceInfo.read" | "pieceInfo.applications" => {
                let holder = piece_info_holder(body)?;
                let d = self.document(&key)?;
                if header.kind == "pieceInfo.applications" {
                    let apps =
                        f::files::piece_info::read_piece_info_applications(d, holder, cancel)?;
                    return Ok(ok(value(&apps)?));
                }
                let application = string_field(body, "application")?;
                let snapshot =
                    f::files::piece_info::read_piece_info(d, holder, &application, cancel)?;
                Ok(ok(value(&snapshot)?))
            }

            // ── Signatures (reads) ───────────────────────────────────
            "signatures.list" => {
                self.sessions.session(&key)?.require(DocCapability::DocFormsRead)?;
                // The working copy: the unsaved state as one more revision
                // over the loaded bytes. The same as the loaded bytes when
                // nothing is unsaved.
                let working_copy: bool = optional(body, "workingCopy")?.unwrap_or(false);
                let snapshot = if working_copy {
                    let session = self.sessions.session(&key)?;
                    f::signature::analyzer::read_working_copy_snapshot(session)?
                } else {
                    f::signature::reader::read_snapshot(self.document(&key)?)?
                };
                // `{ tag: 'signatures.list', snapshot }`.
                Ok(ok(serde_json::json!({ "snapshot": value(&snapshot)? })))
            }
            // ── Signatures (writes) ──────────────────────────────────
            // `WorkerHost.handleSignaturesPrepare`: the field must be the
            // request authority's to sign.
            // Answers `{ result }`, the digest a payload its `digest` names.
            "signatures.prepare" => {
                // `LocalDocumentSignaturesService.prepare`'s order: the gate,
                // which reads only whether `input.field` and `input.certify`
                // are truthy, then the notice's `opId`, then the request the
                // worker parses. A refusal draws nothing; a malformed request
                // the gate lets through has drawn its `opId`; a draw that
                // fails parks nothing. With no `input` at all, TypeScript
                // throws reading `input.field`, before the gate.
                let Some(raw) = body.get("input").filter(|input| !input.is_null()) else {
                    return Err(EngineError::with_message(
                        EngineErrorCode::WireFormat,
                        "the request has no 'input'",
                    ));
                };
                let names_field = raw.get("field").is_some_and(js_truthy);
                let certifies = raw.get("certify").is_some_and(js_truthy);
                let session = self.sessions.session(&key)?;
                // Signing puts the document on new bytes: the server's
                // outstanding answers would have no base left
                // (`handleSignaturesPrepare`).
                if let Some(sync) = session.sync_tracker() {
                    sync.borrow().assert_no_pending()?;
                }
                // A timestamp with no field gets one made for it, which takes
                // the right to sign the document itself (ba5f54d5f).
                if names_field {
                    require_some_signing(session)?;
                } else {
                    session.require(DocCapability::DocSign)?;
                }
                if certifies {
                    session.require(DocCapability::DocSignCertify)?;
                }
                let op_id = self.notice_op_id(body)?;
                let input: f::signature::mutator::SignaturePrepareInput = field(body, "input")?;
                let job = JobEnvelope::parse(&header.kind, body)?;
                let authority = job.change_authority()?;
                // The mark in the spelling its caller chose (fcb69611f).
                let mark = match &input.appearance {
                    Some(appearance) => Some(f::signature::mutator::MarkBytes {
                        bytes: resource_payload(appearance.resource(), &payloads)?,
                        declared_pdf: matches!(
                            appearance,
                            f::changes::op::SignatureAppearance::Pdf(_)
                        ),
                    }),
                    None => None,
                };
                let signing_id = self.ids.next_uuid_v4()?;
                let (prepared, digest) =
                    f::signature::mutator::prepare(session, &input, mark, signing_id, &authority)?;
                let mut prepared = value(&prepared)?;
                prepared["digest"] = serde_json::json!({ "payload": 0 });
                // `LocalDocumentSignaturesService.prepare` publishes the
                // parked candidate beside the field: the one the call named,
                // or the one the engine made for a timestamp.
                let named = match &input.field {
                    Some(named) => value(named)?,
                    None => prepared.get("field").cloned().ok_or_else(|| {
                        EngineError::with_message(
                            EngineErrorCode::Unknown,
                            "the prepared signing names no field",
                        )
                    })?,
                };
                let mut fields = prepared.clone();
                if let Some(fields) = fields.as_object_mut() {
                    fields.remove("field");
                }
                let notice = crate::session::save::DocumentEventInit::SignaturesPrepared {
                    field: named,
                    prepared: fields,
                };
                // `{ tag: 'signatures.prepare', result, fieldObjectNumber }`
                // (ba5f54d5f).
                let field_object_number =
                    self.sessions.session(&key)?.signing().borrow().pending_field_object_number();
                let answer = serde_json::json!({
                    "result": prepared,
                    "fieldObjectNumber": field_object_number,
                });
                self.answer_with_notice(&key, &op_id, answer, notice, vec![digest])
            }
            // `WorkerHost.handleSignaturesComplete`: under the request's
            // `opId`, final and never undoable, the field still the
            // authority's to sign.
            "signatures.complete" => {
                let input: f::signature::mutator::SignatureCompleteInput = field(body, "input")?;
                let cms = payload(&payloads, 0, "the CMS")?;
                let job = JobEnvelope::parse(&header.kind, body)?;
                let op_id = self.op_id_of(&job)?;
                let session = self.sessions.session_mut(&key)?;
                require_some_signing(session)?;
                // A replay of an earlier completion installs nothing.
                let installs =
                    session.signing().borrow().pending_id() == Some(input.signing_id.as_str());
                if installs && let Some(sync) = session.sync_tracker() {
                    sync.borrow().assert_no_pending()?;
                }
                let authority = job.change_authority()?;
                let result =
                    f::signature::mutator::complete(session, &input, cms, &op_id, &authority)?;
                let result = value(&result)?;
                if result["status"] == "already-completed" {
                    return Ok(ok(serde_json::json!({
                        "result": result,
                        "mutationSequence": session.mutation_sequence(),
                    })));
                }
                // The session is on new bytes: its sync starts over on them.
                if let Some(sync) = session.sync_tracker() {
                    sync.borrow_mut().start_over();
                }
                let mut event = result.clone();
                event["signingId"] = serde_json::json!(input.signing_id);
                self.finish_with(
                    &key,
                    &op_id,
                    crate::session::save::DocumentEventInit::SignaturesCompleted(event),
                    result,
                )
            }
            // `WorkerHost.handleSignaturesCancel`: a session effect, not a
            // write. Answers `{ result }`; a cancel that discarded a
            // candidate also publishes its notice.
            "signatures.cancel" => {
                // The gate, the notice's `opId`, then the request, as for a
                // prepare (`LocalDocumentSignaturesService.cancel`).
                let session = self.sessions.session(&key)?;
                require_some_signing(session)?;
                let op_id = self.notice_op_id(body)?;
                let signing_id = string_field(body, "signingId")?;
                let result = f::signature::mutator::cancel(session, &signing_id);
                let cancelled = result.status == f::signature::mutator::CancelStatus::Cancelled;
                let answer = serde_json::json!({ "result": value(&result)? });
                if !cancelled {
                    return Ok(ok(answer));
                }
                let notice =
                    crate::session::save::DocumentEventInit::SignaturesCancelled { signing_id };
                self.answer_with_notice(&key, &op_id, answer, notice, Vec::new())
            }
            // `WorkerHost.handleFormsSetSignatureAppearance`: a one-op
            // change under the request's authority. The mark is the field's
            // signer's to place: the session must be able to sign some field
            // (`beginFieldWrite('sign')`: `doc.sign` or a `fields:sign`
            // scope), and the op checks the field's group (ceeb36bae), never
            // `doc.forms.fill`. The request carries `appearance` (the mark's
            // payload, or `null` to take the mark out) or `pdf` (a PDF only),
            // `signatureAppearanceOfRequest` (fcb69611f).
            "forms.setSignatureAppearance" => {
                require_some_signing(self.sessions.session(&key)?)?;
                let reference: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let mut appearance = signature_appearance_of_request(body)?;
                if let Some(appearance) = &mut appearance {
                    appearance.resolve(&std::mem::take(&mut payloads))?;
                }
                let op = f::changes::op::ChangeOp::FormsSetSignatureAppearance {
                    field: reference,
                    appearance,
                };
                self.field_verb(&key, &header.kind, body, op, true, cancel)
            }
            // `LocalDocumentSignaturesService.getValidationInfo` gated by
            // `doc.forms.read`, then `WorkerHost.handleSignaturesValidationInfo`
            // (67ed292a6): the store as the document holds it now, each entry
            // a payload, the certificates first, then the OCSP responses,
            // then the CRLs. The read fails with `PayloadTooLarge` if any one
            // kind has more than 2,000 entries.
            "signatures.validationInfo" => {
                let session = self.sessions.session(&key)?;
                session.require(DocCapability::DocFormsRead)?;
                let info = f::signature::validation_info::read(session)?;
                let mut payloads = Vec::new();
                let mut answer = serde_json::Map::new();
                for kind in f::signature::validation_info::VALIDATION_INFO_KINDS {
                    let list: Vec<serde_json::Value> = info
                        .get(kind)
                        .iter()
                        .map(|entry| {
                            payloads.push(entry.clone());
                            serde_json::json!({ "payload": payloads.len() - 1 })
                        })
                        .collect();
                    answer.insert(kind.as_str().into(), serde_json::Value::Array(list));
                }
                Ok(Reply::new(serde_json::Value::Object(answer), payloads))
            }
            // `LocalDocumentSignaturesService.addValidationInfo` gated by
            // `doc.sign`, its lists each an array of byte arrays (here each
            // entry a payload), then `WorkerHost.handleSignaturesAddValidationInfo`
            // (67ed292a6) under the request's `opId`: a write that stored
            // nothing is not finished as a mutation and publishes nothing;
            // one that stored something publishes
            // `signatures.validationInfoAdded`. Never undoable. If the store
            // has or would have more than 2,000 entries of any one kind after
            // deduplication, the whole write fails with `PayloadTooLarge`.
            "signatures.addValidationInfo" => {
                self.sessions.session(&key)?.require(DocCapability::DocSign)?;
                let job = JobEnvelope::parse(&header.kind, body)?;
                let op_id = self.op_id_of(&job)?;
                let input = validation_info_input(body, &payloads)?;
                let result = f::signature::validation_info::add(
                    self.sessions.session(&key)?,
                    &input,
                    cancel,
                )?;
                let wrote = result.added.any();
                let result = value(&result)?;
                if !wrote {
                    return Ok(ok(serde_json::json!({ "result": result })));
                }
                self.finish(
                    &key,
                    &op_id,
                    crate::session::save::DocumentEventInit::SignaturesValidationInfoAdded(result),
                )
            }
            "signatures.analyze" => {
                self.sessions.session(&key)?.require(DocCapability::DocFormsRead)?;
                let input: f::signature::analysis::types::AnalyzeInput = field(body, "input")?;
                let session = self.sessions.session(&key)?;
                let analysis = f::signature::analyzer::analyze(session, &input)?;
                // `{ tag: 'signatures.analyze', analysis }`.
                Ok(ok(serde_json::json!({ "analysis": value(&analysis)? })))
            }
            // `{ tag: 'signatures.contents', bytes }`, the bytes payload 0.
            "signatures.contents" => {
                self.sessions.session(&key)?.require(DocCapability::DocFormsRead)?;
                let target: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let d = self.document(&key)?;
                let bytes = f::signature::reader::read_contents(d, &target)?;
                Ok(payload_response(serde_json::json!({ "bytes": { "payload": 0 } }), bytes))
            }
            // `{ tag: 'signatures.digest', digest }`, the digest payload 0.
            "signatures.digest" => {
                self.sessions.session(&key)?.require(DocCapability::DocFormsRead)?;
                let target: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let algorithm: f::signature::types::DigestAlgorithm = field(body, "algorithm")?;
                let d = self.document(&key)?;
                let digest = f::signature::reader::digest(d, &target, algorithm)?;
                Ok(payload_response(serde_json::json!({ "digest": { "payload": 0 } }), digest))
            }
            // `{ tag: 'signatures.revisionBytes', bytes, size }`, the bytes
            // payload 0.
            "signatures.revisionBytes" => {
                self.sessions.session(&key)?.require(DocCapability::DocDownload)?;
                let index: u32 = field(body, "revisionIndex")?;
                let d = self.document(&key)?;
                let bytes = f::signature::reader::revision_bytes(d, index)?;
                let answer = serde_json::json!({ "bytes": { "payload": 0 }, "size": bytes.len() });
                Ok(payload_response(answer, bytes))
            }
            // `{ tag: 'document.version'; version: BaseVersionInfo }`.
            "document.version" => {
                let session = self.sessions.session(&key)?;
                let version = f::signature::reader::version(session)?;
                Ok(ok(serde_json::json!({ "version": value(&version)? })))
            }
            // `{ tag: 'objectNumbers.reserve'; range: ObjectNumberRange }`.
            "objectNumbers.reserve" => {
                let count = object_number_count(body, "count")?;
                let range = self.sessions.session_mut(&key)?.reserve_object_numbers(count)?;
                Ok(ok(serde_json::json!({ "range": value(&range)? })))
            }
            // `WorkerHost.handleDocumentSetFontSettings`: session state on
            // the handle, never written to the file, so not a mutation.
            "document.setFontSettings" => {
                let policy: Option<String> = optional(body, "embeddingPolicy")?;
                let features: Option<bool> = optional(body, "typographicFeatures")?;
                let d = self.document(&key)?;
                f::fonts::apply_document_font_settings(d, policy.as_deref(), features)?;
                Ok(ok(serde_json::Value::Null))
            }
            // `WorkerHost.handleDocumentFontsList`: `{ tag, facts }`.
            "document.fonts.list" => {
                // Whoever listed them hears of every change from now on.
                f::fonts::document::track_font_changes(self.sessions.session_mut(&key)?)?;
                self.fonts()?;
                let fonts = self.fonts.as_ref().expect("just claimed");
                let document = self.sessions.session(&key)?.document()?.document();
                let facts = f::fonts::document::facts(document, fonts)?;
                Ok(ok(serde_json::json!({ "facts": value(&facts)? })))
            }
            // `WorkerHost.handleDocumentFontsResolve`: `{ tag, runs,
            // missingCharacters, facts }`, the facts read before the runs.
            "document.fonts.resolve" => {
                let annotation: Option<crate::identity::AnnotationRef> =
                    optional(body, "annotation")?;
                let runs = body
                    .get("runs")
                    .and_then(serde_json::Value::as_array)
                    .ok_or_else(|| {
                        EngineError::with_message(
                            EngineErrorCode::WireFormat,
                            "the 'document.fonts.resolve' request has no 'runs' array",
                        )
                    })?
                    .iter()
                    .map(f::fonts::document::FontResolveRun::from_wire)
                    .collect::<Result<Vec<_>, _>>()?;
                self.fonts()?;
                let fonts = self.fonts.as_ref().expect("just claimed");
                let owned = self.sessions.session(&key)?.document()?;
                let facts = f::fonts::document::facts(owned.document(), fonts)?;
                let resolution =
                    f::fonts::document::resolve(owned, fonts, annotation.as_ref(), &runs, &facts)?;
                Ok(ok(serde_json::json!({
                    "runs": value(&resolution.runs)?,
                    "missingCharacters": resolution.missing_characters,
                    "facts": value(&facts)?,
                })))
            }
            // `WorkerHost.handleDocumentFontsProgram`: `{ tag, covers,
            // ascent, descent, bytes }`, the bytes payload 0 for
            // `part: 'data'` and `null` otherwise.
            "document.fonts.program" => {
                let display_hash = string_field(body, "displaySha256")?;
                let part = string_field(body, "part")?;
                self.fonts()?;
                let fonts = self.fonts.as_ref().expect("just claimed");
                let document = self.sessions.session(&key)?.document()?.document();
                let (info, bytes) =
                    f::fonts::document::program(document, fonts, &display_hash, part == "data")?;
                let mut answer = value(&info)?;
                match bytes {
                    Some(bytes) => {
                        answer["bytes"] = serde_json::json!({ "payload": 0 });
                        Ok(payload_response(answer, bytes))
                    }
                    None => {
                        answer["bytes"] = serde_json::Value::Null;
                        Ok(ok(answer))
                    }
                }
            }

            // ── Per-page reads ────────────────────────────────────────
            "pages.text" => self
                .on_page(&key, body, |page| value(&f::text::reader::read_page_text(page, cancel)?)),
            "pages.geometry" => self
                .on_page(&key, body, |page| value(&f::geometry::read_page_geometry(page, cancel)?)),
            // `{page, viewports}`, the page as the request named it; the
            // boundary puts each viewport in page space on it.
            // `MeasureReader.viewports`: read from the page dictionary, so
            // no page is loaded (c7f8d75ff).
            "measure.viewports" => {
                let pon = page_field(body)?;
                let owned = self.sessions.session(&key)?.document()?;
                let index = owned.page_index(pon)?;
                let viewports = f::measure::read_viewports(owned.document(), index, cancel)?;
                Ok(ok(serde_json::json!({ "page": body.get("page"), "viewports": viewports })))
            }
            // The boundary has put `options.target` in the file's
            // coordinates, and puts the answer's `area` back in page space.
            "pages.render" | "pages.renderEncoded" => {
                let options = render_options(body)?;
                let rendered = self.on_page_raw(&key, body, |page| {
                    f::render::raster::render_page_area(page, &options, cancel)
                })?;
                if header.kind == "pages.render" {
                    // `{tag, page, area, raster}` (`handlePagesRender`), the
                    // pixels payload 0.
                    let answer = serde_json::json!({
                        "page": body.get("page").cloned().unwrap_or_default(),
                        "area": value(&rendered.area)?,
                        "raster": raster_json(&rendered.raster, 0),
                    });
                    return Ok(Reply::new(answer, vec![rendered.raster.rgba]));
                }
                let encode: f::server::RenderEncode = field(body, "encode")?;
                let encoded = f::server::encode_raster(
                    self.encoder.as_deref(),
                    &rendered.raster,
                    &encode,
                    cancel,
                )?;
                // `{tag, image}` (`encodeRendered`), the bytes payload 0.
                Ok(Reply::new(
                    serde_json::json!({ "image": encoded_json(&encoded, 0) }),
                    vec![encoded.bytes],
                ))
            }
            "annotations.renderAppearances" | "annotations.renderAppearancesEncoded" => {
                let family: f::annotation::appearance::AnnotationFamily = field(body, "family")?;
                let options: f::annotation::appearance::AppearanceRenderOptions =
                    optional(body, "options")?.unwrap_or_default();
                let page = page_field(body)?;
                let session = self.sessions.session(&key)?;
                let opened = session.acquire_page(page)?;
                let result = f::annotation::appearance::render_page_appearances(
                    session.document()?.document(),
                    &opened,
                    page,
                    family,
                    &options,
                    cancel,
                )?;
                // `AnnotationAppearancesResult`, each
                // appearance's pixels in their own payload, in the same
                // order. A page of stamps is tens of megabytes of RGBA, and
                // putting that through the JSON would be the single most
                // expensive thing this dispatcher does.
                let encode: Option<f::server::RenderEncode> = optional(body, "encode")?;
                let mut index = Vec::with_capacity(result.appearances.len());
                let mut payloads = Vec::with_capacity(result.appearances.len());
                for appearance in result.appearances {
                    let mut entry = serde_json::json!({
                        "ref": value(&appearance.annotation_ref)?,
                        "mode": value(&appearance.mode)?,
                        "state": appearance.state,
                        "rect": value(&appearance.rect)?,
                    });
                    match &encode {
                        None => {
                            entry["raster"] = raster_json(&appearance.raster, payloads.len());
                            payloads.push(appearance.raster.rgba);
                        }
                        Some(encode) => {
                            let image = f::server::encode_raster(
                                self.encoder.as_deref(),
                                &appearance.raster,
                                encode,
                                cancel,
                            )?;
                            entry["image"] = encoded_json(&image, payloads.len());
                            payloads.push(image.bytes);
                        }
                    }
                    index.push(entry);
                }
                // `{ tag, page, result: { page, appearances } }`: the page
                // as the request named it beside the reader's result.
                Ok(Reply::new(
                    serde_json::json!({
                        "page": body["page"],
                        "result": {
                            "page": crate::identity::PageRef::from(result.page),
                            "appearances": index,
                        },
                    }),
                    payloads,
                ))
            }
            "annotations.readAppearance" => {
                let page = page_field(body)?;
                let annotation_ref: crate::identity::AnnotationRef = field(body, "ref")?;
                let bytes = f::annotation::appearance::read_appearance(
                    self.sessions.session(&key)?,
                    page,
                    &annotation_ref,
                    cancel,
                )?;
                Ok(bytes_response(bytes))
            }
            "annotations.readFile" => {
                let page = page_field(body)?;
                let annotation_ref: crate::identity::AnnotationRef = field(body, "ref")?;
                let ceiling: Option<u64> = optional(body, "maxDecodedBytes")?;
                let owned = self.sessions.session(&key)?.document()?;
                let opened = owned.page(page)?;
                let found = f::annotation::write::resolve::resolve_annotation(
                    owned.document(),
                    crate::access::PageAccess::view(&opened),
                    &annotation_ref,
                )?;
                let file = f::files::attachments::read_annotation_file(&found, ceiling, cancel)?;
                Ok(attachment_response(file))
            }
            "attachments.readFile" => {
                let name = embedded_file_key(body)?;
                let ceiling: Option<u64> = optional(body, "maxDecodedBytes")?;
                let d = self.document(&key)?;
                let file = f::files::attachments::read_attachment_file(d, &name, ceiling, cancel)?;
                Ok(attachment_response(file))
            }

            // ── Session-scoped reads ──────────────────────────────────
            "search.query" => {
                let request: f::search::reader::SearchRequest = field(body, "request")?;
                let session = self.sessions.session_mut(&key)?;
                Ok(ok(value(&f::search::reader::search(session, &request, cancel)?)?))
            }
            // `WorkerHost.handlePagesExtract`: a read. `flatten` is what the
            // copy paints, already checked against the caller's rights
            // (`resolvePageExtract`); absent for a plain copy.
            "pages.extract" => {
                let pages = pages_field(body)?;
                let flatten: Option<f::extract::PageExtractFlatten> = optional(body, "flatten")?;
                let session = self.sessions.session_mut(&key)?;
                let bytes = f::extract::extract_pages(session, &pages, flatten.as_ref(), cancel)?;
                Ok(bytes_response(bytes))
            }
            "document.saveBuffer" => {
                let mode: f::save::SaveMode = field(body, "mode")?;
                let session = self.sessions.session(&key)?;
                assert_rewrite_keeps_signatures(session, mode)?;
                Ok(bytes_response(f::save::save_to_buffer(session, mode, cancel)?))
            }
            "document.saveLayerBuffer" => {
                // No argument: `WorkerHost.handleDocumentSaveLayerBuffer`
                // answers the layer artifact (`DocumentSaver.
                // saveLayerArtifact`), which names its base, never the raw
                // delta.
                let session = self.sessions.session(&key)?;
                let bytes = f::save::save_layer_to_buffer(
                    session,
                    f::save::LayerArtifactKind::Artifact,
                    cancel,
                )?;
                Ok(bytes_response(bytes))
            }
            "document.saveFile" => {
                let mode: f::save::SaveMode = field(body, "mode")?;
                let path = string_field(body, "path")?;
                let session = self.sessions.session(&key)?;
                assert_rewrite_keeps_signatures(session, mode)?;
                let bytes = f::save::save_to_buffer(session, mode, cancel)?;
                std::fs::write(&path, bytes).map_err(|e| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("writing '{path}' failed: {e}"),
                    )
                })?;
                // `{ tag: 'document.saveFile'; path }`.
                Ok(ok(serde_json::json!({ "path": path })))
            }
            "document.checkPasswordPermissions" => {
                let password = string_field(body, "password")?;
                // The one request a locked session accepts: on a parked
                // session, "check this password" loads the parked bytes with
                // it (`WorkerHost.handleDocumentCheckPasswordPermissions`).
                // A wrong one fails and leaves the session parked.
                let mode: crate::features::security::reader::PasswordMode =
                    optional(body, "mode")?.unwrap_or_default();
                // The user password opens the PDF even when the caller
                // requires the owner's: the check runs inside the unlock,
                // which parks the session again when it fails
                // (`unlockWith(password, verify)`).
                let unlocking = self.sessions.is_locked(&key);
                let clock = self.clock.as_ref();
                let probe = if unlocking {
                    self.sessions.unlock_parked_checked(&key, &password, |session| {
                        crate::features::security::reader::check_password(
                            session.document()?.document(),
                            &password,
                            mode,
                            clock,
                        )
                    })?
                } else {
                    self.sessions.check_password_permissions(&key, &password, mode, clock)?
                };
                // The unlock applies from the next call on: the file's
                // permission word is the one this password grants, every
                // permission for the owner's (`setPdfPermissions`).
                self.sessions.session_mut(&key)?.set_permission_word(probe.pdf_permissions_bits);
                let sync = self.locked_sync.remove(&key).filter(|_| unlocking);
                // `{ tag: 'document.checkPasswordPermissions', security,
                // protection, recoveryBase? }`: the protection beside the
                // probe, so a host that just unlocked knows what the
                // signatures forbid.
                let answered = self
                    .keep_unlocked_sync(&key, sync, probe.pdf_permissions_bits)
                    .and_then(|recovery_base| {
                        let mut answer = serde_json::json!({
                            "security": value(&probe)?,
                            "protection": self.protection_of(&key),
                        });
                        if let Some(base) = recovery_base {
                            answer["recoveryBase"] = value(&base)?;
                        }
                        Ok(ok(answer))
                    });
                // A wrong password never gets here. A failed restore must
                // leave no readable session.
                if answered.is_err() && unlocking {
                    self.dispose_session(&key);
                }
                answered
            }

            // ── Mutations ─────────────────────────────────────────────
            // `WorkerHost.handleMetadataUpdate` and `handleMetadataUpdateCustom`:
            // the single verb as a one-op change, so its `opId` undoes it and a
            // retry under it gets the first answer.
            "metadata.update" | "metadata.updateCustom" => {
                // Read as `document.apply` reads an op, so the patch keeps
                // its wire key order.
                let patch = body.get("patch").cloned().ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::WireFormat,
                        "the request has no 'patch'",
                    )
                })?;
                let op = f::changes::op::parse_op(
                    0,
                    &serde_json::json!({ "type": header.kind, "patch": patch }),
                )?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let item = self.apply_one(&key, &op_id, op, None, cancel)?;
                let event = item.events()?.into_iter().next().ok_or_else(|| {
                    EngineError::with_message(EngineErrorCode::Unknown, "a write published nothing")
                })?;
                let (result, sequence, mut events, written) =
                    self.finish_change(&key, &op_id, None, vec![event], strip_item(item)?)?;
                let mut answer = serde_json::json!({
                    "result": result,
                    "mutationSequence": sequence,
                });
                if let Some(event) = events.pop() {
                    answer["event"] = event;
                }
                Ok(written.respond(answer))
            }
            // `WorkerHost.handleDocumentApply`: one change, in page space both
            // ways, each op converting as it runs. The answer carries the
            // change's `events` beside it: this host's fold of main's
            // `LocalDocumentChanges.apply`, which publishes them
            // (`publishChange`) once the worker answers (see
            // `features::changes`, "Events"). Without an `authority` the
            // change acts for the session (see `JobEnvelope`).
            "document.apply" => {
                let job = JobEnvelope::parse(&header.kind, body)?;
                let raw = body.get("change").ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::WireFormat,
                        "the request has no 'change'",
                    )
                })?;
                f::changes::op::assert_no_import(raw)?;
                let mut change = f::changes::op::parse_change(raw)?;
                f::changes::op::resolve_payloads(&mut change, &payloads)?;
                let op_id = self.op_id_of(&job)?;
                let fingerprint = f::changes::fingerprint::change_fingerprint(
                    &f::changes::op::change_value(&change)?,
                );
                let undo_of = match &change {
                    f::changes::op::Change::UndoOf(undone) => Some(undone.clone()),
                    f::changes::op::Change::Ops(_) => None,
                };
                let session = self.sessions.session_mut(&key)?;
                let authority = job.change_authority()?;
                let answered = f::changes::transaction::run_change(
                    session,
                    &op_id,
                    fingerprint,
                    change,
                    &authority,
                    cancel,
                    f::changes::applier::ChangeServices {
                        clock: self.clock.as_ref(),
                        ids: self.ids.as_ref(),
                        fonts: self.fonts.as_ref(),
                        limits: f::transfer::limits::DEFAULT_BUNDLE_LIMITS,
                    },
                    f::changes::applier::ChangeSpace::Page,
                )?;
                let result = value(&answered.result)?;
                // A retry publishes nothing again, and a change that wrote
                // nothing needs no save.
                if answered.replayed || !answered.result.wrote() {
                    let session = self.sessions.session(&key)?;
                    return Ok(ok(serde_json::json!({
                        "result": result,
                        "replayed": answered.replayed,
                        "mutationSequence": session.mutation_sequence(),
                        "events": [],
                    })));
                }
                let mut events = Vec::new();
                for item in &answered.result.items {
                    events.extend(item.events()?);
                }
                let (result, sequence, events, written) =
                    self.finish_change(&key, &op_id, undo_of, events, result)?;
                Ok(written.respond(serde_json::json!({
                    "result": result,
                    "replayed": false,
                    "mutationSequence": sequence,
                    "events": events,
                })))
            }
            // `WorkerHost.handleDocumentApplyChanges`: a server request's
            // changes as one job, each in its own transaction, with one
            // outcome per change. One save for all that wrote. No events:
            // upstream publishes none for it, since the server relays the
            // changes from its audit log.
            "document.applyChanges" => {
                // `handleDocumentApplyChanges`: the changes' own objects go
                // at or above the floor its caller set. Each change runs in
                // its own transaction, so the raise is outside them all.
                if let Some(floor) = JobEnvelope::parse(&header.kind, body)?.object_number_floor {
                    self.sessions
                        .session(&key)?
                        .raise_last_object_number(floor.saturating_sub(1))?;
                }
                let entries: Vec<serde_json::Value> = field(body, "changes")?;
                let mut changes = Vec::with_capacity(entries.len());
                for entry in &entries {
                    changes.push(server_change(entry, &payloads)?);
                }
                // The limits a copy inside the document must stay within;
                // the defaults otherwise (5496eb084).
                let limits = match body.get("limits") {
                    None | Some(serde_json::Value::Null) => {
                        f::transfer::limits::DEFAULT_BUNDLE_LIMITS
                    }
                    Some(_) => field(body, "limits")?,
                };
                let outcomes = f::changes::transaction::run_server_changes(
                    self.sessions.session_mut(&key)?,
                    changes,
                    cancel,
                    f::changes::applier::ChangeServices {
                        clock: self.clock.as_ref(),
                        ids: self.ids.as_ref(),
                        fonts: self.fonts.as_ref(),
                        limits,
                    },
                )?;
                let wire = outcomes
                    .iter()
                    .map(f::changes::transaction::ServerChangeOutcome::to_wire)
                    .collect::<Result<Vec<_>, _>>()?;
                let wrote = outcomes.iter().any(|outcome| {
                    matches!(outcome,
                        f::changes::transaction::ServerChangeOutcome::Applied { result, .. }
                            if result.wrote())
                });
                if !wrote {
                    let session = self.sessions.session(&key)?;
                    return Ok(ok(serde_json::json!({
                        "outcomes": wire,
                        "mutationSequence": session.mutation_sequence(),
                    })));
                }
                let written =
                    self.finish_write(&key, crate::session::save::MutationFamily::Ordinary)?;
                let sequence = written.sequence;
                Ok(written.respond(serde_json::json!({
                    "outcomes": wire,
                    "mutationSequence": sequence,
                })))
            }
            // `WorkerHost.handleAnnotationsCreate`: the single verb as a
            // one-op change under the creator's `authority` (#1239), with no
            // protection (`{ ...req.authority, protection: null }`): its
            // identity is stamped, and its grants decide the create and
            // whether a popup may change its note's `/Open`. The draft
            // reached here in the file's coordinates (the boundary
            // converted it); the bytes are the request's payloads, by role.
            "annotations.create" => {
                let page = page_field(body)?;
                let data: serde_json::Map<String, serde_json::Value> = field(body, "draft")?;
                let object_number: Option<serde_json::Number> = optional(body, "objectNumber")?;
                let mut resources: f::changes::op::OpResources =
                    optional(body, "resources")?.unwrap_or_default();
                resources.resolve(&payloads)?;
                let op = f::changes::op::ChangeOp::AnnotationsCreate {
                    page,
                    data,
                    object_number,
                    resources,
                };
                let job = JobEnvelope::parse(&header.kind, body)?;
                let op_id = self.op_id_of(&job)?;
                let mut wire = job.authority.ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::WireFormat,
                        "the request has no 'authority'",
                    )
                })?;
                wire.protection = None;
                let authority = change_authority(&wire)?;
                let item = self.apply_one(&key, &op_id, op, Some(authority), cancel)?;
                let event = item.events()?.into_iter().next().ok_or_else(|| {
                    EngineError::with_message(EngineErrorCode::Unknown, "a write published nothing")
                })?;
                let (result, sequence, mut events, written) =
                    self.finish_change(&key, &op_id, None, vec![event], strip_item(item)?)?;
                let mut answer = serde_json::json!({
                    "result": result,
                    "mutationSequence": sequence,
                });
                if let Some(event) = events.pop() {
                    answer["event"] = event;
                }
                Ok(written.respond(answer))
            }
            // `WorkerHost.handleAnnotationsImport`: a bundle's annotations as
            // a one-op change, its caller's `actor` stamped and nothing else
            // checked (`checkedAuthority`). The bundle stays page space: the
            // import measures each create on the page it goes to. Answered
            // `{result, mutationSequence, events}`: one `annotations.created`
            // per annotation.
            "annotations.import" => {
                let mut bundle: f::changes::op::WireBundle = field(body, "bundle")?;
                bundle.resolve(&payloads)?;
                let actor: Option<f::annotation::write::draft::AnnotationActor> =
                    optional(body, "actor")?;
                let op = f::changes::op::ChangeOp::AnnotationsImport {
                    bundle,
                    pages: optional(body, "pages")?,
                    attribution: field(body, "attribution")?,
                    actor: actor.clone(),
                    limits: optional(body, "limits")?.unwrap_or_default(),
                };
                let job = JobEnvelope::parse(&header.kind, body)?;
                let identity = actor
                    .map(|actor| IdentityClaims {
                        user_id: actor.user_id,
                        group_id: actor.group_id,
                        groups: Vec::new(),
                        display_name: actor.display_name,
                    })
                    .unwrap_or_default();
                let authority = f::changes::applier::ChangeAuthority::checked(identity);
                self.import_verb(&key, &job, op, authority, cancel)
            }
            // `WorkerHost.handleAnnotationsUpdate`: the single verb as a
            // one-op change, checked against the request's authority with no
            // protection (`{ ...req.authority, protection: null }`). The
            // patch reached here in the file's coordinates; the bytes are
            // the request's payloads, by role.
            "annotations.update" => {
                let reference: crate::identity::AnnotationRef = field(body, "ref")?;
                let patch: serde_json::Map<String, serde_json::Value> = field(body, "patch")?;
                let mut resources: f::changes::op::OpResources =
                    optional(body, "resources")?.unwrap_or_default();
                resources.resolve(&payloads)?;
                let job = JobEnvelope::parse(&header.kind, body)?;
                let op_id = self.op_id_of(&job)?;
                let authority = match job.authority {
                    Some(mut wire) => {
                        wire.protection = None;
                        Some(change_authority(&wire)?)
                    }
                    None => None,
                };
                let op = f::changes::op::ChangeOp::AnnotationsUpdate {
                    reference,
                    patch,
                    resources,
                    expect: None,
                };
                let item = self.apply_one(&key, &op_id, op, authority, cancel)?;
                let event = item.events()?.into_iter().next().ok_or_else(|| {
                    EngineError::with_message(EngineErrorCode::Unknown, "a write published nothing")
                })?;
                let (result, sequence, mut events, written) =
                    self.finish_change(&key, &op_id, None, vec![event], strip_item(item)?)?;
                let mut answer = serde_json::json!({
                    "result": result,
                    "mutationSequence": sequence,
                });
                if let Some(event) = events.pop() {
                    answer["event"] = event;
                }
                Ok(written.respond(answer))
            }
            // `WorkerHost.handleAnnotationsDelete`: the single verb as a
            // one-op change, checked against the request's authority with no
            // protection (`{ ...req.authority, protection: null }`).
            "annotations.delete" => {
                let reference: crate::identity::AnnotationRef = field(body, "ref")?;
                let op = f::changes::op::ChangeOp::AnnotationsDelete { reference, expect: None };
                self.annotation_verb(&key, &header.kind, body, op, cancel)
            }
            // `WorkerHost.handleSyncApply`: records written elsewhere,
            // checked and applied in the job's transaction. Records that
            // only wait, or were superseded, write nothing: no save.
            "sync.apply" => {
                let session = self.sessions.session(&key)?;
                // Receiving another person's edits is an import even when
                // the app asks the engine to check the writer's own rights
                // too (`LocalDocumentSync.apply`).
                session.require(DocCapability::DocAnnotateModify)?;
                session.require(DocCapability::DocAnnotateImport)?;
                let tracker = require_sync_tracker(session, &key)?;
                let expected: crate::sync::types::SyncBase = field(body, "base")?;
                tracker.borrow_mut().check_base(session, &expected)?;
                let author = sync_author_field(body)?;
                let records = sync_records_field(body)?;
                let resources = sync_resources_field(body, &payloads)?;
                let limits: Option<f::transfer::BundleLimits> = optional(body, "limits")?;
                let services = f::sync::tracker::SyncServices {
                    fonts: self.fonts.as_ref(),
                    clock: self.clock.as_ref(),
                    ids: self.ids.as_ref(),
                };
                let applied = tracker.borrow_mut().apply(
                    session,
                    &records,
                    &resources,
                    limits,
                    cancel,
                    author.as_ref(),
                    &services,
                )?;
                let written = written_in_page_space(session, applied.written)?;
                let mut answer = serde_json::json!({
                    "result": value(&applied.result)?,
                    "written": written,
                });
                if answer["written"].as_array().is_some_and(Vec::is_empty) {
                    return Ok(ok(answer));
                }
                let finished =
                    self.finish_write(&key, crate::session::save::MutationFamily::Ordinary)?;
                answer["mutationSequence"] = serde_json::json!(finished.sequence);
                Ok(finished.respond(answer))
            }
            // `WorkerHost.handleSyncPending`: a copy of every unanswered
            // submission, in commit order. Bytes two submissions share go
            // once, as upstream transfers each buffer once.
            // `WorkerHost.restoreSync`: the one restore a fresh authorized
            // open or unlock asked for, `{ tag: 'sync.restore', hasPending }`.
            "sync.restore" => {
                let has_pending = self.restore_sync(&key, body, &payloads, cancel)?;
                Ok(ok(serde_json::json!({ "hasPending": has_pending })))
            }
            "sync.pending" => {
                let session = self.sessions.session(&key)?;
                // A submission carries what a change does (`assertOutgoing`).
                session.require(DocCapability::DocAnnotateRead)?;
                session.require(DocCapability::DocDownload)?;
                let tracker = require_sync_tracker(session, &key)?;
                let submissions = tracker.borrow().pending_submissions(cancel)?;
                let mut payloads: Payloads = Vec::new();
                let mut named: std::collections::HashMap<String, usize> =
                    std::collections::HashMap::new();
                let mut listed = Vec::with_capacity(submissions.len());
                for submission in submissions {
                    let mut change = crate::sync::codec::change_envelope(&submission.change);
                    let mut resources = serde_json::Map::new();
                    for (id, bytes) in submission.change.resources {
                        let index = *named.entry(id.clone()).or_insert_with(|| {
                            payloads.push(bytes);
                            payloads.len() - 1
                        });
                        resources.insert(id, serde_json::json!({ "payload": index }));
                    }
                    change["resources"] = serde_json::Value::Object(resources);
                    listed.push(serde_json::json!({
                        "submissionId": submission.submission_id,
                        "change": change,
                    }));
                }
                Ok(Reply::new(serde_json::json!({ "submissions": listed }), payloads))
            }
            // `WorkerHost.handleSyncAnswer`: the server's answer to one
            // submission, taken in the job's transaction. An answer that
            // writes nothing saves nothing.
            "sync.answer" => {
                let session = self.sessions.session(&key)?;
                // The server's rows are another person's edits
                // (`assertIncoming`).
                session.require(DocCapability::DocAnnotateModify)?;
                session.require(DocCapability::DocAnnotateImport)?;
                let tracker = require_sync_tracker(session, &key)?;
                let mut answer =
                    body.get("answer").filter(|a| a.is_object()).cloned().ok_or_else(|| {
                        EngineError::with_message(
                            EngineErrorCode::WireFormat,
                            "'answer' is not a SyncAnswer",
                        )
                    })?;
                let resources = sync_resources_field(&answer, &payloads)?;
                if let Some(map) = answer.as_object_mut() {
                    map.remove("resources");
                }
                let services = f::sync::tracker::SyncServices {
                    fonts: self.fonts.as_ref(),
                    clock: self.clock.as_ref(),
                    ids: self.ids.as_ref(),
                };
                let answered =
                    tracker.borrow_mut().answer(session, &answer, resources, cancel, &services)?;
                let has_pending = tracker.borrow().has_pending();
                let written = written_in_page_space(session, answered.written)?;
                let mut reply = serde_json::json!({
                    "status": answered.status.as_str(),
                    "written": written,
                    "hasPending": has_pending,
                });
                if reply["written"].as_array().is_some_and(Vec::is_empty) {
                    return Ok(ok(reply));
                }
                let finished =
                    self.finish_write(&key, crate::session::save::MutationFamily::Ordinary)?;
                reply["mutationSequence"] = serde_json::json!(finished.sequence);
                Ok(finished.respond(reply))
            }
            // `WorkerHost.handleSyncSnapshot`: everything that differs from
            // the file as opened, as records, their bytes the payloads.
            "sync.snapshot" => {
                let session = self.sessions.session(&key)?;
                session.require(DocCapability::DocAnnotateRead)?;
                session.require(DocCapability::DocDownload)?;
                let tracker = require_sync_tracker(session, &key)?;
                let base = tracker.borrow_mut().base(session)?;
                let (records, resources) = tracker.borrow().snapshot(session, cancel)?;
                let (resources, payloads) = resources_as_payloads(resources, 0);
                Ok(Reply::new(
                    serde_json::json!({
                        "base": value(&base)?,
                        "records": value(&records)?,
                        "resources": resources,
                    }),
                    payloads,
                ))
            }
            // `WorkerHost.handleSyncKeyOf` and `handleSyncRefOf`: a page's
            // keys are read first if they aren't yet.
            "sync.keyOf" => {
                let session = self.sessions.session(&key)?;
                session.require(DocCapability::DocAnnotateRead)?;
                let reference: crate::identity::AnnotationRef = field(body, "ref")?;
                let tracker = require_sync_tracker(session, &key)?;
                let found = tracker.borrow().key_of(session, &reference, cancel)?;
                Ok(ok(serde_json::json!({
                    "key": found.map(|key| key.to_value()),
                })))
            }
            "sync.refOf" => {
                let session = self.sessions.session(&key)?;
                session.require(DocCapability::DocAnnotateRead)?;
                let wanted = body
                    .get("key")
                    .and_then(crate::sync::types::SyncKey::from_value)
                    .ok_or_else(|| {
                        EngineError::with_message(
                            EngineErrorCode::InvalidArg,
                            "'key' is not a SyncKey",
                        )
                        .with_details(serde_json::json!({ "field": "key" }))
                    })?;
                let tracker = require_sync_tracker(session, &key)?;
                let found = tracker.borrow().ref_of(session, &wanted, cancel)?;
                Ok(ok(serde_json::json!({ "ref": value(&found)? })))
            }
            // `WorkerHost.handleAnnotationsReorder`, as the delete.
            "annotations.reorder" => {
                let page = page_field(body)?;
                let refs: Vec<crate::identity::AnnotationRef> = field(body, "refs")?;
                let position: crate::mutation::list_position::AnnotationPosition =
                    field(body, "position")?;
                let op = f::changes::op::ChangeOp::AnnotationsReorder { page, refs, position };
                self.annotation_verb(&key, &header.kind, body, op, cancel)
            }

            // `WorkerHost.handleAnnotationsFlatten`: one write transaction
            // under the request's `opId`, finished by [`Host::finish_flatten`].
            "annotations.flatten" => {
                let page = page_field(body)?;
                let refs: Vec<crate::identity::AnnotationRef> = field(body, "refs")?;
                let usage: f::pages_write::FlattenUsage = field(body, "usage")?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| {
                        f::annotation::write::mutator::flatten(session, page, &refs, usage, cancel)
                    },
                )?;
                // A write always names its pages; applying nothing names none.
                let wrote = !result.meta.affected_pages.is_empty();
                self.finish_flatten(
                    &key,
                    &op_id,
                    value(&result)?,
                    wrote,
                    crate::session::save::DocumentEventInit::AnnotationsFlattened,
                )
            }
            // `WorkerHost.handleAnnotationsExportAppearance`: a read, so no
            // event and no artifact. The bytes travel as the payload.
            "annotations.exportAppearance" => {
                let page = page_field(body)?;
                let refs: Vec<crate::identity::AnnotationRef> = field(body, "refs")?;
                let bytes = f::annotation::write::mutator::export_appearance(
                    self.sessions.session(&key)?,
                    page,
                    &refs,
                    cancel,
                )?;
                Ok(bytes_response(bytes))
            }

            // `WorkerHost.handleFormsSetValue`: the single verb as a one-op
            // change, so its `opId` undoes it and a retry under it gets the
            // first answer. Answered `{result, mutationSequence, event}`,
            // the event `forms.valueSet` as main publishes it.
            "forms.setValue" => {
                let reference: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let value: f::forms::value::FormFieldValue = field(body, "value")?;
                let op = f::changes::op::ChangeOp::FormsSetValue {
                    field: reference,
                    value,
                    expect: None,
                };
                self.form_verb(&key, &header.kind, body, op, cancel)
            }
            // `WorkerHost.handleFormsReset`: the named fields, or every field
            // without `refs`, as a one-op change. Main publishes one
            // `forms.valueSet` per field that changed (`formResetFacts`), so
            // this answer carries them as `events`, as `document.apply`'s
            // does (see `features::changes`, "Events").
            "forms.reset" => {
                let fields: Option<Vec<f::forms::snapshot::FormFieldRef>> = optional(body, "refs")?;
                let op = f::changes::op::ChangeOp::FormsReset { fields };
                self.form_verb(&key, &header.kind, body, op, cancel)
            }
            // `WorkerHost.handleFormsImport` and `handleFormsImportValues`: a
            // bundle's design, or its values, as a one-op change, under the
            // request's authority, its identity
            // the actor (`actorOf`). Answered `{result, mutationSequence,
            // events}`: one `forms.created` or `forms.valueSet` per field.
            "forms.import" | "forms.importValues" => {
                let mut bundle: f::changes::op::WireBundle = field(body, "bundle")?;
                bundle.resolve(&payloads)?;
                let attribution: f::changes::op::Attribution = field(body, "attribution")?;
                let limits: f::transfer::BundleLimits =
                    optional(body, "limits")?.unwrap_or_default();
                let job = JobEnvelope::parse(&header.kind, body)?;
                let authority = job.change_authority()?;
                let actor = Some(f::annotation::write::draft::AnnotationActor {
                    display_name: authority.identity.display_name.clone(),
                    user_id: authority.identity.user_id.clone(),
                    group_id: authority.identity.group_id.clone(),
                });
                let op = if header.kind == "forms.import" {
                    f::changes::op::ChangeOp::FormsImport {
                        bundle,
                        pages: optional(body, "pages")?,
                        attribution,
                        values: Some(field(body, "values")?),
                        actor,
                        limits,
                        may_script: Some(field(body, "mayScript")?),
                    }
                } else {
                    f::changes::op::ChangeOp::FormsImportValues {
                        bundle,
                        attribution,
                        actor,
                        limits,
                    }
                };
                self.import_verb(&key, &job, op, authority, cancel)
            }
            // `WorkerHost.handleFormsRepair`: not a change. A final change
            // (`FINAL_CHANGES`): it ends undo, and its meta says it can't be
            // undone.
            "forms.repair" => {
                let bake: bool = optional(body, "bakeAppearances")?.unwrap_or(false);
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let stamp =
                    crate::session::document::WriteStamp { op_id: op_id.clone(), undoable: false };
                let result = {
                    let d = self.document(&key)?;
                    f::forms::write::repair(d, bake, &stamp, cancel)?
                };
                self.finish(
                    &key,
                    &op_id,
                    crate::session::save::DocumentEventInit::FormRepaired(value(&result)?),
                )
            }
            // `WorkerHost.handleFormsCreateField` and the other field and
            // widget verbs: each a one-op change, so its `opId` undoes it and
            // a retry under it gets the first answer, answered `{result,
            // mutationSequence, event}` with the item's `type` (and an
            // update's `skipped`) stripped. A create and an update check the
            // request's authority; the rest run unchecked
            // (`checkedAuthority()`), as upstream's do.
            "forms.createField" => {
                let draft: serde_json::Map<String, serde_json::Value> = field(body, "draft")?;
                let object_number: Option<serde_json::Number> = optional(body, "objectNumber")?;
                let widget_object_numbers: Option<Vec<serde_json::Number>> =
                    optional(body, "widgetObjectNumbers")?;
                let op = f::changes::op::ChangeOp::FormsCreate {
                    draft,
                    object_number,
                    widget_object_numbers,
                };
                self.field_verb(&key, &header.kind, body, op, true, cancel)
            }
            "forms.updateField" => {
                let reference: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let patch: serde_json::Map<String, serde_json::Value> = field(body, "patch")?;
                let op =
                    f::changes::op::ChangeOp::FormsUpdate { field: reference, patch, expect: None };
                self.field_verb(&key, &header.kind, body, op, true, cancel)
            }
            "forms.deleteField" => {
                let reference: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let op = f::changes::op::ChangeOp::FormsDelete { field: reference, expect: None };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }
            "forms.addWidget" => {
                let reference: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let placement: serde_json::Map<String, serde_json::Value> =
                    field(body, "placement")?;
                let object_number: Option<serde_json::Number> = optional(body, "objectNumber")?;
                let split_object_number: Option<serde_json::Number> =
                    optional(body, "splitObjectNumber")?;
                let op = f::changes::op::ChangeOp::FormsAddWidget {
                    field: reference,
                    placement,
                    object_number,
                    split_object_number,
                };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }
            "forms.detachWidget" => {
                let reference: f::forms::snapshot::FormFieldRef = field(body, "ref")?;
                let widget: crate::identity::AnnotationRef = field(body, "widget")?;
                let op = f::changes::op::ChangeOp::FormsRemoveWidget { field: reference, widget };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }
            "forms.updateWidget" => {
                let widget: crate::identity::AnnotationRef = field(body, "widget")?;
                let patch: serde_json::Map<String, serde_json::Value> = field(body, "patch")?;
                let op =
                    f::changes::op::ChangeOp::FormsUpdateWidget { widget, patch, expect: None };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }
            "forms.deleteWidget" => {
                let widget: crate::identity::AnnotationRef = field(body, "widget")?;
                let op = f::changes::op::ChangeOp::FormsDeleteWidget { widget, expect: None };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }
            "forms.reorderCalculations" => {
                let fields: Vec<f::forms::snapshot::FormFieldRef> = field(body, "fields")?;
                let position: f::forms::field::FieldPosition = field(body, "position")?;
                let op = f::changes::op::ChangeOp::FormsReorderCalculations { fields, position };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }
            "forms.reorderWidgets" => {
                let page = page_field(body)?;
                let widgets: Vec<crate::identity::AnnotationRef> = field(body, "widgets")?;
                let position: crate::mutation::list_position::AnnotationPosition =
                    field(body, "position")?;
                let op = f::changes::op::ChangeOp::FormsReorderWidgets { page, widgets, position };
                self.field_verb(&key, &header.kind, body, op, false, cancel)
            }

            // `WorkerHost.handlePagesSetName` and `handlePagesRemoveName`: a
            // write in its own transaction, whose stamp the result's `meta`
            // carries, answering the new layout (`PageNameResult`).
            "pages.setName" => {
                let name: String = field(body, "name")?;
                let page: crate::identity::PageRef = field(body, "page")?;
                let replace: Option<String> = optional(body, "replace")?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| {
                        f::pages_write::set_name(session, &name, page, replace.as_deref(), cancel)
                    },
                )?;
                self.finish(
                    &key,
                    &op_id,
                    crate::session::save::DocumentEventInit::PagesNamed {
                        name,
                        page_object_number: Some(page.object_number()),
                        result: value(&result)?,
                    },
                )
            }
            "pages.removeName" => {
                let name: String = field(body, "name")?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| f::pages_write::remove_name(session, &name, cancel),
                )?;
                self.finish(
                    &key,
                    &op_id,
                    crate::session::save::DocumentEventInit::PagesNamed {
                        name,
                        page_object_number: None,
                        result: value(&result)?,
                    },
                )
            }
            // `WorkerHost.handlePagesFlatten`, as `annotations.flatten`.
            "pages.flatten" => {
                let pages = pages_field(body)?;
                let usage: f::pages_write::FlattenUsage = field(body, "usage")?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| f::pages_write::flatten_pages(session, &pages, usage, cancel),
                )?;
                let wrote = !result.meta.affected_pages.is_empty();
                self.finish_flatten(
                    &key,
                    &op_id,
                    value(&result)?,
                    wrote,
                    crate::session::save::DocumentEventInit::PagesFlattened,
                )
            }
            // `WorkerHost.handleRedactionApply`, as `pages.flatten`.
            "redaction.apply" => {
                let scope: f::redaction::RedactionScope = field(body, "scope")?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| f::redaction::apply(session, &scope, cancel),
                )?;
                let wrote = !result.meta.affected_pages.is_empty();
                self.finish_flatten(
                    &key,
                    &op_id,
                    value(&result)?,
                    wrote,
                    crate::session::save::DocumentEventInit::RedactionApplied,
                )
            }

            "measure.setScale" => {
                let pon = page_field(body)?;
                // `PdfMeasure | null`: `null` clears. An absent `measure` is
                // refused, as `assertWritableMeasure(undefined)` refuses it in
                // the TypeScript, rather than read as a clear.
                let measure = body.get("measure").ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::InvalidArg,
                        "a scale write names no measure (null clears)",
                    )
                })?;
                let measure = Some(measure.clone()).filter(|m| !m.is_null());
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                // `PageScaleResult`, naming the page as the request did. A
                // calibration changes no page pixels and no annotation
                // indices: `meta` names no page and carries the write's stamp.
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| {
                        {
                            let owned = session.document()?;
                            let index = owned.page_index(pon)?;
                            f::measure::set_scale(
                                owned.document(),
                                index,
                                measure.as_ref(),
                                cancel,
                            )?;
                        }
                        let meta = crate::mutation::MutationMeta::local(
                            Vec::new(),
                            &session.write_stamp()?,
                        );
                        // The new layout, whose pages carry their viewports
                        // (c7f8d75ff).
                        let layout = f::pages::list_pages(session.document()?.document(), cancel)?;
                        Ok(serde_json::json!({
                            "page": crate::identity::PageRef::new(pon),
                            "layout": value(&layout)?,
                            "meta": value(&meta)?,
                        }))
                    },
                )?;
                self.finish(
                    &key,
                    &op_id,
                    crate::session::save::DocumentEventInit::PagesScaleSet(result),
                )
            }
            // `WorkerHost.handlePieceInfoUpdate`: the write in its own
            // transaction, answering `PieceInfoUpdateResult`, the
            // application's data read back and `meta`. `LocalPieceInfoService`
            // publishes nothing: `/PieceInfo` is private application data.
            "pieceInfo.update" => {
                let holder = piece_info_holder(body)?;
                let application = string_field(body, "application")?;
                // Read as a value and checked as upstream checks it, so a
                // patch value outside the vocabulary is `InvalidArg` rather
                // than a decode failure.
                let patch = f::files::piece_info::patch_from_wire(
                    body.get("patch").unwrap_or(&serde_json::Value::Null),
                )?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let clock = self.clock.as_ref();
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| {
                        let d = session.document()?.document();
                        f::files::piece_info::update_piece_info(
                            d,
                            holder,
                            &application,
                            &patch,
                            clock,
                            cancel,
                        )?;
                        let piece_info =
                            f::files::piece_info::read_piece_info(d, holder, &application, cancel)?;
                        let meta = crate::mutation::MutationMeta::local(
                            Vec::new(),
                            &session.write_stamp()?,
                        );
                        Ok(serde_json::json!({ "pieceInfo": value(&piece_info)?,
                            "meta": value(&meta)? }))
                    },
                )?;
                self.finish_quietly(&key, result)
            }
            // `WorkerHost.handlePieceInfoDelete` (a9434c0e2, in place of
            // `pieceInfo.clear`): nothing exists after it, so only `meta`.
            // No event, as for an update.
            "pieceInfo.delete" => {
                let holder = piece_info_holder(body)?;
                let application = string_field(body, "application")?;
                let op_id = self.op_id_of(&JobEnvelope::parse(&header.kind, body)?)?;
                let result = f::changes::transaction::in_transaction(
                    self.sessions.session_mut(&key)?,
                    &op_id,
                    |session| {
                        let d = session.document()?.document();
                        f::files::piece_info::delete_piece_info(d, holder, &application, cancel)?;
                        let meta = crate::mutation::MutationMeta::local(
                            Vec::new(),
                            &session.write_stamp()?,
                        );
                        Ok(serde_json::json!({ "meta": value(&meta)? }))
                    },
                )?;
                self.finish_quietly(&key, result)
            }

            // `WorkerHost`'s `default:` arm, word for word.
            other => {
                let _ = payloads;
                Err(unknown_kind(other))
            }
        }
    }

    /// This thread's font registry, claimed on first use.
    ///
    /// The refusal a second host on one thread gets is the registry's own,
    /// which names the conflict. Reporting it here rather than at
    /// construction means a host that never registers a font never collides.
    fn fonts(&mut self) -> Result<&mut crate::features::fonts::FontRegistry, EngineError> {
        if self.fonts.is_none() {
            self.fonts = Some(crate::features::fonts::FontRegistry::new()?);
        }
        Ok(self.fonts.as_mut().expect("just set"))
    }

    /// Bump the sequence, save the layer artifact, and return the result.
    ///
    /// Every mutation ends here so that the sequence bump and the event are
    /// decided in one place rather than at each of the twenty-odd call sites.
    /// The family comes off the event rather than the caller, which is what
    /// stops a form write being finalized as an ordinary one.
    /// The event is the one fact of the write `op_id` (`publishWrite`).
    fn finish(
        &mut self,
        key: &SessionKey,
        op_id: &str,
        event: crate::session::save::DocumentEventInit,
    ) -> Result<Reply, EngineError> {
        let result = event.result().cloned().unwrap_or(serde_json::Value::Null);
        self.finish_with(key, op_id, event, result)
    }

    /// [`Host::finish`], answering `result` where the event carries more
    /// (a completed signature's event adds its `signingId`).
    fn finish_with(
        &mut self,
        key: &SessionKey,
        op_id: &str,
        event: crate::session::save::DocumentEventInit,
        result: serde_json::Value,
    ) -> Result<Reply, EngineError> {
        let family = event.family();
        self.finalize(key, family, Some((op_id, event)), result)
    }

    /// [`Host::finish`] for a mutation the TypeScript publishes no event
    /// for (`pieceInfo.update`, `pieceInfo.delete`): the sequence still
    /// bumps and a layer still persists, but nobody is told.
    fn finish_quietly(
        &mut self,
        key: &SessionKey,
        result: serde_json::Value,
    ) -> Result<Reply, EngineError> {
        self.finalize(key, crate::session::save::MutationFamily::Ordinary, None, result)
    }

    /// Commit a final change, then end undo for it and every change before
    /// it (`commitWrite`, then `endUndo` in `finishMutation`): a final
    /// change refused at its commit ends nothing. The save that follows
    /// finds the transaction committed.
    fn commit_final_change(&mut self, key: &SessionKey) -> Result<(), EngineError> {
        let session = self.sessions.session_mut(key)?;
        if session.in_transaction() {
            session.commit_transaction()?;
        }
        session.ledger_mut().end_undo();
        Ok(())
    }

    fn finalize(
        &mut self,
        key: &SessionKey,
        family: crate::session::save::MutationFamily,
        event: Option<(&str, crate::session::save::DocumentEventInit)>,
        result: serde_json::Value,
    ) -> Result<Reply, EngineError> {
        // A final change ends undo for itself and every change before it
        // (`FINAL_CHANGES` in `WorkerHost.finishMutation`): form repair and a
        // completed signing, each of which finishes here with its event. The
        // flattens and redaction apply end it in [`Host::finish_flatten`].
        if event.as_ref().is_some_and(|(_, event)| event.ends_undo()) {
            self.commit_final_change(key)?;
        }
        let written = self.finish_write(key, family)?;
        let mut answer = serde_json::json!({
            "result": result,
            "mutationSequence": written.sequence,
        });
        if let Some((op_id, event)) = event {
            answer["event"] = self.stamp_write(key, op_id, event)?;
        }
        Ok(written.respond(answer))
    }

    /// `finishMutation` and `saveLayerArtifact`: commit the write's
    /// transaction, bump the sequence, and save a layer session's artifact,
    /// named in the answer as upstream names it (`artifact`, its bytes the
    /// response's payload, or `artifactFile` when the request gave an
    /// `artifactPath`), with the layer's last object number.
    fn finish_write(
        &mut self,
        key: &SessionKey,
        family: crate::session::save::MutationFamily,
    ) -> Result<Written, EngineError> {
        let session = self.sessions.session_mut(key)?;
        let finished =
            crate::session::save::finish_mutation(session, family, &CancelToken::never())?;
        // `finishMutation`: what the write drew with no font, and whether it
        // changed the fonts the list shows, once the write is kept.
        let missing_characters = crate::features::changes::applier::missing_characters(session)?;
        let fonts_changed = crate::features::fonts::document::fonts_changed_since(session)?;
        // What the write sends, on a session that keeps its sync: its
        // records, in page space, their bytes the first payloads.
        let (sync, mut payloads) = sync_write_of(session)?;
        let first = payloads.len();
        let (artifact, saved) = match (finished.artifact, self.artifact_path.take()) {
            (None, _) => (None, Vec::new()),
            (Some(bytes), Some(path)) => {
                std::fs::write(&path, &bytes).map_err(|e| {
                    EngineError::with_message(
                        EngineErrorCode::Unknown,
                        format!("writing the layer artifact to '{path}' failed: {e}"),
                    )
                })?;
                let file = serde_json::json!({
                    "path": path,
                    "lastObjectNumber": finished.last_object_number,
                });
                (Some(("artifactFile", file)), Vec::new())
            }
            (Some(bytes), None) => {
                let artifact = serde_json::json!({
                    "payload": first,
                    "size": bytes.len(),
                    "lastObjectNumber": finished.last_object_number,
                });
                (Some(("artifact", artifact)), vec![bytes])
            }
        };
        payloads.extend(saved);
        Ok(Written {
            sequence: finished.mutation_sequence,
            artifact,
            payloads,
            missing_characters,
            fonts_changed,
            sync,
        })
    }

    /// Finish a flatten or a redaction (`handlePagesFlatten`,
    /// `handleAnnotationsFlatten`, `handleRedactionApply`),
    /// answered `{result, wrote, mutationSequence, event}`. One that wrote is
    /// a final change: it ends undo for itself and every change before it,
    /// the sequence bumps once, a layer saves its artifact, and the event
    /// goes out as the one fact of the write `op_id` (`publishWrite`). One
    /// that wrote nothing is no mutation: no event, no artifact, and the
    /// sequence it found, which upstream leaves out of the answer (a kept
    /// divergence, 87b61b533).
    fn finish_flatten(
        &mut self,
        key: &SessionKey,
        op_id: &str,
        result: serde_json::Value,
        wrote: bool,
        event: impl FnOnce(serde_json::Value) -> crate::session::save::DocumentEventInit,
    ) -> Result<Reply, EngineError> {
        use crate::session::save;

        if !wrote {
            let session = self.sessions.session(key)?;
            return Ok(ok(serde_json::json!({
                "result": result,
                "wrote": false,
                "mutationSequence": session.mutation_sequence(),
            })));
        }
        let session = self.sessions.session_mut(key)?;
        // The transaction decides whether the new base is required,
        // including a failed artifact save.
        if let Some(sync) = session.sync_tracker() {
            sync.borrow_mut().require_new_base()?;
        }
        self.commit_final_change(key)?;
        let written = self.finish_write(key, save::MutationFamily::Ordinary)?;
        let init = value(&event(result.clone()))?;
        let mut events = self.stamp_change(key, op_id, None, vec![init])?;
        let answer = serde_json::json!({
            "result": result,
            "wrote": true,
            "mutationSequence": written.sequence,
            "event": events.pop(),
        });
        Ok(written.respond(answer))
    }

    /// Stamp `event` as this engine's own and as the one fact of the write
    /// `op_id` (`publishWrite`): a local origin under the session's id, at
    /// the clock's now, with `transaction` naming the write. A completed signing is
    /// the first of two facts: `document.versioned` follows it from the
    /// host's publisher (`LocalDocumentSignaturesService.complete`), because
    /// an answer carries one event.
    fn stamp_write(
        &self,
        key: &SessionKey,
        op_id: &str,
        event: crate::session::save::DocumentEventInit,
    ) -> Result<serde_json::Value, EngineError> {
        let versioned =
            matches!(event, crate::session::save::DocumentEventInit::SignaturesCompleted(_));
        let mut stamped = self.stamp_change(key, op_id, None, vec![value(&event)?])?;
        let mut stamped = stamped.pop().unwrap_or(serde_json::Value::Null);
        if versioned {
            stamped["origin"]["transaction"]["count"] = serde_json::json!(2);
        }
        Ok(stamped)
    }

    /// A signing notice's `opId`, as `opIdFor(options)` gives it: the
    /// caller's, checked, else a fresh one. `OP_ID.test` reads a number as
    /// `String(n)`, so a numeric `opId` is that string.
    fn notice_op_id(&self, body: &serde_json::Value) -> Result<String, EngineError> {
        match body.get("opId").filter(|op_id| !op_id.is_null()) {
            None => self.ids.next_uuid_v4(),
            Some(serde_json::Value::String(op_id)) => {
                check_op_id(op_id)?;
                Ok(op_id.clone())
            }
            Some(serde_json::Value::Number(number)) => {
                let op_id = crate::features::measure::derive::js_string(
                    number.as_f64().ok_or_else(op_id_refusal)?,
                );
                check_op_id(&op_id)?;
                Ok(op_id)
            }
            Some(_) => Err(op_id_refusal()),
        }
    }

    /// The `opId` a write runs under: the request's, which
    /// [`JobEnvelope::parse`] required. It must be 1 to 255 visible ASCII
    /// characters, or the write is refused with `InvalidArg` (`opIdOf`).
    fn op_id_of(&self, job: &JobEnvelope) -> Result<String, EngineError> {
        let op_id = job.op_id.as_ref().ok_or_else(|| {
            EngineError::with_message(EngineErrorCode::WireFormat, "the write names no 'opId'")
        })?;
        check_op_id(op_id)?;
        Ok(op_id.clone())
    }

    /// A form value verb as a one-op change under the request's
    /// authority (`handleFormsSetValue`, `handleFormsReset`): its item
    /// without `type` and `skipped`, and its events. One event answers as
    /// `event`; a reset, whose facts are one per field, as `events`.
    fn form_verb(
        &mut self,
        key: &SessionKey,
        kind: &str,
        body: &serde_json::Value,
        op: crate::features::changes::op::ChangeOp,
        cancel: &CancelToken,
    ) -> Result<Reply, EngineError> {
        let job = JobEnvelope::parse(kind, body)?;
        let op_id = self.op_id_of(&job)?;
        let authority = job.authority.as_ref().map(change_authority).transpose()?;
        let item = self.apply_one(key, &op_id, op, authority, cancel)?;
        let events = item.events()?;
        let (result, sequence, mut events, written) =
            self.finish_change(key, &op_id, None, events, strip_item(item)?)?;
        let mut answer = serde_json::json!({
            "result": result,
            "mutationSequence": sequence,
        });
        if kind == "forms.reset" {
            answer["events"] = serde_json::Value::Array(events);
        } else if let Some(event) = events.pop() {
            answer["event"] = event;
        }
        Ok(written.respond(answer))
    }

    /// A single field or widget verb as a one-op change
    /// (`handleFormsCreateField` and its siblings): checked against the
    /// request's authority when `checked` (a create and an update), else
    /// run unchecked as `checkedAuthority()` runs it. Answered `{result,
    /// mutationSequence, event}`, the item's `type` and `skipped` stripped.
    fn field_verb(
        &mut self,
        key: &SessionKey,
        kind: &str,
        body: &serde_json::Value,
        op: crate::features::changes::op::ChangeOp,
        checked: bool,
        cancel: &CancelToken,
    ) -> Result<Reply, EngineError> {
        let job = JobEnvelope::parse(kind, body)?;
        let op_id = self.op_id_of(&job)?;
        let authority = match (checked, job.authority.as_ref()) {
            (true, Some(wire)) => Some(change_authority(wire)?),
            (true, None) => None,
            (false, _) => Some(crate::features::changes::applier::ChangeAuthority::checked(
                crate::auth::scope::IdentityClaims::default(),
            )),
        };
        let item = self.apply_one(key, &op_id, op, authority, cancel)?;
        let events = item.events()?;
        let (result, sequence, mut events, written) =
            self.finish_change(key, &op_id, None, events, strip_item(item)?)?;
        let mut answer = serde_json::json!({
            "result": result,
            "mutationSequence": sequence,
        });
        if let Some(event) = events.pop() {
            answer["event"] = event;
        }
        Ok(written.respond(answer))
    }

    /// A single annotation verb as a one-op change, checked against the
    /// request's authority with no protection (`{ ...req.authority,
    /// protection: null }`), answered `{result, mutationSequence, event}`
    /// with the item's `type` and `page` stripped (`handleAnnotationsDelete`,
    /// `handleAnnotationsReorder`).
    fn annotation_verb(
        &mut self,
        key: &SessionKey,
        kind: &str,
        body: &serde_json::Value,
        op: crate::features::changes::op::ChangeOp,
        cancel: &CancelToken,
    ) -> Result<Reply, EngineError> {
        let job = JobEnvelope::parse(kind, body)?;
        let op_id = self.op_id_of(&job)?;
        let authority = match job.authority {
            Some(mut wire) => {
                wire.protection = None;
                Some(change_authority(&wire)?)
            }
            None => None,
        };
        let item = self.apply_one(key, &op_id, op, authority, cancel)?;
        let event = item.events()?.into_iter().next().ok_or_else(|| {
            EngineError::with_message(EngineErrorCode::Unknown, "a write published nothing")
        })?;
        let (result, sequence, mut events, written) =
            self.finish_change(key, &op_id, None, vec![event], strip_item(item)?)?;
        let mut answer = serde_json::json!({
            "result": result,
            "mutationSequence": sequence,
        });
        if let Some(event) = events.pop() {
            answer["event"] = event;
        }
        Ok(written.respond(answer))
    }

    /// An import verb as a one-op change (`handleAnnotationsImport`,
    /// `handleFormsImport`, `handleFormsImportValues`): kept under its
    /// `opId` with the record that undoes it, so a retry under it gets the
    /// first answer. One that left everything out wrote nothing: it answers
    /// its result alone, with no mutation finished.
    fn import_verb(
        &mut self,
        key: &SessionKey,
        job: &JobEnvelope,
        op: crate::features::changes::op::ChangeOp,
        authority: crate::features::changes::applier::ChangeAuthority,
        cancel: &CancelToken,
    ) -> Result<Reply, EngineError> {
        let op_id = self.op_id_of(job)?;
        let item = self.apply_one_item(key, &op_id, op, Some(authority), cancel)?;
        // Everything left out: nothing was written, and the answer is the
        // result alone (`handleFormsImport`, `handleFormsImportValues`).
        if !item.wrote() {
            let answer = serde_json::json!({ "result": strip_item(item)? });
            return Ok(Reply::new(answer, Vec::new()));
        }
        let events = item.events()?;
        let (result, sequence, events, written) =
            self.finish_change(key, &op_id, None, events, strip_item(item)?)?;
        let answer = serde_json::json!({
            "result": result,
            "mutationSequence": sequence,
            "events": events,
        });
        Ok(written.respond(answer))
    }

    /// `applyOne`: a single verb as a one-op change in the file's own
    /// coordinates (the host's boundary converts its request and answer),
    /// answering the op's item.
    fn apply_one(
        &mut self,
        key: &SessionKey,
        op_id: &str,
        op: crate::features::changes::op::ChangeOp,
        authority: Option<crate::features::changes::applier::ChangeAuthority>,
        cancel: &CancelToken,
    ) -> Result<crate::features::changes::item::ChangeItem, EngineError> {
        let kind = op.type_name();
        match self.apply_one_item(key, op_id, op, authority, cancel)? {
            item if item.wrote() => Ok(item),
            _ => Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                format!("{kind} wrote nothing"),
            )),
        }
    }

    /// The op's item of a one-op change, whether or not it wrote.
    fn apply_one_item(
        &mut self,
        key: &SessionKey,
        op_id: &str,
        op: crate::features::changes::op::ChangeOp,
        authority: Option<crate::features::changes::applier::ChangeAuthority>,
        cancel: &CancelToken,
    ) -> Result<crate::features::changes::item::ChangeItem, EngineError> {
        use crate::features::changes::op::{self, Change};
        use crate::features::changes::{applier, fingerprint, transaction};

        let change = Change::Ops(vec![op]);
        let fingerprint = fingerprint::change_fingerprint(&op::change_value(&change)?);
        let session = self.sessions.session_mut(key)?;
        let authority = authority.unwrap_or_else(|| applier::ChangeAuthority::of_session(session));
        let services = applier::ChangeServices {
            clock: self.clock.as_ref(),
            ids: self.ids.as_ref(),
            fonts: self.fonts.as_ref(),
            limits: crate::features::transfer::limits::DEFAULT_BUNDLE_LIMITS,
        };
        let answered = transaction::run_change(
            session,
            op_id,
            fingerprint,
            change,
            &authority,
            cancel,
            services,
            applier::ChangeSpace::File,
        )?;
        answered.result.items.into_iter().next().ok_or_else(|| {
            EngineError::with_message(EngineErrorCode::Unknown, "a one-op change answered no item")
        })
    }

    /// Finish a write that ran as a change: its transaction commits, the
    /// sequence bumps, a layer saves its artifact, and each event is stamped
    /// as one fact of the write `op_id` (`publishChange`). Answers the
    /// result as given, the sequence, the stamped events and what was
    /// written.
    fn finish_change(
        &mut self,
        key: &SessionKey,
        op_id: &str,
        undo_of: Option<String>,
        events: Vec<serde_json::Value>,
        result: serde_json::Value,
    ) -> Result<(serde_json::Value, u64, Vec<serde_json::Value>, Written), EngineError> {
        let written = self.finish_write(key, crate::session::save::MutationFamily::Ordinary)?;
        let events = self.stamp_change(key, op_id, undo_of, events)?;
        Ok((result, written.sequence, events, written))
    }

    /// Stamp a change's events as this engine's own, each one fact of the
    /// write `op_id`: `origin.transaction` counts them, and an undo's carry
    /// the `opId` it undid. One `at` for all of them, as `publishChange`
    /// reads the time once.
    fn stamp_change(
        &self,
        key: &SessionKey,
        op_id: &str,
        undo_of: Option<String>,
        events: Vec<serde_json::Value>,
    ) -> Result<Vec<serde_json::Value>, EngineError> {
        use crate::session::save;

        let session = self.sessions.session(key)?;
        let at = crate::clock::format_iso_instant(self.clock.now().epoch_millis);
        let count = events.len();
        events
            .into_iter()
            .enumerate()
            .map(|(index, mut event)| {
                let origin = save::EventOrigin {
                    kind: save::OriginKind::Local,
                    session_id: session.session_id().to_owned(),
                    subject: None,
                    at: at.clone(),
                    server_sequence: None,
                    transaction: Some(save::EventTransaction {
                        id: op_id.to_owned(),
                        index,
                        count,
                    }),
                    undo_of: undo_of.clone(),
                };
                event["origin"] = value(&origin)?;
                Ok(event)
            })
            .collect()
    }

    /// Answer `result` with a notice beside it in the envelope: the
    /// signing notices, which follow a call that is not a mutation.
    /// Like a write's, the notice is the one fact of an `opId`
    /// (`publishWrite(write.opId, …)`): one the host mints, as upstream's
    /// main thread mints one for a call that names none.
    fn answer_with_notice(
        &self,
        key: &SessionKey,
        op_id: &str,
        result: serde_json::Value,
        notice: crate::session::save::DocumentEventInit,
        payloads: Vec<Vec<u8>>,
    ) -> Result<Reply, EngineError> {
        let event = self.stamp_write(key, op_id, notice)?;
        Ok(Reply { result, event: Some(event), payloads, checkpoint: None })
    }

    /// The open document behind a key.
    fn document(&self, key: &SessionKey) -> Result<&pdfium::Document, EngineError> {
        Ok(self.sessions.session(key)?.document()?.document())
    }

    /// Run a closure over one page, named by object number.
    fn on_page(
        &mut self,
        key: &SessionKey,
        body: &serde_json::Value,
        read: impl FnOnce(&dyn crate::access::PageAccess) -> Result<serde_json::Value, EngineError>,
    ) -> Result<Reply, EngineError> {
        let page = page_field(body)?;
        let opened = self.sessions.session(key)?.acquire_page(page)?;
        Ok(ok(read(&opened)?))
    }

    /// The same for a closure whose result is not JSON.
    fn on_page_raw<T>(
        &mut self,
        key: &SessionKey,
        body: &serde_json::Value,
        read: impl FnOnce(&dyn crate::access::PageAccess) -> Result<T, EngineError>,
    ) -> Result<T, EngineError> {
        let page = page_field(body)?;
        let opened = self.sessions.session(key)?.acquire_page(page)?;
        read(&opened)
    }

    /// Open a layer over a base document.
    ///
    /// Two frames, one path: the base arrives either as bytes or as a path,
    /// and everything after that is identical. The base is registered under
    /// its OWN key rather than the layer's, because several layer sessions
    /// over one base should share the one open document, which is the whole
    /// reason the base registry exists.
    ///
    /// `WorkerHost.handleOpen`: the session is `docId` with the optional
    /// `layerName`, and `layer` (`LayerOpenSource`) says what the layer
    /// starts from. Its bytes, for a `raw-delta` or an `artifact`, are the
    /// payload after the base's: payload 1 beside `open.layerMemBase`'s base
    /// bytes, payload 0 for `open.layerFileBase`. `baseSha256` is an identity
    /// claim that saves the runtime a hash pass; this engine does not take
    /// it.
    fn open_layer(
        &mut self,
        header: &RequestHeader,
        body: &serde_json::Value,
        mut payloads: Payloads,
    ) -> Result<serde_json::Value, EngineError> {
        let key = header.key()?;
        let options = OpenOptions::parse(body)?;
        let base_key = string_field(body, "baseKey")?;
        let password: Option<String> = optional(body, "password")?;
        let file_base = header.kind == "open.layerFileBase";
        let source = layer_source(body, &mut payloads, if file_base { 0 } else { 1 })?;
        let sync = SyncOpenRequest::parse(body)?;
        let layer = match (&sync, &source) {
            (None, _) => crate::features::sync::LayerHashSource::None,
            (Some(_), crate::session::document::LayerOpenSource::Fresh) => {
                crate::features::sync::LayerHashSource::None
            }
            (Some(_), crate::session::document::LayerOpenSource::RawDelta(bytes))
            | (Some(_), crate::session::document::LayerOpenSource::Artifact(bytes)) => {
                crate::features::sync::LayerHashSource::Bytes(bytes.clone())
            }
            (Some(_), crate::session::document::LayerOpenSource::ArtifactFile(path)) => {
                crate::features::sync::LayerHashSource::File(path.clone())
            }
        };

        let authority = open_authority(body)?;
        let opened = if file_base {
            let path = string_field(body, "basePath")?;
            self.sessions.open_layer_file_from(
                key.clone(),
                &base_key,
                std::path::Path::new(&path),
                &source,
                password.as_deref(),
                authority,
            )
        } else {
            // The base bytes are a payload, never a JSON field, for the same
            // reason `open.fatMem`'s are.
            let bytes = payload(&payloads, 0, "the base document")?;
            self.sessions.open_layer_memory_from(
                key.clone(),
                &base_key,
                bytes,
                &source,
                password.as_deref(),
                authority,
            )
        };
        self.parked_or(&key, opened)?;
        let recovery = self.keep_sync_on_open(&key, sync, layer);
        self.open_answer(&key, options, password.as_deref(), recovery)
    }

    /// `handleOpen`'s sync: a session that opened keeps its sync now, a
    /// parked one once it is unlocked (`keepSync`, `lockedSync`). No key is
    /// read yet. Answers the recovery an open session asked for, and its
    /// order, for the open answer to check (`keepSync`'s recovery).
    fn keep_sync_on_open(
        &mut self,
        key: &SessionKey,
        sync: Option<SyncOpenRequest>,
        layer: crate::features::sync::LayerHashSource,
    ) -> Option<(serde_json::Value, crate::sync::state::SyncOrdering)> {
        if let Some(session) = self.sessions.configure(key) {
            session.set_annotation_name_prefix(
                sync.as_ref().and_then(|sync| sync.prefix.clone()).unwrap_or_default(),
            );
        }
        let Some(SyncOpenRequest { session: Some(sync_session), order, recovery, .. }) = sync
        else {
            return None;
        };
        let sync = SyncOpen { session: sync_session, layer, order, recovery };
        if self.sessions.is_locked(key) {
            self.locked_sync.insert(key.clone(), sync);
            return None;
        }
        let session = self.sessions.configure(key)?;
        session.keep_sync(sync.session, sync.layer, sync.order);
        sync.recovery.map(|recovery| (recovery, sync.order))
    }

    /// The sync a parked session asked for, kept once it is unlocked with
    /// the permission word the password grants (`keepSync` at unlock).
    /// Answers the base a recovery restores onto (`recoveryBase`).
    fn keep_unlocked_sync(
        &mut self,
        key: &SessionKey,
        sync: Option<SyncOpen>,
        pdf_permissions_bits: Option<u32>,
    ) -> Result<Option<crate::sync::types::SyncBase>, EngineError> {
        let Some(SyncOpen { session: sync_session, layer, order, recovery }) = sync else {
            return Ok(None);
        };
        self.sessions.session_mut(key)?.keep_sync(sync_session, layer, order);
        match recovery {
            Some(recovery) => self.authorize_recovery(key, &recovery, order, pdf_permissions_bits),
            None => Ok(None),
        }
    }

    /// `keepSync`'s recovery: only an identified server writer whose scope
    /// and the file's permissions grant every right a sync needs may
    /// restore, once, and the open answers the base it restores onto
    /// (`recoveryBase`). Every input arrives here with its actual PDF
    /// permissions, a parked open's included. `null` asks for none.
    fn authorize_recovery(
        &mut self,
        key: &SessionKey,
        recovery: &serde_json::Value,
        order: crate::sync::state::SyncOrdering,
        pdf_permissions_bits: Option<u32>,
    ) -> Result<Option<crate::sync::types::SyncBase>, EngineError> {
        use crate::features::signature::types::SignedDocumentPolicy;
        if recovery.is_null() {
            return Ok(None);
        }
        let user_id = recovery.get("userId").and_then(serde_json::Value::as_str);
        let scope = recovery.get("scope").and_then(serde_json::Value::as_array);
        let (Some(user_id), Some(scope)) = (user_id, scope) else {
            return Err(unidentified_writer());
        };
        if order != crate::sync::state::SyncOrdering::Server || user_id.trim().is_empty() {
            return Err(unidentified_writer());
        }
        // `validateScopeArray`: every entry a scope string.
        let scope: Vec<String> = scope
            .iter()
            .map(|entry| entry.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or_else(|| {
                EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    "invalid scope: not a string",
                )
            })?;
        let flags = crate::auth::scope::permission_flags_of(pdf_permissions_bits.map(i64::from));
        let mut authority =
            SessionAuthority::new(&scope, Default::default(), flags).map_err(|e| {
                EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    format!("invalid scope: {e}"),
                )
            })?;
        let session = self.sessions.session(key)?;
        let protect = session.signed_document_policy() == SignedDocumentPolicy::Protect;
        // `probeProtection(session, sync)`: recovery could modify the
        // opening document before the first read, so an unreadable
        // signature model fails it.
        let protection = match session.authority().document_protection() {
            Some(protection) => Some(protection.clone()),
            None if protect => Some(crate::features::signature::reader::read_protection(
                session.document()?.document(),
            )?),
            None => None,
        };
        let enforced = protection.as_ref().filter(|_| protect);
        authority.set_protection(enforced.cloned());
        for capability in crate::sync::rights::SYNC_OUTGOING_CAPABILITIES
            .iter()
            .chain(&crate::sync::rights::SYNC_INCOMING_CAPABILITIES)
        {
            let capability = DocCapability::parse(capability).expect("a sync capability");
            if authority.allows(capability) {
                continue;
            }
            if let Some(enforced) = enforced
                && crate::features::signature::protection::protected_capabilities(Some(enforced))
                    .contains(&capability)
            {
                return Err(EngineError::with_message(
                    EngineErrorCode::ProtectedDocument,
                    crate::features::signature::protection::describe_protection(
                        capability, enforced,
                    ),
                ));
            }
            return Err(EngineError::permission_denied(
                capability.as_str(),
                Some("engine-local"),
                None,
            ));
        }
        let session = self.sessions.session(key)?;
        let tracker = require_sync_tracker(session, key)?;
        self.restoring.insert(key.clone(), user_id.to_owned());
        let base = tracker.borrow_mut().base(session)?;
        Ok(Some(base))
    }

    /// `WorkerHost.restoreSync`: the one restore a fresh authorized open or
    /// unlock asked for. A checkpoint is written onto the opening PDF in a
    /// transaction of its own; then, with a checkpoint or `null`, the
    /// document counts what storage holds. Answers whether a submission
    /// waits.
    fn restore_sync(
        &mut self,
        key: &SessionKey,
        body: &serde_json::Value,
        payloads: &Payloads,
        cancel: &CancelToken,
    ) -> Result<bool, EngineError> {
        let checkpoint = match body.get("checkpoint") {
            Some(serde_json::Value::Null) => None,
            Some(checkpoint @ serde_json::Value::Object(_)) => Some(checkpoint),
            _ => {
                return Err(EngineError::with_message(
                    EngineErrorCode::WireFormat,
                    "'checkpoint' is not a SyncCheckpoint or null",
                ));
            }
        };
        let resources = checkpoint
            .filter(|checkpoint| checkpoint.get("resources").is_some_and(|r| !r.is_null()))
            .map(|checkpoint| sync_resources_field(checkpoint, payloads))
            .transpose()?;
        self.sessions.session(key)?;
        let Some(user_id) = self.restoring.remove(key) else {
            return Err(EngineError::with_message(
                EngineErrorCode::Conflict,
                "sync: no restore requested",
            ));
        };
        let op_id = self.ids.next_uuid_v4()?;
        let session = self.sessions.session_mut(key)?;
        let tracker = require_sync_tracker(session, key)?;
        if let Some(checkpoint) = checkpoint {
            let services = crate::features::sync::tracker::SyncServices {
                fonts: self.fonts.as_ref(),
                clock: self.clock.as_ref(),
                ids: self.ids.as_ref(),
            };
            session.begin_transaction(op_id)?;
            tracker.borrow_mut().begin_job(true, None);
            let restored = tracker
                .borrow_mut()
                .restore(session, checkpoint, resources.as_ref(), &user_id, cancel, &services)
                .and_then(|changed| {
                    #[cfg(feature = "call-count")]
                    crate::features::sync::probe::restored(changed);
                    session.commit_transaction().map(|()| changed)
                });
            let restored = match restored {
                Ok(changed) => {
                    tracker.borrow_mut().end_job(true);
                    if changed {
                        session.note_mutation();
                    }
                    Ok(())
                }
                Err(error) => {
                    if session.in_transaction() {
                        session.abort_transaction();
                    }
                    tracker.borrow_mut().end_job(false);
                    Err(error)
                }
            };
            tracker.borrow().write_ended();
            restored?;
        }
        tracker.borrow_mut().track_checkpoints()?;
        let has_pending = tracker.borrow().has_pending();
        Ok(has_pending)
    }

    /// `disposeSession`: end one session, and whatever its open asked of
    /// its sync.
    fn dispose_session(&mut self, key: &SessionKey) {
        self.sessions.close_layer(key);
        self.locked_sync.remove(key);
        self.restoring.remove(key);
    }

    /// `WorkerHost.handleOpen`: a password failure is a state, not an
    /// error. The registry parked the session with its key and how to load
    /// it, so an error here would make a caller tear down something that is
    /// waiting for a password; the open answers locked instead.
    fn parked_or(
        &self,
        key: &SessionKey,
        opened: Result<(), EngineError>,
    ) -> Result<(), EngineError> {
        match opened {
            Err(error)
                if crate::session::registry::is_password_open_error(&error)
                    && self.sessions.is_locked(key) =>
            {
                Ok(())
            }
            other => other,
        }
    }

    fn open_fat_memory(
        &mut self,
        header: &RequestHeader,
        body: &serde_json::Value,
        mut payloads: Payloads,
    ) -> Result<serde_json::Value, EngineError> {
        // The document's bytes are the first payload, never a field: a PDF
        // base64'd through JSON is the same megabytes twice.
        if payloads.is_empty() {
            return Err(EngineError::with_message(
                EngineErrorCode::WireFormat,
                "an open carries the document's bytes as its first payload",
            ));
        }
        let bytes = payloads.remove(0);
        let password = body.get("password").and_then(serde_json::Value::as_str);
        let key = header.key()?;
        let options = OpenOptions::parse(body)?;
        let authority = open_authority(body)?;
        let sync = SyncOpenRequest::parse(body)?;
        let opened = self.sessions.open_memory(key.clone(), bytes, password, authority);
        self.parked_or(&key, opened)?;
        let recovery =
            self.keep_sync_on_open(&key, sync, crate::features::sync::LayerHashSource::None);
        self.open_answer(&key, options, password, recovery)
    }

    /// The open answer (`{ tag: 'open', docId, security, protection,
    /// recoveryBase?, objectNumbers?, lastObjectNumber? }`), once the
    /// session for `key` exists, open or parked.
    ///
    /// `WorkerHost.handleOpen` sets the session's object number authority
    /// and signed-document policy before it loads, so a parked session keeps
    /// them; and only an open that loaded hands out the numbers it asked
    /// for and reports the layer's last object number. Any failure once the
    /// session exists, a refused recovery or a failed reserve, fails the
    /// open and disposes the session (`disposeSession`), as upstream's does.
    /// A parked open answers the security probe alone (no `protection`),
    /// and `passwordRejected` when a password was given and was wrong.
    fn open_answer(
        &mut self,
        key: &SessionKey,
        options: OpenOptions,
        password: Option<&str>,
        recovery: Option<(serde_json::Value, crate::sync::state::SyncOrdering)>,
    ) -> Result<serde_json::Value, EngineError> {
        // `handleOpen`: a failure once the document loaded leaves no
        // session (`disposeSession`).
        let answered = self.open_answer_of(key, options, password, recovery);
        if answered.is_err() {
            self.dispose_session(key);
        }
        answered
    }

    fn open_answer_of(
        &mut self,
        key: &SessionKey,
        options: OpenOptions,
        password: Option<&str>,
        recovery: Option<(serde_json::Value, crate::sync::state::SyncOrdering)>,
    ) -> Result<serde_json::Value, EngineError> {
        if let Some(session) = self.sessions.configure(key) {
            session.set_object_number_authority(options.object_numbers);
            session.set_signed_document_policy(options.signed_document_policy);
        }
        let security = self.security_on_open(key, password)?;
        let mut answer = serde_json::json!({
            "docId": key.doc_id,
            "security": value(&security)?,
        });
        if self.sessions.is_locked(key) {
            if password.is_some_and(|password| !password.is_empty()) {
                answer["passwordRejected"] = serde_json::Value::Bool(true);
            }
            return Ok(answer);
        }
        answer["protection"] = self.protection_of(key);
        if let Some((recovery, order)) = recovery {
            let bits = security.pdf_permissions_bits;
            if let Some(base) = self.authorize_recovery(key, &recovery, order, bits)? {
                answer["recoveryBase"] = value(&base)?;
            }
        }
        let session = self.sessions.session_mut(key)?;
        if let Some(count) = options.reserve_object_numbers {
            answer["objectNumbers"] = value(&session.reserve_object_numbers(count)?)?;
        }
        if let Some(last) = session.last_object_number()? {
            answer["lastObjectNumber"] = serde_json::json!(last);
        }
        Ok(answer)
    }

    /// `pages.workingSet` (`WorkerHost.setWorkingSet`): what `view` shows of
    /// an open session's pages, replacing its last set. Upstream looks the
    /// session up first and never answers, so a request for no open session,
    /// or one it cannot read, changes nothing and reports nothing.
    fn set_working_set(&mut self, header: &RequestHeader, body: &serde_json::Value) {
        let Ok(key) = header.key() else { return };
        let Ok(session) = self.sessions.session(&key) else { return };
        let Some(pool) = session.page_pool() else { return };
        let view: Option<String> = optional(body, "view").ok().flatten();
        let pages: Option<Vec<crate::session::pages::WorkingSetPage>> =
            optional(body, "pages").ok().flatten();
        if let (Some(view), Some(pages)) = (view, pages) {
            pool.set_working_set(&view, &pages);
        }
    }

    /// What an open document's signatures forbid (`WorkerHost.probeProtection`):
    /// the empty protection for an unsigned one, `null` for a locked or
    /// unreadable one.
    fn protection_of(&self, key: &SessionKey) -> serde_json::Value {
        self.sessions
            .session(key)
            .ok()
            .and_then(|s| s.authority().document_protection())
            .and_then(|p| serde_json::to_value(p).ok())
            .unwrap_or(serde_json::Value::Null)
    }

    /// The security probe an open reports.
    ///
    /// An open answers with one because the client handle comes up carrying
    /// it: a viewer decides whether to show a password prompt from this, and
    /// a second round trip to ask would be a visible delay on every document.
    ///
    /// A password-parked session reports `password required` rather than
    /// failing the open. That is a STATE, not an error: the session holds its
    /// key and its bytes, and a later `document.checkPasswordPermissions`
    /// does the actual load without transferring the document again.
    ///
    /// An open session reports what its password grants
    /// (`checkPasswordPermissions(session, password ?? '')`): the owner
    /// password, every permission.
    fn security_on_open(
        &self,
        key: &SessionKey,
        password: Option<&str>,
    ) -> Result<crate::features::security::state::SecurityProbeInfo, EngineError> {
        use crate::features::security::reader::{PasswordMode, check_password, read_live};
        use crate::features::security::state::password_blocked;

        let session = match self.sessions.session(key) {
            Ok(session) => session,
            // `session` refuses a locked one with `DocPasswordRequired`
            // rather than serving it, which is the parked case and the one
            // answer worth turning back into a probe.
            Err(error) if error.is(EngineErrorCode::DocPasswordRequired) => {
                return Ok(password_blocked(self.clock.now().epoch_millis));
            }
            Err(error) => return Err(error),
        };
        let document = session.document()?.document();
        let clock = self.clock.as_ref();
        Ok(check_password(document, password.unwrap_or(""), PasswordMode::Any, clock)
            .unwrap_or_else(|_| read_live(document, clock)))
    }

    /// `WorkerHost.handleClose`: every session of the document, answered
    /// with the tag alone (`{ tag: 'close' }`), which this wire spells as a
    /// null result. Closing nothing is the state the caller asked for.
    fn close_document(&mut self, header: &RequestHeader) -> Result<serde_json::Value, EngineError> {
        let doc_id = header.doc_id.as_deref().ok_or_else(|| {
            EngineError::with_message(EngineErrorCode::WireFormat, "a close names no document")
        })?;
        self.sessions.close_document(doc_id);
        self.locked_sync.retain(|key, _| key.doc_id != doc_id);
        self.restoring.retain(|key, _| key.doc_id != doc_id);
        Ok(serde_json::Value::Null)
    }

    /// `WorkerHost.handleLayerClose`: one session, answered as `close` is.
    fn close_layer(&mut self, header: &RequestHeader) -> Result<serde_json::Value, EngineError> {
        let key = header.key()?;
        self.dispose_session(&key);
        Ok(serde_json::Value::Null)
    }
}

/// What finishing a write leaves beside its answer (`finishMutation`): the
/// sequence, and the layer artifact as the answer names it, with its bytes.
struct Written {
    sequence: u64,
    artifact: Option<(&'static str, serde_json::Value)>,
    payloads: Payloads,
    /// The characters the write drew with no font (`session.missingCharacters()`).
    missing_characters: Vec<String>,
    /// Whether the fonts a tracked session's list shows changed.
    fonts_changed: bool,
    /// What the write sends, on a session that keeps its sync
    /// (`SyncWriteFacts`).
    sync: Option<serde_json::Value>,
}

impl Written {
    /// `answer`, naming the artifact beside its own fields
    /// (`{ ...payload, ...saved.payload }`), its bytes the payloads.
    fn respond(self, mut answer: serde_json::Value) -> Reply {
        // `withMissingCharacters`: in the result's meta, when there are any,
        // it has a meta, and that meta doesn't already say (a change's
        // result says per op, and for the whole change).
        if !self.missing_characters.is_empty()
            && let Some(meta) = answer
                .get_mut("result")
                .and_then(|result| result.get_mut("meta"))
                .and_then(serde_json::Value::as_object_mut)
            && !meta.contains_key("missingCharacters")
        {
            meta.insert("missingCharacters".into(), serde_json::json!(self.missing_characters));
        }
        if self.fonts_changed {
            answer["fontsChanged"] = serde_json::Value::Bool(true);
        }
        if let Some(sync) = self.sync {
            answer["sync"] = sync;
        }
        if let Some((name, artifact)) = self.artifact {
            answer[name] = artifact;
        }
        Reply::new(answer, self.payloads)
    }
}

/// The sync of the document `key` names (`requireSyncTracker`).
fn require_sync_tracker(
    session: &crate::session::document::DocumentSession,
    key: &SessionKey,
) -> Result<std::rc::Rc<std::cell::RefCell<crate::features::sync::SyncTracker>>, EngineError> {
    session.sync_tracker().cloned().ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("document {} was not opened to keep its sync", key.doc_id),
        )
    })
}

/// What the write just made sends, on a session that keeps its sync
/// (`syncWriteOf`): its records, in page space, and their bytes as
/// payloads from 0.
fn sync_write_of(
    session: &crate::session::document::DocumentSession,
) -> Result<(Option<serde_json::Value>, Payloads), EngineError> {
    let Some(tracker) = session.sync_tracker() else { return Ok((None, Vec::new())) };
    let Some(local) = tracker.borrow_mut().take_local_write() else {
        return Ok((None, Vec::new()));
    };
    let (resources, payloads) = resources_as_payloads(local.resources, 0);
    let mut facts = serde_json::json!({
        "opId": local.op_id,
    });
    // A server submission waits for `sync.pending` (`enqueued`).
    if local.enqueued {
        facts["enqueued"] = serde_json::json!(true);
    }
    let rest = serde_json::json!({
        "records": value(&local.records)?,
        "resources": resources,
        "settled": written_in_page_space(session, local.settled)?,
    });
    if let (Some(facts), serde_json::Value::Object(rest)) = (facts.as_object_mut(), rest) {
        facts.extend(rest);
    }
    if let Some(base) = &local.base {
        facts["base"] = value(base)?;
    }
    Ok((Some(facts), payloads))
}

/// Writes sync made, each in page space against the document as it is now
/// (`writtenInPageSpace`), as `SyncWrittenItem`s.
fn written_in_page_space(
    session: &crate::session::document::DocumentSession,
    written: Vec<crate::features::sync::write_plan::SyncWritten>,
) -> Result<serde_json::Value, EngineError> {
    let owned = session.document()?;
    let mut boxes = crate::features::sync::session_view::BoxCache::default();
    let mut box_of = |page| boxes.of(owned, page);
    let items = written
        .into_iter()
        .map(|written| {
            let item =
                crate::page_space::boundary::change_item_in_page_space(written.item, &mut box_of)?;
            Ok(serde_json::json!({ "session": written.session, "item": value(&item)? }))
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(serde_json::Value::Array(items))
}

/// Resource bytes by id as the wire answers them: each id names its
/// payload, counted from `first`.
fn resources_as_payloads(
    resources: indexmap::IndexMap<String, Vec<u8>>,
    first: usize,
) -> (serde_json::Value, Payloads) {
    let mut named = serde_json::Map::new();
    let mut payloads = Vec::with_capacity(resources.len());
    for (id, bytes) in resources {
        named.insert(id, serde_json::json!({ "payload": first + payloads.len() }));
        payloads.push(bytes);
    }
    (serde_json::Value::Object(named), payloads)
}

/// The authority an open request asks for, from its `scope` and
/// `identity`: a fat open and a layer open alike, as upstream builds every
/// handle's scope context in one place (`LocalEngine.openResult`,
/// `packages/engine/main/src/LocalEngine.ts:384-394`, which `open.fatMem`
/// and `open.layerMemBase` both answer through). A native extension of the
/// wire: the TypeScript enforces scope in `engine/main`, above the worker,
/// and a native host has no such layer. Absent is what the file allows, as
/// upstream's local engine opens without one (`DEFAULT_LOCAL_SCOPE`).
fn open_authority(body: &serde_json::Value) -> Result<SessionAuthority, EngineError> {
    let scope: Vec<String> = optional(body, "scope")?.unwrap_or_else(|| {
        crate::session::authority::DEFAULT_LOCAL_SCOPE.iter().map(|s| s.to_string()).collect()
    });
    let identity: WireIdentity = optional(body, "identity")?.unwrap_or_default();
    SessionAuthority::new(&scope, identity.into(), Default::default()).map_err(|e| {
        EngineError::with_message(EngineErrorCode::InvalidArg, format!("invalid scope: {e}"))
    })
}

/// Why a write to a server-ordered document may not queue a submission
/// (`syncDeliveryError`): the one its caller sent, or, as `withSyncAsk`
/// works it out, the first right to send or settle one the session lacks.
/// Only for a write, and never for `sync.answer` or `sync.apply`, which
/// queue nothing.
fn sync_delivery_error(
    session: &crate::session::document::DocumentSession,
    tracker: &crate::features::sync::SyncTracker,
    header: &RequestHeader,
    body: &serde_json::Value,
) -> Result<Option<EngineError>, EngineError> {
    if let Some(sent) = body.get("syncDeliveryError").filter(|e| !e.is_null()) {
        return serde_json::from_value(sent.clone()).map(Some).map_err(|e| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("'syncDeliveryError' is not an error: {e}"),
            )
        });
    }
    if !tracker.is_server_ordered() || matches!(header.kind.as_str(), "sync.answer" | "sync.apply")
    {
        return Ok(None);
    }
    for capability in [
        DocCapability::DocAnnotateRead,
        DocCapability::DocDownload,
        DocCapability::DocAnnotateModify,
        DocCapability::DocAnnotateImport,
    ] {
        if let Err(refused) = session.require(capability) {
            return Ok(Some(refused));
        }
    }
    Ok(None)
}

/// `keepSync`'s refusal of a recovery that names no server writer.
fn unidentified_writer() -> EngineError {
    EngineError::with_message(
        EngineErrorCode::InvalidArg,
        "sync: recovery requires an identified server writer",
    )
}

/// `checkpoint` as the reply envelope spells it (decisions.md CU-C4d-D1):
/// `effective`, `keptAside` and `pending` as ordered `[key, value]` pairs,
/// `null` removing the entry; `resources` by id as the payload holding the
/// bytes, appended to `payloads`; `released` as a list. `None` is
/// upstream's `checkpoint: null`.
fn checkpoint_wire(
    changes: Option<crate::sync::SyncCheckpointChanges>,
    payloads: &mut Payloads,
) -> serde_json::Value {
    let Some(changes) = changes else { return serde_json::Value::Null };
    let rows = |rows: &indexmap::IndexMap<String, Option<crate::sync::types::SyncRecord>>| {
        rows.iter()
            .map(|(key, row)| serde_json::json!([key, row.as_ref().map(|row| row.as_value())]))
            .collect::<Vec<_>>()
    };
    let pending: Vec<serde_json::Value> = changes
        .pending
        .iter()
        .map(|(id, stored)| {
            let stored = stored.as_ref().map(|stored| {
                serde_json::to_value(stored).expect("a stored submission serializes to JSON")
            });
            serde_json::json!([id, stored])
        })
        .collect();
    let mut resources = serde_json::Map::new();
    // The bytes move from the batch to the payloads: no copy.
    for (id, bytes) in changes.resources {
        resources.insert(id, serde_json::json!({ "payload": payloads.len() }));
        payloads.push(bytes);
    }
    serde_json::json!({
        "effective": rows(&changes.effective),
        "keptAside": rows(&changes.kept_aside),
        "pending": pending,
        "resources": resources,
        "released": changes.released,
    })
}

/// A `sync.apply`'s `records`, each as it came.
fn sync_records_field(
    body: &serde_json::Value,
) -> Result<Vec<crate::sync::types::SyncRecord>, EngineError> {
    let records = body.get("records").and_then(serde_json::Value::as_array).ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::WireFormat, "'records' is not a SyncRecord[]")
    })?;
    Ok(records.iter().cloned().map(crate::sync::types::SyncRecord::from_value).collect())
}

/// A `sync.apply`'s `resources`: each id names the payload its bytes are.
fn sync_resources_field(
    body: &serde_json::Value,
    payloads: &Payloads,
) -> Result<indexmap::IndexMap<String, Vec<u8>>, EngineError> {
    let mut found = indexmap::IndexMap::new();
    let Some(resources) = body.get("resources").filter(|r| !r.is_null()) else {
        return Ok(found);
    };
    let resources = resources.as_object().ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::WireFormat,
            "'resources' is not a map of payloads",
        )
    })?;
    for (id, named) in resources {
        let index = named.get("payload").and_then(serde_json::Value::as_u64).ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("resource {id} names no payload"),
            )
        })?;
        found.insert(id.clone(), payload(payloads, index as usize, "a sync resource")?.to_vec());
    }
    Ok(found)
}

/// A successful response with no payloads, which is most of them.
fn ok(result: serde_json::Value) -> Reply {
    Reply::new(result, Vec::new())
}

/// Serialize an operation's result into the envelope's `result`.
fn value<T: Serialize>(result: &T) -> Result<serde_json::Value, EngineError> {
    serde_json::to_value(result).map_err(|e| {
        EngineError::with_message(
            EngineErrorCode::WireFormat,
            format!("the result could not be serialized: {e}"),
        )
    })
}

/// A raster as `PageRaster` (`raster` in the render answers), its pixels
/// the response's `payload`-th payload as its `data`.
fn raster_json(
    raster: &crate::features::render::raster::PageRaster,
    payload: usize,
) -> serde_json::Value {
    serde_json::json!({
        "width": raster.width,
        "height": raster.height,
        "stride": raster.stride,
        // The renderer asks PDFium for RGBA with straight alpha.
        "color": "rgba8",
        "premultipliedAlpha": false,
        "data": { "payload": payload },
    })
}

/// An encoded image as `EncodedImageWire` (`image` in the encoded answers,
/// `encodeRaster`), its bytes the response's `payload`-th payload.
fn encoded_json(
    encoded: &crate::features::server::EncodedImage,
    payload: usize,
) -> serde_json::Value {
    serde_json::json!({
        "mimeType": encoded.content_type,
        "width": encoded.width,
        "height": encoded.height,
        "bytes": { "payload": payload },
    })
}

/// A response carrying one decoded embedded file.
///
/// The metadata rides in the JSON and the bytes in a payload, so a caller can
/// show the name and the type without waiting for a copy of a file it may be
/// about to hand straight to a download.
fn attachment_response(file: crate::features::files::attachments::AttachmentContent) -> Reply {
    Reply::new(
        serde_json::json!({
            "name": file.name,
            "mimeType": file.mime_type,
            "size": file.size,
        }),
        vec![file.bytes],
    )
}

/// A response whose whole result is bytes.
///
/// The JSON carries the length so a host can size its copy before reading
/// the payload, which is what a transferable buffer on the other side wants.
/// A bundle as a read answers it (`{ tag, bundle }` without its tag): its
/// manifest, and each resource a payload of the response, `{ "payload": n }`,
/// in order.
fn bundle_response(bundle: crate::features::transfer::Bundle) -> Reply {
    let mut answer = bundle.manifest;
    let mut payloads = Vec::with_capacity(bundle.resources.len());
    let mut resources = serde_json::Map::new();
    for (id, bytes) in bundle.resources {
        resources.insert(id, serde_json::json!({ "payload": payloads.len() }));
        payloads.push(bytes);
    }
    answer.insert("resources".into(), serde_json::Value::Object(resources));
    Reply::new(serde_json::json!({ "bundle": answer }), payloads)
}

/// A `sync.apply`'s `author`, if it has one. An author whose user id or
/// scope is not the shape `assertSyncAuthor` takes, or whose `namePrefix`
/// is `null`, is `InvalidArg`, as there, before the rest of it is read; any
/// other misshapen field is the `WireFormat` every field gets.
fn sync_author_field(
    body: &serde_json::Value,
) -> Result<Option<crate::sync::rights::SyncAuthorContext>, EngineError> {
    let Some(author) = body.get("author").filter(|author| !author.is_null()) else {
        return Ok(None);
    };
    let named = author["author"]["identity"]["userId"]
        .as_str()
        .is_some_and(|id| !id.trim_matches(crate::js_number::is_js_space).is_empty());
    if !named {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a sync author needs a user id: who last changed an annotation is the author of the record",
        ));
    }
    let scoped = author["author"]["scope"]
        .as_array()
        .is_some_and(|scope| scope.iter().all(serde_json::Value::is_string));
    if !scoped {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a sync author needs a scope array",
        ));
    }
    // `optional` would read a `null` as no prefix, and the record could then
    // create under any name.
    if author["author"].get("namePrefix").is_some_and(serde_json::Value::is_null) {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "an annotation name prefix must be nonempty text without a null character",
        ));
    }
    optional(body, "author")
}

/// Whether a JSON value is truthy in JavaScript, for the prepare's gate,
/// which reads `input.field` and `input.certify` as conditions.
fn js_truthy(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => true,
    }
}

/// `gate('sign-some-field')` (`ScopeGuard.assertSomeFieldWrite('sign')`):
/// the session may sign some signature field, its group's or any; the
/// write checks which.
fn require_some_signing(
    session: &crate::session::document::DocumentSession,
) -> Result<(), EngineError> {
    if session.authority().allows_some_field_write(crate::auth::scope::FieldWriteAction::Sign) {
        return Ok(());
    }
    session.require(DocCapability::DocSign)
}

/// `assertRewriteKeepsSignatures`: a rewrite drops every revision, and with
/// them every signature, so a signed document refuses it unless the session
/// permits breaking signatures (`signedDocumentPolicy: 'permit'`). A
/// document whose signatures cannot be read is not known to be signed.
fn assert_rewrite_keeps_signatures(
    session: &crate::session::document::DocumentSession,
    mode: crate::features::save::SaveMode,
) -> Result<(), EngineError> {
    use crate::features::signature::types::SignedDocumentPolicy;
    if mode != crate::features::save::SaveMode::Rewrite
        || session.signed_document_policy() != SignedDocumentPolicy::Protect
    {
        return Ok(());
    }
    let protection =
        crate::features::signature::reader::read_protection(session.document()?.document()).ok();
    if protection.is_some_and(|protection| protection.judged.is_some()) {
        return Err(EngineError::with_message(
            EngineErrorCode::ProtectedDocument,
            "the document is signed: a rewrite save would void every signature (use an incremental save)",
        ));
    }
    Ok(())
}

/// The bytes a request's resource names, `{ "payload": n }`.
/// `signatureAppearanceOfRequest`: the mark a `forms.setSignatureAppearance`
/// request carries, in the spelling its caller chose: its `appearance` (the
/// mark's payload, or `null` for no mark), or its `pdf` as `{ pdf }`.
fn signature_appearance_of_request(
    body: &serde_json::Value,
) -> Result<Option<crate::features::changes::op::SignatureAppearance>, EngineError> {
    use crate::features::changes::op::{ResourceBytes, SignatureAppearance};
    let resource = |value: &serde_json::Value| {
        serde_json::from_value::<ResourceBytes>(value.clone()).map_err(|e| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                format!("a signature appearance names its payload: {e}"),
            )
        })
    };
    match (body.get("appearance"), body.get("pdf")) {
        (Some(serde_json::Value::Null), _) => Ok(None),
        (Some(appearance), _) => Ok(Some(SignatureAppearance::Bytes(resource(appearance)?))),
        (None, Some(pdf)) => Ok(Some(SignatureAppearance::Pdf(resource(pdf)?))),
        (None, None) => Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a signature appearance request carries 'appearance' (the mark's bytes, or null for \
             no mark) or 'pdf'",
        )),
    }
}

fn resource_payload<'a>(
    resource: &crate::features::changes::op::ResourceBytes,
    payloads: &'a Payloads,
) -> Result<&'a [u8], EngineError> {
    match resource {
        crate::features::changes::op::ResourceBytes::Payload(index) => {
            payload(payloads, *index, "the appearance PDF")
        }
        crate::features::changes::op::ResourceBytes::Bytes(_) => Err(EngineError::with_message(
            EngineErrorCode::WireFormat,
            "a resource names its payload",
        )),
    }
}

/// `entriesOf` over each list of an `addValidationInfo` request: the lists
/// it names, each an array of `{ "payload": n }`; a list that is anything
/// else is `InvalidArg` naming it, as a list that is not an array of byte
/// arrays is upstream.
fn validation_info_input(
    body: &serde_json::Value,
    payloads: &Payloads,
) -> Result<crate::features::signature::validation_info::ValidationInfo, EngineError> {
    use crate::features::signature::validation_info::{VALIDATION_INFO_KINDS, ValidationInfo};
    let mut out = ValidationInfo::default();
    for kind in VALIDATION_INFO_KINDS {
        let name = kind.as_str();
        let not_bytes = || {
            EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("{name} must be an array of Uint8Array"),
            )
            .with_details(serde_json::json!({ "field": name }))
        };
        let list = match body.get(name) {
            None | Some(serde_json::Value::Null) => continue,
            Some(serde_json::Value::Array(list)) => list,
            Some(_) => return Err(not_bytes()),
        };
        for entry in list {
            let index = entry
                .as_object()
                .filter(|o| o.len() == 1)
                .and_then(|o| o.get("payload"))
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(not_bytes)?;
            out.get_mut(kind).push(payload(payloads, index as usize, name)?.to_vec());
        }
    }
    Ok(out)
}

/// `result`, which names `bytes` as its payload 0.
fn payload_response(result: serde_json::Value, bytes: Vec<u8>) -> Reply {
    Reply::new(result, vec![bytes])
}

fn bytes_response(bytes: Vec<u8>) -> Reply {
    Reply::new(serde_json::json!({ "size": bytes.len() }), vec![bytes])
}

fn form_model_missing() -> EngineError {
    EngineError::with_message(EngineErrorCode::Unknown, "the form model could not be loaded")
}

/// One binary input, by position.
///
/// Positional rather than keyed, because the transfer list on the other side
/// is an array and naming the slots here would invent a correspondence the
/// wire does not carry.
fn payload<'a>(payloads: &'a Payloads, index: usize, what: &str) -> Result<&'a [u8], EngineError> {
    payloads.get(index).map(Vec::as_slice).ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::WireFormat,
            format!("{what} should have arrived as payload {index}, and no payload did"),
        )
    })
}

/// One binary input, by position, moved out rather than copied. The slot is
/// left empty, so nothing may read payload `index` afterwards.
fn take_payload(payloads: &mut Payloads, index: usize, what: &str) -> Result<Vec<u8>, EngineError> {
    payloads.get_mut(index).map(std::mem::take).ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::WireFormat,
            format!("{what} should have arrived as payload {index}, and no payload did"),
        )
    })
}

/// Render options, defaulted, their target in the file's coordinates (the
/// boundary converted it).
///
/// Optional on the wire because the common render is "the page, at its own
/// size". A required field here would make the simplest request an error.
fn render_options(
    body: &serde_json::Value,
) -> Result<crate::features::render::raster::RenderOptions, EngineError> {
    Ok(optional(body, "options")?.unwrap_or_default())
}

/// One named argument, decoded.
fn field<T: for<'de> Deserialize<'de>>(
    body: &serde_json::Value,
    name: &str,
) -> Result<T, EngineError> {
    let value = body.get(name).ok_or_else(|| {
        EngineError::with_message(
            EngineErrorCode::WireFormat,
            format!("the request has no '{name}'"),
        )
    })?;
    T::deserialize(value).map_err(|e| {
        EngineError::with_message(
            EngineErrorCode::WireFormat,
            format!("'{name}' is not the shape this operation takes: {e}"),
        )
    })
}

fn string_field(body: &serde_json::Value, name: &str) -> Result<String, EngineError> {
    field(body, name)
}

/// One argument that may be absent.
///
/// Absent and null are the same answer here, because a wire that omits an
/// optional field and one that sends it as null both mean "not set", and
/// distinguishing them would make a caller's JSON serializer part of the
/// contract. Where the difference is load-bearing the operation takes a
/// [`crate::dto::Patch`] instead.
fn optional<T: for<'de> Deserialize<'de>>(
    body: &serde_json::Value,
    name: &str,
) -> Result<Option<T>, EngineError> {
    match body.get(name) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(_) => field(body, name).map(Some),
    }
}

/// What an `opId` may be: what an HTTP header carries (`OP_ID`, 1 to 255
/// visible ASCII characters).
fn check_op_id(op_id: &str) -> Result<(), EngineError> {
    let visible = op_id.bytes().all(|byte| (0x21..=0x7e).contains(&byte));
    if visible && (1..=255).contains(&op_id.len()) {
        return Ok(());
    }
    Err(op_id_refusal())
}

/// What an `opId` that is not one is refused with.
fn op_id_refusal() -> EngineError {
    EngineError::with_message(
        EngineErrorCode::InvalidArg,
        "opId must be 1 to 255 visible ASCII characters",
    )
    .with_details(serde_json::json!({ "field": "opId" }))
}

/// One change of a `document.applyChanges` request (`ServerChange`).
fn server_change(
    entry: &serde_json::Value,
    payloads: &[Vec<u8>],
) -> Result<crate::features::changes::transaction::ServerChange, EngineError> {
    use crate::features::changes::{op, record, transaction};

    let op_id: String = field(entry, "opId")?;
    check_op_id(&op_id)?;
    let mut change = op::parse_change(entry.get("change").ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::WireFormat, "a change has no 'change'")
    })?)?;
    // A resource names a payload of the request, whichever change it
    // is in.
    op::resolve_payloads(&mut change, payloads)?;
    // Each change names who it acts for (`ServerChange.authority`).
    let authority = change_authority(&field::<WireAuthority>(entry, "authority")?)?;
    let record = match entry.get("record") {
        None => None,
        Some(serde_json::Value::Null) => Some(None),
        Some(_) => Some(Some(field::<record::ChangeRecord>(entry, "record")?)),
    };
    Ok(transaction::ServerChange { op_id, change, authority, record })
}

/// A request's `ChangeAuthority`: who the change acts for, and the grants
/// each op is checked against (`null`: nothing is checked).
fn change_authority(
    wire: &WireAuthority,
) -> Result<crate::features::changes::applier::ChangeAuthority, EngineError> {
    let user_id = wire.identity.user_id.clone();
    let grants = match &wire.grants {
        None => None,
        Some(grants) => {
            let identity = IdentityClaims {
                user_id: user_id.clone(),
                group_id: wire.identity.group_id.clone(),
                groups: Vec::new(),
                display_name: wire.identity.display_name.clone(),
            };
            let mut authority =
                SessionAuthority::new(&grants.scope, identity, grants.permission_flags).map_err(
                    |e| {
                        EngineError::with_message(
                            EngineErrorCode::InvalidArg,
                            format!("the authority's scope is not valid: {e}"),
                        )
                    },
                )?;
            authority.set_protection(wire.protection.clone());
            Some(authority)
        }
    };
    let identity = IdentityClaims {
        user_id: user_id.clone(),
        group_id: wire.identity.group_id.clone(),
        groups: Vec::new(),
        display_name: wire.identity.display_name.clone(),
    };
    Ok(crate::features::changes::applier::ChangeAuthority {
        user_id,
        identity,
        grants,
        protection: wire.protection.clone(),
    })
}

/// A single verb's result: its item without the item's `type` and
/// `skipped`, as `WorkerHost` strips them.
fn strip_item(
    item: crate::features::changes::item::ChangeItem,
) -> Result<serde_json::Value, EngineError> {
    use crate::features::changes::item::ChangeItem;
    match item {
        ChangeItem::MetadataUpdate { result, .. } => value(&result),
        ChangeItem::MetadataUpdateCustom { result, .. } => value(&result),
        ChangeItem::AttachmentsCreate { attachment, meta }
        | ChangeItem::AttachmentsRestore { attachment, meta } => {
            Ok(serde_json::json!({ "attachment": value(&attachment)?, "meta": value(&meta)? }))
        }
        ChangeItem::AttachmentsDelete { meta } => Ok(serde_json::json!({ "meta": value(&meta)? })),
        // Without its `page` too, as `handleAnnotationsCreate` strips it.
        ChangeItem::AnnotationsCreate { annotation, meta, .. } => {
            Ok(serde_json::json!({ "annotation": annotation, "meta": value(&meta)? }))
        }
        // Without its `page` and `skipped`, as `handleAnnotationsUpdate`
        // strips them.
        ChangeItem::AnnotationsUpdate { annotation, appearance, meta, .. } => {
            Ok(serde_json::json!({ "annotation": annotation, "appearance": value(&appearance)?,
                "meta": value(&meta)? }))
        }
        ChangeItem::AnnotationsDelete { meta, .. } => {
            Ok(serde_json::json!({ "meta": value(&meta)? }))
        }
        ChangeItem::AnnotationsReorder { order, meta, .. } => {
            Ok(serde_json::json!({ "order": value(&order)?, "meta": value(&meta)? }))
        }
        // Only an undo answers a restore; a single verb never does.
        ChangeItem::AnnotationsRestore { annotations, meta, .. } => {
            Ok(serde_json::json!({ "annotations": annotations, "meta": value(&meta)? }))
        }
        // Without its `skipped` too, as `handleFormsReset` strips it.
        ChangeItem::FormsSetValue { field, widgets, meta }
        | ChangeItem::FormsSetDisplay { field, widgets, meta }
        | ChangeItem::FormsSetAppearanceText { field, widgets, meta }
        | ChangeItem::FormsSetSignatureAppearance { field, widgets, meta }
        | ChangeItem::FormsSetButtonImage { field, widgets, meta } => {
            Ok(serde_json::json!({ "field": field, "widgets": widgets, "meta": value(&meta)? }))
        }
        ChangeItem::FormsReset { fields, widgets, meta, .. } => {
            Ok(serde_json::json!({ "fields": fields, "widgets": widgets, "meta": value(&meta)? }))
        }
        // The rest of the form's ops: the item without its `type` and
        // `skipped`.
        item @ (ChangeItem::FormsCreate { .. }
        | ChangeItem::FormsUpdate { .. }
        | ChangeItem::FormsDelete { .. }
        | ChangeItem::FormsRestore { .. }
        | ChangeItem::FormsAddWidget { .. }
        | ChangeItem::FormsRemoveWidget { .. }
        | ChangeItem::FormsDeleteWidget { .. }
        | ChangeItem::FormsRestoreWidget { .. }
        | ChangeItem::FormsReorderWidgets { .. }
        | ChangeItem::FormsReorderCalculations { .. }
        | ChangeItem::FormsUpdateWidget { .. }
        | ChangeItem::AnnotationsImport { .. }
        | ChangeItem::AnnotationsCopy { .. }
        | ChangeItem::FormsImport { .. }
        | ChangeItem::FormsCopy { .. }
        | ChangeItem::FormsRepeat { .. }
        | ChangeItem::FormsImportValues { .. }) => {
            let mut result = value(&item)?;
            if let Some(fields) = result.as_object_mut() {
                fields.remove("type");
                fields.remove("skipped");
            }
            Ok(result)
        }
        ChangeItem::Skipped { .. } => {
            Err(EngineError::with_message(EngineErrorCode::Unknown, "a write wrote nothing"))
        }
        // The page ops have no single verb (119685ea4): only
        // `document.apply` runs them, and it answers the items whole.
        ChangeItem::PagesRotate { .. }
        | ChangeItem::PagesSetScale { .. }
        | ChangeItem::PagesReorder { .. }
        | ChangeItem::PagesDelete { .. }
        | ChangeItem::PagesInsertBlank { .. }
        | ChangeItem::PagesInsert { .. }
        | ChangeItem::PagesCopy { .. }
        | ChangeItem::PagesRestore { .. } => {
            Err(EngineError::with_message(EngineErrorCode::Unknown, "a page op has no single verb"))
        }
        // Nor do the outline ops (67ccb76dc): `doc.outline`'s verbs are
        // one-op changes through `document.apply` (`outlineVerbs`).
        ChangeItem::OutlineCreate { .. }
        | ChangeItem::OutlineUpdate { .. }
        | ChangeItem::OutlineMove { .. }
        | ChangeItem::OutlineDelete { .. }
        | ChangeItem::OutlineRestore { .. } => Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "an outline op has no single verb",
        )),
    }
}

/// What a job does to the parsed pages the host keeps (`pageEffectOf`,
/// from each kind's `RequestEffect`): a `contentWrite` changes content or
/// the page tree in place, so its document's pages close before and after
/// it; a `runtimeWrite` changes the fonts text is set in, for every
/// document, so every page closes. Any other job keeps them: a `write`
/// changes what a page reads afresh at every render, and a page a write in a
/// layer transaction did change closes when it is next taken
/// (`EPDFPage_IsContentCurrent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageEffect {
    None,
    Document,
    Runtime,
}

impl PageEffect {
    fn of(kind: &str) -> Self {
        match kind {
            "annotations.flatten" | "pages.flatten" | "redaction.apply" | "signatures.complete" => {
                Self::Document
            }
            "fonts.register"
            | "fonts.addFallback"
            | "fonts.clearFallbacks"
            | "fonts.clear"
            | "fonts.authorizeEditing" => Self::Runtime,
            _ => Self::None,
        }
    }
}

/// The kinds that run as one layer transaction (`writesDocument`): every
/// write to an open document but `document.applyChanges`, whose changes
/// each run in their own, and `signatures.complete`, which replaces the
/// document's bytes instead.
const TRANSACTED_KINDS: &[&str] = &[
    "metadata.update",
    "metadata.updateCustom",
    "document.apply",
    "annotations.create",
    "annotations.update",
    "annotations.delete",
    "annotations.reorder",
    "annotations.flatten",
    "annotations.import",
    "forms.setValue",
    "forms.reset",
    "forms.import",
    "forms.importValues",
    "forms.repair",
    "forms.createField",
    "forms.updateField",
    "forms.setSignatureAppearance",
    "forms.deleteField",
    "forms.addWidget",
    "forms.detachWidget",
    "forms.updateWidget",
    "forms.deleteWidget",
    "forms.reorderCalculations",
    "forms.reorderWidgets",
    "pages.setName",
    "pages.removeName",
    "pages.flatten",
    "redaction.apply",
    "measure.setScale",
    "pieceInfo.update",
    "pieceInfo.delete",
    "signatures.addValidationInfo",
    "sync.apply",
    "sync.answer",
];

/// What the three open kinds ask of the session beside the document
/// (`OpenFatMemoryWorkerRequest` and the layer opens).
#[derive(Debug, Clone, Copy, Default)]
struct OpenOptions {
    /// `objectNumbers`, default `'session'`.
    object_numbers: crate::session::document::ObjectNumberAuthority,
    /// `signedDocumentPolicy`, default `protect`.
    signed_document_policy: crate::features::signature::types::SignedDocumentPolicy,
    /// `reserveObjectNumbers`; `0` and absent ask for none.
    reserve_object_numbers: Option<u64>,
}

impl OpenOptions {
    fn parse(body: &serde_json::Value) -> Result<Self, EngineError> {
        let reserve = match body.get("reserveObjectNumbers") {
            None | Some(serde_json::Value::Null) => None,
            Some(n) if n.as_f64() == Some(0.0) => None,
            Some(_) => Some(object_number_count(body, "reserveObjectNumbers")?),
        };
        Ok(Self {
            object_numbers: optional(body, "objectNumbers")?.unwrap_or_default(),
            signed_document_policy: optional(body, "signedDocumentPolicy")?.unwrap_or_default(),
            reserve_object_numbers: reserve,
        })
    }
}

/// What an open asks of the annotations it writes: `annotationNamePrefix`,
/// checked as `assertAnnotationNamePrefix` checks it (upstream checks it in
/// `LocalEngine.open`, above the worker; a native host has no such layer),
/// and `sync: { session, order }` (`SyncOpenRequest`). `None` when it asks
/// neither.
#[derive(Debug, Clone)]
struct SyncOpenRequest {
    prefix: Option<String>,
    session: Option<String>,
    /// Who decides the order of the records: the client when the request
    /// names none, as `SyncTracker.keep` defaults it.
    order: crate::sync::state::SyncOrdering,
    /// `recovery: { userId, scope }`, as sent: checked once the session
    /// opens (`keepSync`).
    recovery: Option<serde_json::Value>,
}

impl SyncOpenRequest {
    fn parse(body: &serde_json::Value) -> Result<Option<Self>, EngineError> {
        let prefix = match body.get("annotationNamePrefix") {
            None => None,
            Some(serde_json::Value::String(prefix)) => Some(prefix.clone()),
            Some(_) => {
                return Err(EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    "an annotation name prefix must be nonempty text without a null character",
                ));
            }
        };
        crate::sync::rights::assert_annotation_name_prefix(prefix.as_deref())?;
        #[derive(Deserialize)]
        struct Wire {
            session: String,
            #[serde(default)]
            order: Option<String>,
            #[serde(default)]
            recovery: Option<serde_json::Value>,
        }
        let (session, order, recovery) = match body.get("sync") {
            None | Some(serde_json::Value::Null) => (None, None, None),
            Some(_) => {
                let wire = field::<Wire>(body, "sync")?;
                (Some(wire.session), wire.order, wire.recovery.filter(|r| !r.is_null()))
            }
        };
        use crate::sync::state::SyncOrdering;
        let order = match order.as_deref() {
            None | Some("client") => SyncOrdering::Client,
            Some("server") => SyncOrdering::Server,
            // A native host has no `LocalEngine.open` above it to refuse
            // an order it doesn't know.
            Some(_) => {
                return Err(EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    "sync must be 'client', 'server' or null when specified",
                )
                .with_details(serde_json::json!({ "field": "sync.order" })));
            }
        };
        Ok((prefix.is_some() || session.is_some()).then_some(Self {
            prefix,
            session,
            order,
            recovery,
        }))
    }
}

/// A count of object numbers to hand out. Anything but a whole number of
/// at least 1 is `InvalidArg` on `count`, as `DocumentSession.
/// reserveObjectNumbers` refuses it (`Number.isInteger(count) && count >=
/// 1`). A count too large for any document passes here and is refused as
/// `LayerFull` against the session's last object number.
fn object_number_count(body: &serde_json::Value, name: &str) -> Result<u64, EngineError> {
    let raw = body.get(name).and_then(serde_json::Value::as_f64);
    match raw {
        Some(n) if n.fract() == 0.0 && n >= 1.0 => {
            Ok(if n >= u64::MAX as f64 { u64::MAX } else { n as u64 })
        }
        _ => Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!(
                "cannot reserve {} object numbers",
                body.get(name).unwrap_or(&serde_json::Value::Null)
            ),
        )
        .with_details(serde_json::json!({ "field": "count" }))),
    }
}

/// `LayerOpenSource`, its bytes moved out of payload `index`.
fn layer_source(
    body: &serde_json::Value,
    payloads: &mut Payloads,
    index: usize,
) -> Result<crate::session::document::LayerOpenSource, EngineError> {
    use crate::session::document::LayerOpenSource;

    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "kebab-case")]
    enum Wire {
        Fresh,
        RawDelta,
        Artifact,
        ArtifactFile { path: String },
    }
    Ok(match field::<Wire>(body, "layer")? {
        Wire::Fresh => LayerOpenSource::Fresh,
        Wire::RawDelta => {
            LayerOpenSource::RawDelta(take_payload(payloads, index, "the layer's delta")?)
        }
        Wire::Artifact => {
            LayerOpenSource::Artifact(take_payload(payloads, index, "the layer artifact")?)
        }
        Wire::ArtifactFile { path } => LayerOpenSource::ArtifactFile(path.into()),
    })
}

/// The identity an `open.fatMem` may carry, spelled as the TypeScript's
/// `IdentityClaims` (`auth/scope/types.ts`), snake_case keys and all.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct WireIdentity {
    user_id: Option<String>,
    group_id: Option<String>,
    groups: Vec<String>,
    display_name: Option<String>,
}

impl From<WireIdentity> for IdentityClaims {
    fn from(w: WireIdentity) -> Self {
        IdentityClaims {
            user_id: w.user_id,
            group_id: w.group_id,
            groups: w.groups,
            display_name: w.display_name,
        }
    }
}

/// The page an operation names: `page: PageRef`, resolved to the object
/// number the session keys its records on (`DocumentSession.resolvePageRef`).
///
/// Absent is a malformed request, like any other missing argument; present
/// but not a `PageRef` is `InvalidArg`. An unknown page is neither: it is
/// `NotFound` where the page is opened.
fn page_field(body: &serde_json::Value) -> Result<crate::identity::PageObjectNumber, EngineError> {
    let value = body.get("page").ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::WireFormat, "the request has no 'page'")
    })?;
    Ok(crate::identity::PageRef::from_value(value, "page")?.object_number())
}

/// The pages an operation names: `pages: PageRef[]`, in the caller's order.
fn pages_field(
    body: &serde_json::Value,
) -> Result<Vec<crate::identity::PageObjectNumber>, EngineError> {
    let value = body.get("pages").ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::WireFormat, "the request has no 'pages'")
    })?;
    let list = value.as_array().ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::InvalidArg, "'pages' is not a PageRef[]")
    })?;
    list.iter()
        .map(|page| Ok(crate::identity::PageRef::from_value(page, "pages")?.object_number()))
        .collect()
}

/// The name-tree key an embedded-file reference names.
///
/// `EmbeddedFileRef` is a tagged union with exactly one arm today, and it is
/// decoded as one rather than reached into: a second arm would then be a
/// compile error here instead of a key silently read as empty.
fn embedded_file_key(body: &serde_json::Value) -> Result<String, EngineError> {
    let reference: crate::features::files::attachments::AttachmentRef = field(body, "ref")?;
    Ok(reference.as_key().to_owned())
}

/// Which `/PieceInfo` holder a request means.
///
/// A `page` selects the page holder and its absence selects the catalog,
/// which is the same distinction the TypeScript draws by having two services
/// rather than a flag.
fn piece_info_holder(body: &serde_json::Value) -> Result<pdfium::PieceInfoHolder, EngineError> {
    match body.get("page") {
        None | Some(serde_json::Value::Null) => Ok(pdfium::PieceInfoHolder::Catalog),
        Some(_) => Ok(pdfium::PieceInfoHolder::Page(page_field(body)?.get())),
    }
}

/// Framing for a host that has one buffer rather than a list of them.
///
/// The uniffi and napi bindings hand `Vec<Vec<u8>>` across directly, because
/// their generated glue already knows how to carry a list of byte arrays.
/// The C ABI does not: it has a pointer and a length, so the payloads have
/// to be laid out in one allocation and taken apart on the other side.
///
/// The layout is little-endian `u32` throughout, which is what WASM's linear
/// memory is and what a `DataView` on the other side reads without a flag:
///
/// ```text
/// [u32 json_len][json bytes][u32 count]([u32 len][bytes])*count
/// ```
///
/// Lengths rather than offsets, so a reader walks forward once and never
/// computes a position that could point outside the buffer. A `u32` caps one
/// payload at four gigabytes, which is also the cap on the whole address
/// space this framing is used in.
pub mod frame {
    use super::{HostResponse, Payloads};

    /// Pack a response into one buffer.
    pub fn pack(response: &HostResponse) -> Vec<u8> {
        let json = response.json.as_bytes();
        let size =
            4 + json.len() + 4 + response.payloads.iter().map(|p| 4 + p.len()).sum::<usize>();
        let mut out = Vec::with_capacity(size);
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(json);
        out.extend_from_slice(&(response.payloads.len() as u32).to_le_bytes());
        for payload in &response.payloads {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(payload);
        }
        out
    }

    /// Take a request's payloads out of one buffer.
    ///
    /// `None` for anything that does not parse: a truncated length, a count
    /// that overruns, a trailing byte. A host that framed its own request
    /// wrong is a bug on its side, and guessing at a partial read would hand
    /// an operation bytes that are not the ones it was sent.
    pub fn unpack_payloads(bytes: &[u8]) -> Option<Payloads> {
        let mut at = 0usize;
        let count = read_u32(bytes, &mut at)? as usize;
        let mut payloads = Vec::with_capacity(count.min(64));
        for _ in 0..count {
            let len = read_u32(bytes, &mut at)? as usize;
            let end = at.checked_add(len)?;
            payloads.push(bytes.get(at..end)?.to_vec());
            at = end;
        }
        (at == bytes.len()).then_some(payloads)
    }

    fn read_u32(bytes: &[u8], at: &mut usize) -> Option<u32> {
        let end = at.checked_add(4)?;
        let value = u32::from_le_bytes(bytes.get(*at..end)?.try_into().ok()?);
        *at = end;
        Some(value)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn response(json: &str, payloads: Vec<Vec<u8>>) -> HostResponse {
            HostResponse { json: json.to_owned(), payloads }
        }

        /// Reading a packed response back, the way a host does.
        fn unpack(bytes: &[u8]) -> Option<(String, Payloads)> {
            let mut at = 0usize;
            let json_len = read_u32(bytes, &mut at)? as usize;
            let end = at.checked_add(json_len)?;
            let json = String::from_utf8(bytes.get(at..end)?.to_vec()).ok()?;
            Some((json, unpack_payloads(bytes.get(end..)?)?))
        }

        #[test]
        fn a_response_survives_the_round_trip() {
            let original = response(r#"{"result":{"size":3}}"#, vec![vec![1, 2, 3], vec![9]]);
            let (json, payloads) = unpack(&pack(&original)).expect("it unpacks");
            assert_eq!(json, original.json);
            assert_eq!(payloads, original.payloads);
        }

        #[test]
        fn a_response_with_no_payloads_still_carries_the_count() {
            // Zero is written rather than omitted. A reader that had to infer
            // "no count field" from a buffer ending early could not tell that
            // from a truncated one.
            let packed = pack(&response("{}", Vec::new()));
            assert_eq!(packed.len(), 4 + 2 + 4);
            let (json, payloads) = unpack(&packed).expect("it unpacks");
            assert_eq!(json, "{}");
            assert!(payloads.is_empty());
        }

        #[test]
        fn an_empty_payload_is_kept_rather_than_dropped() {
            // A zero-length payload is a real answer: an attachment can hold
            // no bytes, and collapsing it to "no payload" would shift every
            // payload after it by one position.
            let original = response("{}", vec![Vec::new(), vec![7]]);
            let (_, payloads) = unpack(&pack(&original)).expect("it unpacks");
            assert_eq!(payloads, original.payloads);
        }

        #[test]
        fn a_truncated_buffer_is_refused_rather_than_partly_read() {
            let packed = pack(&response("{}", vec![vec![1, 2, 3, 4]]));
            for cut in 1..packed.len() {
                assert!(unpack(&packed[..cut]).is_none(), "a buffer cut at {cut} was accepted",);
            }
        }

        #[test]
        fn trailing_bytes_are_refused() {
            // A count that does not account for the whole buffer means the
            // two sides disagree about the framing, and reading the part
            // they agree on would hide that.
            let mut packed = pack(&response("{}", vec![vec![1]]));
            packed.push(0);
            assert!(unpack(&packed).is_none());
        }

        #[test]
        fn a_count_that_overruns_is_refused() {
            // The shape a malicious or corrupted frame takes: a huge count
            // with nothing behind it. It must not allocate against the
            // count, which is why the reader reserves a bounded amount and
            // grows as it actually reads.
            let mut bytes = u32::MAX.to_le_bytes().to_vec();
            bytes.extend_from_slice(&4u32.to_le_bytes());
            assert!(unpack_payloads(&bytes).is_none());
        }
    }
}
