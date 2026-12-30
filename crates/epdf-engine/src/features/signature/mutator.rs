//! `SignatureMutator.ts` with `internal/candidateStore.ts` (the memory
//! store), `internal/appearance.ts` and `internal/sealCheck.ts`: the
//! two-phase signing protocol on a session, and the visual fill
//! (`FormMutator.setSignatureAppearance`).
//!
//! `prepare` never touches the live document: it builds a candidate from
//! the bytes a save would write, writes the signature there, saves and
//! seals it, and parks it on the session. `complete` writes the CMS in,
//! proves the sealed bytes carry the signature, and installs them as the
//! session's document. `cancel` discards the candidate.
//!
//! The TypeScript's candidate is a fresh layer over a memory base; a plain
//! document over the same bytes is what the fork's candidate calls are
//! specified against, and what this uses. The file-backed store
//! (`FileCandidateStore`) is the cloud's and is not ported.
//! `CandidateFinalizer.ts`, the session-less half of a durable signing, is
//! [`finalize_candidate`].

use pdfium::{Document, Library, PdfSaveMode, SavedCandidate, SignaturePrepareOptions};
use serde::{Deserialize, Serialize};

use crate::auth::scope::{DocCapability, FieldWriteAction};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::annotation::write::stamp::{
    DrawingIndex, drawing_for_format, picture_format_of,
};
use crate::features::changes::applier::ChangeAuthority;
use crate::features::forms::snapshot::{FormFieldFamily, FormFieldRef};
use crate::features::forms::write::{load_model, read_at, resolve};
use crate::identity::PageRef;
use crate::mutation::MutationMeta;
use crate::session::document::{DocumentSession, WriteStamp};

use super::protection::{derive_protection, field_lock_for};
use super::reader::{
    loaded_bytes, read_contents_at, read_revisions, read_signatures_from_model, read_snapshot,
    resolve_field, version, with_signature_model,
};
use super::types::{
    BaseVersionInfo, DigestAlgorithm, DocumentProtection, DocumentVersionRef, FieldLockAction,
    FieldLockSpec, FieldSignatureLock, FormWidget, SignatureCoverage, SignatureDto, SignatureKind,
    SignatureSignerInput,
};

const DEFAULT_CONTENTS_SIZE: u64 = 8192;
const MIN_CONTENTS_SIZE: u64 = 256;
const MAX_CONTENTS_SIZE: u64 = 4 * 1024 * 1024;

/// `SUBFILTER_CODE`.
fn subfilter_code(sub_filter: &str) -> Option<i32> {
    match sub_filter {
        "adbe.pkcs7.detached" => Some(0),
        "ETSI.CAdES.detached" => Some(1),
        "ETSI.RFC3161" => Some(2),
        _ => None,
    }
}

/// `FIELD_ACTION_CODE`.
fn field_action_code(action: FieldLockAction) -> i32 {
    match action {
        FieldLockAction::All => 1,
        FieldLockAction::Include => 2,
        FieldLockAction::Exclude => 3,
    }
}

fn refused(message: impl Into<String>) -> EngineError {
    EngineError::with_message(EngineErrorCode::SignatureRefused, message)
}

/// `{ permission }` of a certification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Certify {
    pub permission: u8,
}

/// `SignatureAppearance` on the wire: the mark's bytes as a request payload,
/// `{ "payload": n }`, or a PDF only under `{ "pdf": { "payload": n } }`.
pub type AppearanceInput = crate::features::changes::op::SignatureAppearance;

/// `SignatureAppearanceBytes`: a mark where it is written, its bytes and
/// whether its caller passed them as `{ pdf }`, which reads them as a PDF
/// and nothing else.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkBytes<'a> {
    pub bytes: &'a [u8],
    pub declared_pdf: bool,
}

/// `SignaturePrepareInput`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignaturePrepareInput {
    /// The field to sign. Left out, the engine makes one for the signing on
    /// the candidate, whatever its kind.
    #[serde(default)]
    pub field: Option<FormFieldRef>,
    #[serde(default)]
    pub kind: Option<SignatureKind>,
    #[serde(default)]
    pub sub_filter: Option<String>,
    #[serde(default)]
    pub digest: Option<DigestAlgorithm>,
    #[serde(default)]
    pub contents_size_bytes: Option<f64>,
    /// `/Name`, `/Reason`, `/Location`, `/ContactInfo` and `/M`.
    #[serde(default)]
    pub signer: Option<SignatureSignerInput>,
    #[serde(default)]
    pub certify: Option<Certify>,
    #[serde(default)]
    pub lock: Option<FieldLockSpec>,
    #[serde(default)]
    pub appearance: Option<AppearanceInput>,
}

/// `SignaturePrepared`, the digest left out: it is the response's payload.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignaturePrepared {
    pub signing_id: String,
    pub algorithm: DigestAlgorithm,
    pub byte_range: [u64; 4],
    pub contents_size_bytes: u64,
    pub sub_filter: String,
    pub expected_version: DocumentVersionRef,
    pub expires_at: Option<String>,
    /// The field the engine made for a signing prepared with no `field`, by
    /// its name; absent when a `field` was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<FormFieldRef>,
}

/// `SignatureCompleteInput`, the CMS left out: it is payload 0.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureCompleteInput {
    pub signing_id: String,
    pub expected_version: DocumentVersionRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompletionStatus {
    Completed,
    AlreadyCompleted,
}

/// `SignatureCompleteResult`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureCompleteResult {
    pub status: CompletionStatus,
    pub signature: SignatureDto,
    pub version: BaseVersionInfo,
    pub previous: DocumentVersionRef,
    pub protection: DocumentProtection,
    pub meta: MutationMeta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CancelStatus {
    Cancelled,
    AlreadyCompleted,
    Unknown,
}

/// `SignatureCancelResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SignatureCancelResult {
    pub status: CancelStatus,
}

/// `PendingSigning`: the parked candidate.
#[derive(Debug, Clone)]
pub struct PendingSigning {
    prepared: SignaturePrepared,
    field_object_number: u32,
    /// The field was made on the candidate, for a signing that named none.
    made_field: bool,
    saved: SavedCandidate,
    contents_offset: u64,
    contents_hex_length: u64,
}

/// `SigningCompletion`: the last completed signing, for idempotent replay.
#[derive(Debug, Clone)]
pub struct SigningCompletion {
    signing_id: String,
    cms: Vec<u8>,
    result: SignatureCompleteResult,
}

/// What a session holds for signing: `DocumentSession.pendingSigning` and
/// `lastCompletion`.
#[derive(Debug, Clone, Default)]
pub struct SigningState {
    pub(crate) pending: Option<PendingSigning>,
    pub(crate) last_completion: Option<SigningCompletion>,
}

impl SigningState {
    /// The parked signing's id, if any.
    pub fn pending_id(&self) -> Option<&str> {
        self.pending.as_ref().map(|p| p.prepared.signing_id.as_str())
    }

    /// The object number of the field the parked signing goes in, on the
    /// candidate: the one asked for, or the one made for a signing prepared
    /// with no field.
    pub fn pending_field_object_number(&self) -> Option<u32> {
        self.pending.as_ref().map(|p| p.field_object_number)
    }
}

/// `assertNoPendingSigning`, for the mutating kinds.
pub fn assert_no_pending_signing(session: &DocumentSession) -> Result<(), EngineError> {
    match session.signing().borrow().pending_id() {
        Some(id) => Err(EngineError::with_message(
            EngineErrorCode::SigningPending,
            format!(
                "a signing is pending ({id}); complete or cancel it before mutating the document"
            ),
        )),
        None => Ok(()),
    }
}

/// `session.versionRef(sha256)`.
fn version_ref(session: &DocumentSession, base_sha256: String) -> DocumentVersionRef {
    DocumentVersionRef { base_sha256, edits_version: session.mutation_sequence() }
}

/// `DocumentSaver.snapshot`: the bytes a save would write, or the loaded
/// bytes when nothing changed since load.
fn snapshot_bytes(session: &DocumentSession) -> Result<Vec<u8>, EngineError> {
    let doc = session.document()?.document();
    if session.has_unsaved_edits()
        && let Some(saved) = doc.save_to_buffer_ex(PdfSaveMode::Incremental).map_err(|_| {
            EngineError::with_message(EngineErrorCode::DocOpenFailed, "failed to save document")
        })?
    {
        return Ok(saved);
    }
    loaded_bytes(doc)
}

/// The signing candidate: a layer over the session's base, or a document
/// of its own over the bytes a save would write.
enum Candidate<'a> {
    Layer(pdfium::DerivedDocument<'a>),
    Owned(Document),
}

impl std::ops::Deref for Candidate<'_> {
    type Target = Document;
    fn deref(&self) -> &Document {
        match self {
            Candidate::Layer(layer) => layer,
            Candidate::Owned(document) => document,
        }
    }
}

/// `SignatureMutator.openCandidate`: the document a signing is prepared on.
/// With unsaved edits it is the layer artifact a save would write, opened
/// over the session's base, which is cumulative: the edits and the
/// signature then share one revision, as Acrobat saves a fill-and-sign.
/// When the save pass finds nothing changed since load, or the loaded delta
/// already holds signed bytes (a layer save rewrites the delta and would
/// drop them), the candidate is a document of its own over the bytes a save
/// would write; with no unsaved edits those are the loaded bytes, the
/// document the session was opened with.
fn open_candidate(session: &DocumentSession) -> Result<Candidate<'_>, EngineError> {
    let doc = session.document()?.document();
    if session.has_unsaved_edits() && !loaded_delta_holds_signed_bytes(doc)? {
        let (artifact, changed) = doc.save_layer_artifact_ex().map_err(|e| {
            EngineError::with_message(
                EngineErrorCode::DocOpenFailed,
                format!("failed to save the layer artifact: {e}"),
            )
        })?;
        if changed {
            let layer = doc
                .open_layer_artifact_over_base(artifact.as_deref(), session.password())
                .ok_or_else(|| {
                    EngineError::with_message(
                        EngineErrorCode::DocOpenFailed,
                        "the signing candidate could not be opened over its base",
                    )
                })?;
            if layer.is_encrypted() {
                layer.set_runtime_owner_permissions(true);
            }
            return Ok(Candidate::Layer(layer));
        }
    }
    Ok(Candidate::Owned(open_bytes(session, &snapshot_bytes(session)?)?))
}

/// `loadedDeltaHoldsSignedBytes`: whether a signature's byte range reaches
/// into the layer's loaded delta (past the base). A layer loaded with no
/// delta holds none.
fn loaded_delta_holds_signed_bytes(doc: &Document) -> Result<bool, EngineError> {
    let base_size = doc.base_bytes_size();
    if doc.loaded_bytes_size() <= base_size {
        return Ok(false);
    }
    let snapshot = read_snapshot(doc)?;
    Ok(snapshot
        .signatures
        .iter()
        .any(|s| s.signed && s.byte_range.is_some_and(|r| r[2] + r[3] > base_size)))
}

/// A document over `bytes` under the session's password, with the owner
/// permissions the session's own open sets (`PdfDocumentOpener`).
fn open_bytes(session: &DocumentSession, bytes: &[u8]) -> Result<Document, EngineError> {
    let document = Document::from_bytes(Library::acquire(), bytes, session.password())
        .map_err(|e| EngineError::with_message(EngineErrorCode::DocOpenFailed, e.to_string()))?;
    if document.is_encrypted() {
        document.set_runtime_owner_permissions(true);
    }
    Ok(document)
}

/// `bakeWidgetAppearance`: draw a mark into the widget's normal appearance.
/// The mark is a PNG, a JPEG or a one-page PDF, a PDF only when its caller
/// passed it as `{ pdf }`; its format is checked before the widget is looked
/// for (`pictureFormatOf`).
///
/// The mark is a drawing, as a stamp's picture is (`drawingFor`, 7d5691a5a):
/// the document holds it once however many fields, stamps and push buttons
/// show it, and `drawings` finds the one it already holds. The widget places
/// it (`EPDFAnnot_SetDrawing`) in a wrapper of its own, fitted uniformly into
/// its box and turned as the widget turns (`/Rect`, `/MK /R`); neither is
/// written. `drawings` indexes `doc`.
///
/// The drawing is all a mark writes (445e34a69): the widget reads as having
/// one (`hasMark`) because its appearance is our wrapper
/// (`EPDFAnnot_GetDrawing`), and nothing of ours goes into the widget's
/// dictionary. A signature made before seals that dictionary, and Acrobat
/// reads a change to it as the document altered; a new appearance it doesn't
/// count as a change at all.
pub(crate) fn bake_widget_appearance(
    doc: &Document,
    drawings: &mut DrawingIndex,
    widget: &FormWidget,
    mark: MarkBytes<'_>,
) -> Result<(), EngineError> {
    let format = picture_format_of(
        doc,
        mark.bytes,
        "a signature appearance",
        mark.declared_pdf,
        "appearance",
    )?;
    with_widget_annotation(doc, widget, |annotation| {
        let drawing = drawing_for_format(doc, drawings, mark.bytes, format)?;
        if !annotation.set_drawing(drawing, pdfium::StampFit::Contain) {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "the appearance page could not be drawn into the widget",
            ));
        }
        Ok(())
    })
}

/// `clearWidgetMark`: take a mark that was drawn in without signing out of a
/// widget: the widget draws its field's box again, in its style, in place of
/// the mark, and then reads as having no mark (`hasMark`). A widget whose
/// appearance isn't our wrapper is left as it is: what it shows isn't a mark
/// of ours to take out. The `/EMBD_Metadata/AppearanceFit` an older version
/// wrote beside a mark is left too: nothing reads it, and taking it out would
/// change the widget's dictionary.
pub(crate) fn clear_widget_mark(doc: &Document, widget: &FormWidget) -> Result<(), EngineError> {
    with_widget_annotation(doc, widget, |annotation| {
        if annotation.drawing().is_none() {
            return Ok(());
        }
        if !annotation.generate_form_field_appearance() {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "the signature field's box could not be drawn into the widget",
            ));
        }
        Ok(())
    })
}

/// Run `body` with a signature widget's annotation loaded from its page.
fn with_widget_annotation<T>(
    doc: &Document,
    widget: &FormWidget,
    body: impl FnOnce(&pdfium::Annotation<'_>) -> Result<T, EngineError>,
) -> Result<T, EngineError> {
    let not_found = || {
        EngineError::with_message(
            EngineErrorCode::NotFound,
            "the signature widget could not be loaded",
        )
    };
    let page = widget.page.ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::NotFound, "the widget page could not be loaded")
    })?;
    let page = doc.page_by_object_number(page.object_number().get()).map_err(|_| not_found())?;
    let annotation =
        page.annotation_by_object_number(widget.annot_object_number).ok_or_else(not_found)?;
    body(&annotation)
}

/// `groupOfField`: the group of the field `field_object_number`; `None` in
/// none, or when the form has no such field.
fn group_of_field(
    session: &DocumentSession,
    field_object_number: u32,
) -> Result<Option<String>, EngineError> {
    let model = load_model(session.document()?.document())?;
    let Ok(resolved) = resolve(&model, &FormFieldRef::ObjectNumber { field: field_object_number })
    else {
        return Ok(None);
    };
    Ok(read_at(&model, resolved.index, None)?.base.group_id)
}

/// `groupLockFields`: what signing a field of `group_id` locks when the
/// signing names no lock, the full names of the group's fields, read now.
/// Its signature fields are left out: their signers still sign them.
fn group_lock_fields(
    session: &DocumentSession,
    group_id: &str,
) -> Result<Vec<String>, EngineError> {
    let model = load_model(session.document()?.document())?;
    let mut names = Vec::new();
    for index in 0..model.field_count() {
        let field = read_at(&model, index, None)?;
        if field.base.group_id.as_deref() != Some(group_id)
            || field.base.family == FormFieldFamily::Signature
        {
            continue;
        }
        if !field.base.name.is_empty() {
            names.push(field.base.name);
        }
    }
    Ok(names)
}

/// `filledAnyoneFields`: the fields anyone fills in that hold a value now, by
/// full name: what a signer's signing locks besides their group when it
/// names no lock. Read at the signing, so a value the sender put in counts,
/// and a field still empty stays open for the next signer. "Holds a value"
/// is `fieldHoldsValue`, read from the value facts alone
/// (`readFieldValueFacts`), the rule a viewer works a lock out with too.
fn filled_anyone_fields(session: &DocumentSession) -> Result<Vec<String>, EngineError> {
    use crate::features::forms::holds_value::{field_holds_value, read_field_value_facts};
    let document = session.document()?.document();
    let model = load_model(document)?;
    let mut pages = crate::features::forms::snapshot::PageIndexLookup::default();
    let mut names = Vec::new();
    for index in 0..model.field_count() {
        let Some(raw) = model.field(index) else { continue };
        if !crate::features::forms::snapshot::read_field_assignment(&raw)?.is_anyone() {
            continue;
        }
        if !field_holds_value(&read_field_value_facts(document, &raw, &mut pages)?) {
            continue;
        }
        let name = crate::features::forms::snapshot::text(raw.name())?.unwrap_or_default();
        if !name.is_empty() {
            names.push(name);
        }
    }
    Ok(names)
}

/// `defaultLock`: what a signing that names no lock locks: nobody changes
/// what its signer has seen. A field in a group locks the rest of its group
/// (the buyer's fields once the buyer signed), and a signature locks every
/// field anyone fills in that holds a value now, whoever filled it in; one
/// still empty stays open for the next signer. A document timestamp is no
/// signer's, so it adds none of those. `None` when there is nothing to lock.
///
/// A signature field that carries a lock of its own (`own_lock`, its
/// `/Lock`) adds nothing: the PDF's author decided what its signature locks,
/// the signature's lock is derived from it (ISO 32000-2, 12.7.5.5), and the
/// runtime refuses a signing that asks for another.
fn default_lock(
    session: &DocumentSession,
    group_id: Option<&str>,
    signature: bool,
    own_lock: Option<&FieldLockSpec>,
) -> Result<Option<FieldLockSpec>, EngineError> {
    if own_lock.is_some() {
        return Ok(None);
    }
    let anyone = if signature { filled_anyone_fields(session)? } else { Vec::new() };
    if group_id.is_none() && anyone.is_empty() {
        return Ok(None);
    }
    let mut fields = match group_id {
        Some(group_id) => group_lock_fields(session, group_id)?,
        None => Vec::new(),
    };
    fields.extend(anyone);
    Ok(Some(FieldLockSpec { action: FieldLockAction::Include, fields, permission: None }))
}

/// `SignatureMutator.prepare`. Answers the prepared record and its digest.
///
/// `authority` must be allowed to sign the field (its group, `fields:sign`).
/// A signature without a `lock` of its own locks what its signer has seen
/// ([`default_lock`]): the rest of its group, and the fields anyone fills in
/// that hold a value; a field that carries its own `/Lock` signs with that
/// lock alone.
///
/// With no field named, one is made on the candidate, so it joins the
/// document with the signature, in one revision. That takes `doc.sign`
/// itself, not the right to sign a group's fields.
pub fn prepare(
    session: &DocumentSession,
    input: &SignaturePrepareInput,
    mark: Option<MarkBytes<'_>>,
    signing_id: String,
    authority: &ChangeAuthority,
) -> Result<(SignaturePrepared, Vec<u8>), EngineError> {
    if let Some(id) = session.signing().borrow().pending_id() {
        return Err(EngineError::with_message(
            EngineErrorCode::SigningPending,
            format!("a signing is pending ({id}); complete or cancel it first"),
        ));
    }
    let kind = input.kind.unwrap_or(SignatureKind::Signature);
    let loaded = session.document()?.document();
    // None: the field is made on the candidate, below.
    let field = input.field.as_ref().map(|f| resolve_field(loaded, f)).transpose()?;
    let group_id = match &field {
        Some(field) => group_of_field(session, field.field_object_number)?,
        None => None,
    };
    // A signing with no field is the document's, not a group's: a
    // caller whose signing is narrowed to a group's fields still makes it,
    // when they hold `doc.sign` (`authorizeCapability`).
    if field.is_some() {
        authority.require_field_write(group_id.as_deref(), FieldWriteAction::Sign)?;
    } else {
        authority.require(DocCapability::DocSign)?;
    }
    let lock = match &input.lock {
        Some(lock) => Some(lock.clone()),
        None => default_lock(
            session,
            group_id.as_deref(),
            kind == SignatureKind::Signature,
            field.as_ref().and_then(|f| f.lock.as_ref()),
        )?,
    };
    if field.as_ref().is_some_and(|f| f.signed) {
        return Err(refused("the signature field is already signed"));
    }
    if input.appearance.is_some() && field.as_ref().and_then(|f| f.widget.as_ref()).is_none() {
        return Err(refused(if field.is_some() {
            "the signature field has no widget to carry an appearance"
        } else {
            "a signing with no `field` shows nowhere, so it carries no appearance"
        }));
    }
    let algorithm = input.digest.unwrap_or(DigestAlgorithm::Sha256);
    if algorithm == DigestAlgorithm::Sha1 {
        return Err(refused("unsupported digest 'sha1'"));
    }
    let sub_filter = if kind == SignatureKind::Timestamp {
        "ETSI.RFC3161".to_string()
    } else {
        input.sub_filter.clone().unwrap_or_else(|| "ETSI.CAdES.detached".into())
    };
    let Some(subfilter) = subfilter_code(&sub_filter) else {
        return Err(refused(format!("unsupported subFilter '{sub_filter}'")));
    };
    let contents_size = input.contents_size_bytes.unwrap_or(DEFAULT_CONTENTS_SIZE as f64);
    if contents_size.fract() != 0.0
        || contents_size < MIN_CONTENTS_SIZE as f64
        || contents_size > MAX_CONTENTS_SIZE as f64
    {
        return Err(refused(format!(
            "contentsSize must be an integer in [{MIN_CONTENTS_SIZE}, {MAX_CONTENTS_SIZE}]"
        )));
    }
    let contents_size = contents_size as u64;
    let signatures = with_signature_model(loaded, read_signatures_from_model)?;
    if let Some(field) = &field {
        assert_not_locked(&signatures, &signatures[field.index as usize].field_name)?;
    }
    let expected_version = version_ref(session, version(session)?.sha256);

    let candidate = open_candidate(session)?;
    let made = match &field {
        Some(_) => None,
        None => Some(create_signing_field(&candidate, kind)?),
    };
    if let Some((_, name)) = &made {
        assert_not_locked(&signatures, name)?;
    }
    let field_object_number = match (&field, &made) {
        (Some(field), _) => field.field_object_number,
        (None, Some(made)) => made.0,
        (None, None) => unreachable!("a field is named or made"),
    };
    let signer = input.signer.clone().unwrap_or_default();
    let signing_time = signer
        .signed_at
        .as_ref()
        .map(|at| crate::clock::format_pdf_date(at.as_str()))
        .transpose()?;
    let lock = lock.as_ref();
    let value_obj_num = candidate
        .prepare_signature(
            field_object_number,
            &SignaturePrepareOptions {
                subfilter,
                digest: algorithm.native() as i32,
                contents_size,
                name: signer.name,
                reason: signer.reason,
                location: signer.location,
                contact_info: signer.contact_info,
                signing_time,
                docmdp_permission: input.certify.map_or(0, |c| i32::from(c.permission)),
                fieldmdp_action: lock.map_or(0, |l| field_action_code(l.action)),
                fieldmdp_fields: match lock {
                    Some(l) if l.action != FieldLockAction::All => l.fields.clone(),
                    _ => Vec::new(),
                },
                lock_permission: lock.and_then(|l| l.permission).map_or(0, i32::from),
            },
        )
        .map_err(|e| EngineError::with_message(EngineErrorCode::InvalidArg, e.to_string()))?;
    if value_obj_num == 0 {
        return Err(refused(
            "the engine refused to author the signature (the field is signed, read-only or locked, a certification is not allowed here, the seed value requires what is not implemented, or the request is inconsistent)",
        ));
    }
    if let (Some(_), Some(widget)) =
        (&input.appearance, field.as_ref().and_then(|f| f.widget.as_ref()))
    {
        let mark = mark.ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::WireFormat,
                "an appearance carries its bytes as a request payload",
            )
        })?;
        // The candidate is a document of its own, so its drawings are found
        // in it: a mark the document already shows is placed again.
        bake_widget_appearance(&candidate, &mut DrawingIndex::default(), widget, mark)?;
    }

    let mut saved = candidate.save_signature_candidate(value_obj_num).map_err(|_| {
        EngineError::with_message(EngineErrorCode::Unknown, "failed to save the signing candidate")
    })?;
    drop(candidate);
    let sealed =
        pdfium::seal_signature_candidate(&mut saved, algorithm.native()).ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::Unknown,
                "failed to seal the signing candidate",
            )
        })?;
    let prepared = SignaturePrepared {
        signing_id,
        algorithm,
        byte_range: sealed.byte_range,
        contents_size_bytes: contents_size,
        sub_filter,
        expected_version,
        expires_at: None,
        field: made.as_ref().map(|(_, name)| FormFieldRef::Fqn { name: name.clone() }),
    };
    session.signing().borrow_mut().pending = Some(PendingSigning {
        prepared: prepared.clone(),
        field_object_number,
        made_field: made.is_some(),
        saved,
        contents_offset: sealed.contents_offset,
        contents_hex_length: sealed.contents_hex_length,
    });
    Ok((prepared, sealed.digest))
}

/// `SignatureMutator.complete`: `authority` must still be allowed to sign
/// the field. `op_id` names the write; a signing replaces the document's
/// bytes, outside a layer transaction, and is final: never undoable.
pub fn complete(
    session: &mut DocumentSession,
    input: &SignatureCompleteInput,
    cms: &[u8],
    op_id: &str,
    authority: &ChangeAuthority,
) -> Result<SignatureCompleteResult, EngineError> {
    let pending = session.signing().borrow().pending.clone();
    let Some(pending) = pending.filter(|p| p.prepared.signing_id == input.signing_id) else {
        let last = session.signing().borrow().last_completion.clone();
        if let Some(last) = last.filter(|l| l.signing_id == input.signing_id) {
            if last.cms != cms {
                return Err(refused("this signing already completed with a different CMS"));
            }
            return Ok(SignatureCompleteResult {
                status: CompletionStatus::AlreadyCompleted,
                ..last.result
            });
        }
        return Err(EngineError::with_message(
            EngineErrorCode::NotFound,
            format!("no pending signing '{}'", input.signing_id),
        ));
    };
    // The right `prepare` took: the document's for a field made for the
    // signing, else the field's.
    if pending.made_field {
        authority.require(DocCapability::DocSign)?;
    } else {
        let group_id = group_of_field(session, pending.field_object_number)?;
        authority.require_field_write(group_id.as_deref(), FieldWriteAction::Sign)?;
    }
    if pending.prepared.expected_version != input.expected_version {
        return Err(EngineError::with_message(
            EngineErrorCode::SigningVersionMismatch,
            "expectedVersion is not the version the candidate was prepared on",
        ));
    }
    if cms.first() != Some(&0x30) {
        return Err(refused("the CMS is not a DER SEQUENCE"));
    }
    if cms.len() as u64 > pending.prepared.contents_size_bytes {
        return Err(refused(format!(
            "the CMS ({} bytes) does not fit the reserved {} bytes",
            cms.len(),
            pending.prepared.contents_size_bytes
        )));
    }

    let mut bytes = pending.saved.bytes.clone();
    if !pdfium::write_signature_contents(
        &mut bytes,
        pending.contents_offset,
        pending.contents_hex_length,
        cms,
    ) {
        return Err(refused("the CMS is not one DER object that fits the reserved /Contents"));
    }
    {
        let sealed = open_bytes(session, &bytes)?;
        assert_sealed_signature(
            &sealed,
            pending.field_object_number,
            pending.prepared.byte_range,
            cms,
        )?;
    }

    // Install: the one place a live session changes its bytes.
    session.install(bytes)?;
    session.signing().borrow_mut().pending = None;

    let doc = session.document()?.document();
    let snapshot = read_snapshot(doc)?;
    let signature = snapshot
        .signatures
        .into_iter()
        .find(|s| s.field_object_number() == pending.field_object_number)
        .ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::Unknown,
                "the installed document lost the signature field",
            )
        })?;
    let version = version(session)?;
    let affected_pages: Vec<PageRef> =
        session.all_records()?.iter().map(|r| PageRef::new(r.page_object_number)).collect();
    let result = SignatureCompleteResult {
        status: CompletionStatus::Completed,
        signature,
        version,
        previous: pending.prepared.expected_version.clone(),
        protection: snapshot.protection,
        meta: MutationMeta::local(
            affected_pages,
            &WriteStamp { op_id: op_id.to_owned(), undoable: false },
        ),
    };
    session.signing().borrow_mut().last_completion = Some(SigningCompletion {
        signing_id: input.signing_id.clone(),
        cms: cms.to_vec(),
        result: result.clone(),
    });
    Ok(result)
}

/// `SignatureMutator.cancel`.
pub fn cancel(session: &DocumentSession, signing_id: &str) -> SignatureCancelResult {
    let mut signing = session.signing().borrow_mut();
    if signing.pending_id() == Some(signing_id) {
        signing.pending = None;
        return SignatureCancelResult { status: CancelStatus::Cancelled };
    }
    if signing.last_completion.as_ref().is_some_and(|l| l.signing_id == signing_id) {
        return SignatureCancelResult { status: CancelStatus::AlreadyCompleted };
    }
    SignatureCancelResult { status: CancelStatus::Unknown }
}

/// `FinalizeCandidateInput`, less the CMS, which travels as a payload.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalizeCandidateInput {
    /// The rebuilt candidate on this filesystem; patched in place.
    pub path: String,
    /// The `/ByteRange` the prepare reported.
    pub byte_range: [u64; 4],
    /// The reserved `/Contents` size the prepare reported.
    pub contents_size_bytes: u64,
    pub field_object_number: u32,
    #[serde(default)]
    pub password: Option<String>,
}

/// `FinalizedCandidate`: what the sealed FILE says, not what the writer
/// meant.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalizedCandidate {
    pub signature: SignatureDto,
    pub protection: DocumentProtection,
    /// The version the sealed file IS: hash and length of the whole file.
    pub version: BaseVersionInfo,
    /// The sealed file's last object number: every object it has is at or
    /// below it.
    pub last_object_number: u32,
}

/// `CandidateFinalizer.finalize`: the session-less half of a durable
/// signing. The CMS is hex-encoded into the candidate file's `/Contents`
/// hole in place (only the hole is read and written), then the file is
/// opened like any other and read back through the signature model.
/// Nothing here touches a live session.
pub fn finalize_candidate(
    input: &FinalizeCandidateInput,
    cms: &[u8],
) -> Result<FinalizedCandidate, EngineError> {
    use std::io::{Read, Seek, SeekFrom, Write};

    let invalid = |message: String| EngineError::with_message(EngineErrorCode::InvalidArg, message);
    let path = std::path::Path::new(&input.path);
    let size = std::fs::metadata(path)
        .map_err(|e| {
            EngineError::with_message(
                EngineErrorCode::NotFound,
                format!("the candidate could not be opened: {e}"),
            )
        })?
        .len();
    let [r0, r1, r2, r3] = input.byte_range;
    if r0 != 0 || r1 >= r2 || r2.checked_add(r3) != Some(size) {
        return Err(invalid(format!(
            "byteRange [{r0} {r1} {r2} {r3}] does not span a {size}-byte candidate"
        )));
    }
    // The hole is `<` + hex digits + `>`: the range's gap, less the
    // delimiters.
    let hex_length = (r2 - r1).checked_sub(2);
    if hex_length != input.contents_size_bytes.checked_mul(2) {
        return Err(invalid(format!(
            "the /Contents hole holds {} hex digits, not the {} of contentsSize",
            (r2 - r1) as i128 - 2,
            i128::from(input.contents_size_bytes) * 2
        )));
    }
    let hex_length = hex_length.expect("equal to a checked product");
    if cms.first() != Some(&0x30) {
        return Err(refused("the CMS is not a DER SEQUENCE"));
    }
    if cms.len() as u64 > input.contents_size_bytes {
        return Err(refused(format!(
            "the CMS ({} bytes) does not fit the reserved {} bytes",
            cms.len(),
            input.contents_size_bytes
        )));
    }

    // `writeContentsIntoFile`: the hole alone, its delimiters checked so a
    // wrong offset patches nothing.
    let io = |e: std::io::Error| {
        EngineError::with_message(
            EngineErrorCode::Unknown,
            format!("patching the candidate failed: {e}"),
        )
    };
    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path).map_err(io)?;
    let mut span = vec![0u8; (hex_length + 2) as usize];
    file.seek(SeekFrom::Start(r1)).map_err(io)?;
    file.read_exact(&mut span).map_err(io)?;
    if span.first() != Some(&b'<') || span.last() != Some(&b'>') {
        return Err(invalid(
            "the byteRange gap is not a <\u{2026}> /Contents hole of the candidate".to_owned(),
        ));
    }
    if !pdfium::write_signature_contents(&mut span, 1, hex_length, cms) {
        return Err(refused("the CMS is not one DER object that fits the reserved /Contents"));
    }
    file.seek(SeekFrom::Start(r1)).map_err(io)?;
    file.write_all(&span).map_err(io)?;
    file.flush().map_err(io)?;
    drop(file);

    // Opened afresh, never through a session: the file is this attempt's
    // own.
    let access = pdfium::FileAccess::from_file(path).map_err(|e| {
        EngineError::with_message(
            EngineErrorCode::NotFound,
            format!("the candidate could not be opened: {e}"),
        )
    })?;
    let document =
        Document::from_file_access(Library::acquire(), &access, input.password.as_deref())
            .map_err(|e| {
                EngineError::with_message(EngineErrorCode::DocOpenFailed, e.to_string())
            })?;
    if document.is_encrypted() {
        document.set_runtime_owner_permissions(true);
    }
    assert_sealed_signature(&document, input.field_object_number, input.byte_range, cms)?;
    let snapshot = read_snapshot(&document)?;
    let signature = snapshot
        .signatures
        .into_iter()
        .find(|s| s.field_object_number() == input.field_object_number)
        .ok_or_else(|| refused("the sealed bytes lost the signature field"))?;
    let byte_length = document.base_bytes_size();
    let digest = super::reader::digest_range(
        &document,
        [0, byte_length, byte_length, 0],
        DigestAlgorithm::Sha256,
    )?;
    drop(document);
    Ok(FinalizedCandidate {
        signature,
        protection: snapshot.protection,
        version: BaseVersionInfo {
            sha256: super::reader::to_hex(&digest),
            size_bytes: byte_length,
        },
        last_object_number: last_object_number_of(path, input.password.as_deref())?,
    })
}

/// `session.lastObjectNumber()` of the layer `CandidateFinalizer` reads
/// the sealed file through. The checks above read it as a plain document
/// (the kept divergence of `dd2e1c290`), which has no last object number,
/// so a fresh layer over the file as a base answers it: the base's own.
fn last_object_number_of(
    path: &std::path::Path,
    password: Option<&str>,
) -> Result<u32, EngineError> {
    let unopened = |e: String| {
        EngineError::with_message(
            EngineErrorCode::DocOpenFailed,
            format!("the sealed candidate could not be opened as a base: {e}"),
        )
    };
    let access = pdfium::FileAccess::from_file(path).map_err(|e| unopened(e.to_string()))?;
    let base = std::rc::Rc::new(
        pdfium::BaseDocument::from_file_access(Library::acquire(), access, password)
            .map_err(|e| unopened(e.to_string()))?,
    );
    let layer = base.open_layer().map_err(|e| unopened(format!("{e:?}")))?;
    Ok(layer.document().layer_last_object_number())
}

/// `sealCheck.ts` `assertSealedSignature`: the sealed bytes carry a
/// whole-revision signature on the field, over the last revision, with the
/// sealed `/ByteRange` and exactly the CMS installed.
fn assert_sealed_signature(
    doc: &Document,
    field_object_number: u32,
    byte_range: [u64; 4],
    cms: &[u8],
) -> Result<(), EngineError> {
    let refuse = |why: &str| refused(format!("the sealed bytes {why}"));
    with_signature_model(doc, |model| {
        let signatures = read_signatures_from_model(model)?;
        let signature = signatures
            .iter()
            .find(|s| s.field_object_number() == field_object_number)
            .ok_or_else(|| refuse("lost the signature field"))?;
        let Some(range) = signature.byte_range.filter(|_| {
            signature.signed && signature.coverage == Some(SignatureCoverage::WholeRevision)
        }) else {
            return Err(refuse("do not carry a whole-revision signature on the field"));
        };
        if range != byte_range {
            let text = |r: [u64; 4]| r.iter().map(u64::to_string).collect::<Vec<_>>().join(" ");
            return Err(refuse(&format!(
                "carry /ByteRange [{}] where [{}] was sealed",
                text(range),
                text(byte_range)
            )));
        }
        if !model.is_revision_chain_valid() {
            return Err(refuse("have a broken cross-reference chain"));
        }
        let revisions = read_revisions(doc, &signatures)?;
        if signature.revision_index != Some(revisions.len().saturating_sub(1) as u32) {
            return Err(refuse("seal an earlier revision than the candidate"));
        }
        if read_contents_at(model, signature.index as i32)? != cms {
            return Err(refuse("carry /Contents that are not the CMS installed"));
        }
        Ok(())
    })
}

/// `FPDF_ANNOT_WIDGET`.
const WIDGET_SUBTYPE: i32 = 20;
/// How many names are tried. Each try looks through the form, which anyone
/// may have made: without a limit, a large one could keep the engine busy for
/// as long as it likes.
const MAX_NAMES: u32 = 1000;
/// `FPDF_ANNOT_APPEARANCEMODE_NORMAL`.
const NORMAL_APPEARANCE: i32 = 0;

/// `createSigningField` (`internal/signingField.ts`): make the field a
/// signing with no field of its own goes in, on the candidate: a signature
/// field with a name no other field has, and one widget of no size on the
/// first page, set to print and locked. That is how Acrobat and pyHanko make
/// the field of a document timestamp: it shows nowhere and nothing can move
/// it. The document gets the field when the signing completes, in the same
/// revision as the signature.
///
/// The field and its widget are one object. A validator that judges what was
/// added to a certified document may look for the signature on the annotation
/// in the page's `/Annots`; DSS does, and given a widget apart from its field
/// it warns of changes the certification doesn't allow.
///
/// A name is taken by a field of any kind, or by a group of fields
/// (`Signature1.date`). Answers the field's object number and its name.
fn create_signing_field(
    candidate: &Document,
    kind: SignatureKind,
) -> Result<(u32, String), EngineError> {
    let object_number = create_hidden_widget(candidate)?;
    let name = make_signature_field(candidate, object_number, kind)?;
    remove_widget_appearance(candidate, object_number)?;
    Ok((object_number, name))
}

/// `createHiddenWidget`: a widget of no size on the first page, not a
/// field's yet.
fn create_hidden_widget(candidate: &Document) -> Result<u32, EngineError> {
    // 0: the next free object number.
    let annotation = candidate
        .create_annotation_raw(0, WIDGET_SUBTYPE, 0)
        .ok_or_else(|| refused("the document has no first page to put the signature field on"))?;
    crate::features::annotation::write::primitives::set_rect(
        &annotation,
        crate::geom::PdfRect { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 },
    )?;
    // print (bit 3) and locked (bit 8); the rest keep their bit.
    let mut flags = [None; 10];
    flags[2] = Some(true);
    flags[7] = Some(true);
    crate::features::annotation::write::primitives::set_flags(&annotation, &flags)?;
    Ok(annotation.object_number())
}

/// `makeSignatureField`: turn the widget into a signature field, under the
/// first free name.
fn make_signature_field(
    candidate: &Document,
    widget_object_number: u32,
    kind: SignatureKind,
) -> Result<String, EngineError> {
    let (prefix, kind) = match kind {
        SignatureKind::Signature => ("Signature", "signature"),
        SignatureKind::Timestamp => ("Timestamp", "timestamp"),
    };
    (1..=MAX_NAMES)
        .map(|number| format!("{prefix}{number}"))
        // A name another field has is refused, and nothing is written.
        .find(|name| {
            candidate.create_merged_field(
                pdfium::CreatableFieldFamily::Signature,
                name,
                widget_object_number,
                "",
            )
        })
        .ok_or_else(|| {
            refused(format!(
                "the engine could not make a field for the {kind}: the document refused {MAX_NAMES} names for it"
            ))
        })
}

/// `removeAppearance`: take away the appearance the widget was given when it
/// became a field. A widget of no size draws nothing, and Acrobat and pyHanko
/// give the widget of a document timestamp none.
fn remove_widget_appearance(candidate: &Document, widget: u32) -> Result<(), EngineError> {
    let annotation = candidate
        .raw_annotation_index_by_object_number(0, widget)
        .and_then(|index| candidate.raw_annotation(0, index))
        .ok_or_else(|| {
            EngineError::with_message(
                EngineErrorCode::Unknown,
                "the widget of the signature field is not on its page",
            )
        })?;
    if !annotation.remove_appearance(NORMAL_APPEARANCE) {
        return Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "the widget of the signature field kept its appearance",
        ));
    }
    Ok(())
}

/// `assertNotLocked`: refuse to sign the field called `field_name` when a
/// signature locked it. The runtime refuses it too, and can't say why. A lock
/// on names (`all`, or `exclude`) also covers a field made after it.
fn assert_not_locked(signatures: &[SignatureDto], field_name: &str) -> Result<(), EngineError> {
    let protection = derive_protection(signatures);
    let Some(lock) = field_lock_for(&protection, field_name) else { return Ok(()) };
    let locker = &signatures[lock.signature_index as usize].field_name;
    Err(refused(format!(
        "the signature in \"{locker}\" locked the field \"{field_name}\", so it can't be signed"
    ))
    .with_details(serde_json::json!({ "lockedBy": FieldSignatureLock::of(lock) })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::signature::types::{
        FieldLockAction, FieldLockSpec, SignatureCoverage, SignatureKind, SignatureSigner,
    };

    /// The signature `index`, in the field `signer-<index>`.
    fn signature(index: u32) -> SignatureDto {
        SignatureDto {
            index,
            field: FormFieldRef::ObjectNumber { field: 10 + index },
            field_name: format!("signer-{index}"),
            widget: None,
            signed: true,
            kind: SignatureKind::Signature,
            filter: None,
            sub_filter: None,
            byte_range: Some([0, 1, 2, 3]),
            contents_size_bytes: 8,
            coverage: Some(SignatureCoverage::WholeRevision),
            revision_index: Some(1),
            signer: SignatureSigner::default(),
            doc_mdp: None,
            catalog_certification: false,
            field_mdp: None,
            lock: None,
            seed_value: None,
        }
    }

    fn locks(action: FieldLockAction, fields: &[&str]) -> Option<FieldLockSpec> {
        let fields = fields.iter().map(|name| (*name).to_owned()).collect();
        Some(FieldLockSpec { action, fields, permission: None })
    }

    /// The refusal of `field` names the signature `index` and its `source`.
    fn assert_locked_by(signatures: &[SignatureDto], field: &str, index: u32, source: &str) {
        let refused = assert_not_locked(signatures, field).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::SignatureRefused, "{refused}");
        assert_eq!(
            refused.message,
            format!(
                "the signature in \"signer-{index}\" locked the field \"{field}\", \
                 so it can't be signed"
            )
        );
        assert_eq!(
            refused.details,
            Some(serde_json::json!({ "lockedBy": { "signatureIndex": index, "source": source } }))
        );
    }

    #[test]
    fn a_locked_field_names_the_lock_of_a_later_signature() {
        let mut signatures = [signature(0), signature(1), signature(2)];
        signatures[1].lock = locks(FieldLockAction::Include, &["group"]);
        assert_locked_by(&signatures, "group.total", 1, "lock");
        assert!(assert_not_locked(&signatures, "other").is_ok());
        // An unsigned field's `/Lock` locks nothing yet.
        signatures[1].signed = false;
        assert!(assert_not_locked(&signatures, "group.total").is_ok());
    }

    #[test]
    fn of_two_locks_on_a_field_the_first_is_named() {
        let mut signatures = [signature(0), signature(1), signature(2)];
        signatures[1].field_mdp = locks(FieldLockAction::Include, &["sig"]);
        signatures[1].lock = locks(FieldLockAction::Include, &["sig", "extra"]);
        signatures[2].lock = locks(FieldLockAction::All, &[]);
        // One signature's FieldMDP comes before its `/Lock`, and an earlier
        // signature before a later one.
        assert_locked_by(&signatures, "sig", 1, "fieldmdp");
        assert_locked_by(&signatures, "extra", 1, "lock");
        assert_locked_by(&signatures, "anything", 2, "lock");
    }

    #[test]
    fn a_signature_that_covers_part_of_the_file_still_locks() {
        let mut signatures = [signature(0)];
        signatures[0].coverage = Some(SignatureCoverage::Partial);
        signatures[0].field_mdp = locks(FieldLockAction::Exclude, &["free"]);
        assert_locked_by(&signatures, "sig", 0, "fieldmdp");
        assert!(assert_not_locked(&signatures, "free").is_ok());
    }

    /// `bakeWidgetAppearance` reads the mark's format first
    /// (`pictureFormatOf`), then loads the widget (`withWidgetAnnotation`):
    /// bytes that are no mark are `InvalidArg` whatever the widget is.
    #[test]
    fn a_mark_that_is_no_picture_is_refused_before_the_widget_is_looked_for() {
        let doc = Document::from_bytes(
            Library::acquire(),
            &test_support::fixture(test_support::REPORT),
            None,
        )
        .expect("report.pdf");
        // A widget on no page: loading it would be `NotFound`.
        let widget = FormWidget::new(5, 0);
        assert!(widget.page.is_none());
        let mark =
            MarkBytes { bytes: b"GIF89a: not a format a mark is read from", declared_pdf: false };
        let refused =
            bake_widget_appearance(&doc, &mut DrawingIndex::default(), &widget, mark).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{refused}");
    }

    /// A `{ pdf }` mark is opened before its widget is looked for
    /// (`pictureFormatOf` runs ahead of `withWidgetAnnotation` since
    /// 7d5691a5a): a malformed one on a widget with no page is
    /// `MalformedPdf`, not `NotFound`.
    #[test]
    fn a_malformed_pdf_mark_is_refused_before_the_widget_is_looked_for() {
        let doc = Document::from_bytes(
            Library::acquire(),
            &test_support::fixture(test_support::REPORT),
            None,
        )
        .expect("report.pdf");
        let widget = FormWidget::new(5, 0);
        assert!(widget.page.is_none());
        let mark =
            MarkBytes { bytes: b"%PDF-1.7 and then nothing a PDF holds", declared_pdf: true };
        let refused =
            bake_widget_appearance(&doc, &mut DrawingIndex::default(), &widget, mark).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::MalformedPdf, "{refused}");
    }
}
