//! The conformance adapter: how `crates/plugin-conformance` builds this
//! plugin from a vector and calls its capability by name, plus the function
//! table. It mirrors the shims in
//! `tooling/plugin-conformance/src/suites/signature-plugin.ts`:
//!
//! - `console.error` lines starting `[signature]` log as the callback of
//!   that name while a signature factory is current (the plugin writes them
//!   through [`crate::console`]; the sink is put back when the case's kernel
//!   is dropped);
//! - `config.signer` is the `signingKey` setting, `{kind: 'cms' | 'raw', answer,
//!   ...}`, whose `sign` logs as `signer.sign`; `thunk: true` wraps it in a
//!   function that logs `signer.resolve`. `config.trust` is `{anchors}`,
//!   logged as `trust.anchors`, and `trustAnchors` when it has one, logged
//!   as `trust.trustAnchors` with each request's `check` as an ordinal (0
//!   for the first check the case makes). A per-call key is a `$fn` or a
//!   port object in the call's arguments;
//! - not in the TS shim: a trust port's `qualification`, and a trust
//!   description `{"$trust": {"kind": "certificates", "entries"}}` or
//!   `{"$trust": {"kind": "combine", "ports"}}`, which is how a browser host
//!   (`packages/core-wasm/src/redirect/plugin-signature.ts`) hands over
//!   `trustedCertificates()` and `combineTrust()`. There a request's `check`
//!   is [`TrustCheck::id`], which `packages/core-wasm/src/proxy.ts` maps to
//!   one object per check;
//! - `config.shape: 'controller'` builds `signature.plugin.ts`'s definition
//!   over `createSignatureController` with no registered settings;
//! - the `signature-annotation` factory is the suite's probe over the
//!   annotation plugin's `stamps.arm` and `stamps.isArmed`.

use std::any::Any;
use std::rc::Rc;
use std::sync::LazyLock;

use epdf_kernel::bytes::Bytes;
use epdf_kernel::js::to_value;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{
    AnyPlugin, AnyToken, Error, Token, Unsubscribe, define, is_undefined, undefined,
};
use epdf_plugin_annotation::write::stamps::StampInput;
use epdf_plugin_annotation::{ANNOTATION, AnnotationCapability};
use epdf_signature_core::claims::ClaimedAttribute;
use epdf_signature_core::transport::HttpTransport;
use epdf_signature_core::{
    CmsSignRequest, CmsSigner, Digest, QualificationRequest, RawAlgorithm, RawSigner, Requested,
    RevocationRequest, RevocationSource, SignerPort, TrustAnchors, TrustCheck, TrustPort,
    TrustRequest, TrustedCertificate, ValidationTime, combine_trust, trusted_certificates,
};
use plugin_conformance::{
    Answer, Callback, FunctionTable, Harness, HarnessPlugin, Outcome, TextMemo, with_call_signal,
};

use crate::transport::{
    JsonTransport, NonceSource, authority_options_from_json, max_cms_bytes_of,
    revocation_options_from_json, revocation_source, timestamp_authority,
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::contract::*;
use crate::controller::SignatureCapability;
use crate::model::{
    SignatureState, mark_validation_failed, mark_verdicts_pending, newly_invalidated, set_busy,
    set_target, set_verdicts,
};
use crate::services::settings::PortTable;
use crate::write::finish::SignatureFinishOptions;
use crate::{initial_signature_state, same_field_ref, signature_plugin, signature_plugin_with};

/// The adapter.
pub struct Signature;

/// The memoized reads' answers as printed, once per answer `Rc`.
#[derive(Default)]
pub(crate) struct Printed {
    settings: TextMemo<Value>,
    signatures: TextMemo<Vec<Value>>,
    unsigned: TextMemo<Vec<Value>>,
    verdicts: TextMemo<Value>,
}

/// The composed api's member order (`composeApi` over the settings, the
/// areas' slices, then the authority twins and the events).
pub const MEMBERS: &[&str] = &[
    "getSettings",
    "updateSettings",
    "resetSettings",
    "onSettingsChanged",
    "getSnapshot",
    "getStatus",
    "listSignatures",
    "listUnsignedFields",
    "getSignature",
    "listVerdicts",
    "getDocumentVerdict",
    "hasPendingVerdicts",
    "hasValidationFailed",
    "getVerdict",
    "getProtection",
    "getPending",
    "isBusy",
    "getMode",
    "getTarget",
    "canFinish",
    "refresh",
    "validate",
    "validateField",
    "analyzeChanges",
    "readRevision",
    "setTarget",
    "requestInspection",
    "reveal",
    "sign",
    "prepareSignature",
    "completeSignature",
    "cancelPending",
    "addValidationInfo",
    "fillField",
    "clearField",
    "placeMark",
    "finish",
    "canSign",
    "canFill",
    "canCertify",
    "canReadRevision",
    "canAddValidationInfo",
    "onSigned",
    "onFilled",
    "onCleared",
    "onValidated",
    "onProtectionChanged",
    "onInvalidationPredicted",
    "onTargetChanged",
    "onSignRequested",
    "onInspectionRequested",
];

fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| !v.is_null() && !is_undefined(v))
}

fn defined(value: Option<&Value>) -> Option<Value> {
    value.filter(|v| !is_undefined(v)).cloned()
}

fn bytes(value: &Value) -> Vec<u8> {
    Bytes::from_json(value).map(|b| b.0).unwrap_or_default()
}

fn answer(answer: Answer) -> Promise<Value> {
    match answer {
        Answer::Returns(value) => Promise::resolved(value),
        Answer::Throws(error) => Promise::rejected(error),
        Answer::Promise(promise) => promise,
    }
}

// ── the console ───────────────────────────────────────────────────────────────

/// The case's console sink, put back as it was when the case's kernel
/// (which holds the plugin, and with it this guard) is dropped.
struct ConsoleGuard(Option<crate::console::ConsoleSink>);

impl Drop for ConsoleGuard {
    fn drop(&mut self) {
        crate::console::set_sink(self.0.take());
    }
}

fn install_console(h: &Harness) -> Rc<ConsoleGuard> {
    let log = h.clone();
    let previous = crate::console::set_sink(Some(Rc::new(move |message: &str, error: &Error| {
        log.log("console.error", vec![json!(message), error.to_canonical()]);
    })));
    Rc::new(ConsoleGuard(previous))
}

// ── ports ─────────────────────────────────────────────────────────────────────

/// A key's `claimedAttributes`: empty when it has none.
fn claimed_attributes_of(key: &Value) -> Vec<ClaimedAttribute> {
    let claims = key.get("claimedAttributes").and_then(Value::as_array);
    claims
        .into_iter()
        .flatten()
        .map(|claim| ClaimedAttribute {
            oid: claim.get("oid").and_then(Value::as_str).unwrap_or_default().to_string(),
            values: claim
                .get("values")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(bytes)
                .collect(),
        })
        .collect()
}

fn port_from(sign: Callback, value: &Value) -> Result<SignerPort, Error> {
    if value.get("kind").and_then(Value::as_str) == Some("cms") {
        return Ok(SignerPort::Cms(CmsSigner {
            sign: Rc::new(move |request: CmsSignRequest| {
                answer(sign.call(vec![request.to_json()])).map(|v| Ok(bytes(&v)))
            }),
            hash: None,
            max_cms_bytes: max_cms_bytes_of(value),
            claimed_attributes: claimed_attributes_of(value),
        }));
    }
    Ok(SignerPort::Raw(RawSigner {
        certificate_chain: value
            .get("certificateChain")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(bytes)
            .collect(),
        algorithm: RawAlgorithm::from_name(
            value.get("algorithm").and_then(Value::as_str).unwrap_or_default(),
        )
        .ok_or_else(|| Error::new("[signature harness] unknown raw algorithm"))?,
        hash: Digest::from_name(value.get("hash").and_then(Value::as_str).unwrap_or_default())
            .ok_or_else(|| Error::new("[signature harness] unknown hash"))?,
        claimed_attributes: claimed_attributes_of(value),
        sign: Rc::new(move |data: Vec<u8>| {
            answer(sign.call(vec![Bytes(data).to_json()])).map(|v| Ok(bytes(&v)))
        }),
    }))
}

/// A key in a call's arguments: a port object whose `sign` is a `$fn`, or
/// a `$fn` that answers one.
fn call_key(value: &Value, h: &Harness) -> Result<SigningKey, Error> {
    if value.get("$fn").is_some() {
        let resolve = h.callback(value);
        let h = h.clone();
        return Ok(SigningKey::Thunk(Rc::new(move || {
            let h = h.clone();
            answer(resolve.call(Vec::new())).map(move |port| {
                let sign = h.callback(port.get("sign").unwrap_or(&Value::Null));
                port_from(sign, &port)
            })
        })));
    }
    port_from(h.callback(value.get("sign").unwrap_or(&Value::Null)), value).map(SigningKey::port)
}

/// `config.signer`: `{kind, answer, ...}`, `thunk` for a function.
fn config_key(spec: &Value, h: &Harness) -> Result<SigningKey, Error> {
    let mut sign = json!({ "$fn": "signer.sign" });
    if let (Some(Value::Object(answer)), Value::Object(out)) = (spec.get("answer"), &mut sign) {
        for (k, v) in answer {
            out.insert(k.clone(), v.clone());
        }
    }
    let port = port_from(h.callback(&sign), spec)?;
    if spec.get("thunk").and_then(Value::as_bool) != Some(true) {
        return Ok(SigningKey::port(port));
    }
    let h = h.clone();
    Ok(SigningKey::Thunk(Rc::new(move || {
        h.log("signer.resolve", Vec::new());
        Promise::resolved(port.clone())
    })))
}

/// A trust port: its `anchors`, and each of `timestampAnchors`,
/// `trustAnchors` and `qualification` it has.
struct ScriptedTrust {
    anchors: Callback,
    timestamp_anchors: Option<Callback>,
    trust_anchors: Option<Callback>,
    qualification: Option<Callback>,
    /// Whether the port is a host's (`Harness::is_live`): its requests then
    /// carry the check's own id, not the case's ordinal.
    live: bool,
}

fn anchors_of(callback: &Callback) -> Promise<Vec<Vec<u8>>> {
    answer(callback.call(Vec::new()))
        .map(|v| Ok(v.as_array().map(|a| a.iter().map(bytes).collect()).unwrap_or_default()))
}

thread_local! {
    /// The checks a case's requests carried, in the order first seen: a
    /// vector logs a request with its check's position here, as the
    /// TypeScript shim does. Cleared when a case builds the plugin.
    static CHECK_ORDINALS: std::cell::RefCell<Vec<u64>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl ScriptedTrust {
    /// `request` as the port is told it: its members in upstream's order,
    /// `check` after `atKind`, as a number. A host's port gets the check's
    /// id, unique in this process, and a vector's the case's ordinal.
    fn request_json(&self, request: &impl Serialize, check: &TrustCheck) -> Value {
        let check = if self.live {
            check.id()
        } else {
            CHECK_ORDINALS.with(|ordinals| {
                let mut ordinals = ordinals.borrow_mut();
                let position = ordinals.iter().position(|&id| id == check.id());
                position.unwrap_or_else(|| {
                    ordinals.push(check.id());
                    ordinals.len() - 1
                }) as u64
            })
        };
        let mut out = serde_json::Map::new();
        let plain = serde_json::to_value(request).unwrap_or(Value::Null);
        for (key, value) in plain.as_object().into_iter().flatten() {
            out.insert(key.clone(), value.clone());
            if key == "atKind" {
                out.insert("check".into(), json!(check));
            }
        }
        Value::Object(out)
    }
}

impl TrustPort for ScriptedTrust {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>> {
        anchors_of(&self.anchors)
    }

    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> {
        self.timestamp_anchors.as_ref().map(anchors_of)
    }

    fn has_timestamp_anchors(&self) -> bool {
        self.timestamp_anchors.is_some()
    }

    fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> {
        let callback = self.trust_anchors.as_ref()?;
        let asked = callback.call(vec![self.request_json(request, &request.check)]);
        Some(answer(asked).map(|answer| {
            serde_json::from_value(answer).map_err(|error| {
                Error::new(format!("[signature harness] not a trustAnchors answer: {error}"))
            })
        }))
    }

    fn has_trust_anchors(&self) -> bool {
        self.trust_anchors.is_some()
    }

    fn qualification(&self, request: &QualificationRequest) -> Option<Promise<Value>> {
        let callback = self.qualification.as_ref()?;
        Some(answer(callback.call(vec![self.request_json(request, &request.check)])))
    }

    fn has_qualification(&self) -> bool {
        self.qualification.is_some()
    }
}

struct ScriptedRevocation(Callback);

impl RevocationSource for ScriptedRevocation {
    fn fetch(&self, request: RevocationRequest) -> Promise<Vec<u8>> {
        let mut out = serde_json::Map::new();
        out.insert("kind".into(), json!(request.kind()));
        out.insert("url".into(), json!(request.url()));
        if let RevocationRequest::Ocsp { body, .. } = &request {
            out.insert("body".into(), Bytes(body.clone()).to_json());
        }
        answer(self.0.call(vec![Value::Object(out)])).map(|v| Ok(bytes(&v)))
    }
}

/// A scripted callback named `name`, answering as `spec.answer` says.
fn scripted(name: &str, spec: &Value, h: &Harness) -> Callback {
    let mut callback = json!({ "$fn": name });
    if let (Some(Value::Object(answer)), Value::Object(out)) = (spec.get("answer"), &mut callback) {
        for (k, v) in answer {
            out.insert(k.clone(), v.clone());
        }
    }
    h.callback(&callback)
}

/// A CMS key over a scripted `sign`, with the `maxCmsBytes` its spec
/// declares.
fn cms_signer(sign: Callback, spec: &Value) -> CmsSigner {
    CmsSigner {
        sign: Rc::new(move |request: CmsSignRequest| {
            answer(sign.call(vec![request.to_json()])).map(|v| Ok(bytes(&v)))
        }),
        hash: None,
        max_cms_bytes: max_cms_bytes_of(spec),
        claimed_attributes: claimed_attributes_of(spec),
    }
}

/// A host transport: `transport` a `$fn` that takes the flat request and
/// answers the flat outcome (`crate::transport`). Not in the TS shim: it is
/// how a browser host (`epdf-web`) hands the D-1 transport over.
fn transport_of(spec: &Value, h: &Harness) -> Option<Rc<dyn HttpTransport>> {
    let transport = spec.get("transport").filter(|t| t.get("$fn").is_some())?;
    let callback = h.callback(transport);
    Some(Rc::new(JsonTransport(Rc::new(move |request| answer(callback.call(vec![request]))))))
}

/// A timestamp authority from a spec: over a host transport (`transport`
/// and `httpTimestampAuthority`'s options), a port whose `sign` is a `$fn`
/// (upstream's `CmsSigner`), or else scripted as `authority.sign`.
pub fn timestamp_authority_of(spec: &Value, h: &Harness) -> Result<CmsSigner, Error> {
    if let Some(transport) = transport_of(spec, h) {
        let options = authority_options_from_json(spec)?;
        return Ok(timestamp_authority(transport, options, NonceSource::Random));
    }
    if let Some(sign) = spec.get("sign").filter(|s| s.get("$fn").is_some()) {
        let mut signer = cms_signer(h.callback(sign), spec);
        signer.hash = spec.get("hash").and_then(Value::as_str).and_then(Digest::from_name);
        return Ok(signer);
    }
    Ok(cms_signer(scripted("authority.sign", spec, h), spec))
}

/// A revocation source from a spec: over a host transport (`transport` and
/// `httpRevocationSource`'s options), a port whose `fetch` is a `$fn`, or
/// else scripted as `revocation.fetch`.
pub fn revocation_source_of(spec: &Value, h: &Harness) -> Result<Rc<dyn RevocationSource>, Error> {
    revocation_source_named(spec, "revocation.fetch", h)
}

/// [`revocation_source_of`], scripted as `name` when the spec names no
/// transport and no `fetch`.
fn revocation_source_named(
    spec: &Value,
    name: &str,
    h: &Harness,
) -> Result<Rc<dyn RevocationSource>, Error> {
    if let Some(transport) = transport_of(spec, h) {
        return Ok(revocation_source(transport, revocation_options_from_json(spec)?));
    }
    if let Some(fetch) = spec.get("fetch").filter(|f| f.get("$fn").is_some()) {
        return Ok(Rc::new(ScriptedRevocation(h.callback(fetch))));
    }
    Ok(Rc::new(ScriptedRevocation(scripted(name, spec, h))))
}

/// A registered trust port from a spec: a description ([`described_trust`]),
/// or its `anchors` scripted as `<setting>.anchors` with the answer
/// `anchors` gives, `trustAnchors` and `qualification` the same way when
/// the spec has them (`<setting>.trustAnchors`, `<setting>.qualification`),
/// and its own `timestampAnchors`, a `$fn`, when the spec has one.
fn registered_trust(spec: &Value, setting: &str, h: &Harness) -> Result<Rc<dyn TrustPort>, Error> {
    if let Some(description) = spec.get("$trust") {
        return described_trust(description, h);
    }
    let member = |name: &str, answer: &Value| {
        let mut callback = json!({ "$fn": format!("{setting}.{name}") });
        if let (Value::Object(answer), Value::Object(out)) = (answer, &mut callback) {
            for (k, v) in answer {
                out.insert(k.clone(), v.clone());
            }
        }
        h.callback(&callback)
    };
    let named = |name: &str| present(spec.get(name)).map(|answer| member(name, answer));
    Ok(Rc::new(ScriptedTrust {
        anchors: member("anchors", spec.get("anchors").unwrap_or(&Value::Null)),
        timestamp_anchors: present(spec.get("timestampAnchors")).map(|a| h.callback(a)),
        trust_anchors: named("trustAnchors"),
        qualification: named("qualification"),
        live: h.is_live(),
    }))
}

/// A trust port `updateSettings` names, or one a description combines: a
/// description ([`described_trust`]), or a port whose `anchors` is a `$fn`,
/// with each of `timestampAnchors`, `trustAnchors` and `qualification` it
/// has, each a `$fn`.
fn changed_trust(spec: &Value, h: &Harness) -> Result<Rc<dyn TrustPort>, Error> {
    if let Some(description) = spec.get("$trust") {
        return described_trust(description, h);
    }
    let member = |name: &str| present(spec.get(name)).map(|f| h.callback(f));
    Ok(Rc::new(ScriptedTrust {
        anchors: h.callback(spec.get("anchors").unwrap_or(&Value::Null)),
        timestamp_anchors: member("timestampAnchors"),
        trust_anchors: member("trustAnchors"),
        qualification: member("qualification"),
        live: h.is_live(),
    }))
}

/// A trust description's port: `{kind: "certificates", entries}` is
/// [`trusted_certificates`] over the entries, `Err` where it refuses one,
/// and `{kind: "combine", ports}` is [`combine_trust`] over the ports, each
/// read as [`changed_trust`] reads one.
fn described_trust(description: &Value, h: &Harness) -> Result<Rc<dyn TrustPort>, Error> {
    match description.get("kind").and_then(Value::as_str) {
        Some("certificates") => {
            let entries = description.get("entries").cloned().unwrap_or(Value::Null);
            let entries: Vec<TrustedCertificate> =
                serde_json::from_value(entries).map_err(|error| {
                    Error::new(format!("[signature harness] not trusted certificates: {error}"))
                })?;
            trusted_certificates(entries)
        }
        Some("combine") => {
            let ports = description.get("ports").and_then(Value::as_array);
            let ports = ports.into_iter().flatten().map(|port| changed_trust(port, h));
            Ok(combine_trust(ports.collect::<Result<_, _>>()?))
        }
        _ => Err(Error::new(format!("[signature harness] not a trust description: {description}"))),
    }
}

/// A per-call timestamp authority: `null` for none, a host transport, or a
/// port whose `sign` is a `$fn`.
fn call_authority(value: Option<&Value>, h: &Harness) -> Result<Option<Option<CmsSigner>>, Error> {
    let Some(value) = defined(value) else { return Ok(None) };
    if value.is_null() {
        return Ok(Some(None));
    }
    if let Some(transport) = transport_of(&value, h) {
        let options = authority_options_from_json(&value)?;
        return Ok(Some(Some(timestamp_authority(transport, options, NonceSource::Random))));
    }
    Ok(Some(Some(cms_signer(h.callback(value.get("sign").unwrap_or(&Value::Null)), &value))))
}

/// `configOf(spec, env)`: only the settings the spec names. `timestampTrust`
/// is scripted as `timestampTrust.anchors` and `validationRevocation` as
/// `validationRevocation.fetch`, apart from `trust` and `revocation`.
fn config_of(spec: &Value, h: &Harness) -> Result<SignatureConfig, Error> {
    let trust = present(spec.get("trust"))
        .map(|t| registered_trust(t, "trust", h).map(Some))
        .transpose()?;
    let timestamp_trust = present(spec.get("timestampTrust"))
        .map(|t| registered_trust(t, "timestampTrust", h).map(Some))
        .transpose()?;
    let validation_revocation = present(spec.get("validationRevocation"))
        .map(|r| revocation_source_named(r, "validationRevocation.fetch", h).map(Some))
        .transpose()?;
    let timestamp_authority = present(spec.get("timestampAuthority"))
        .map(|a| timestamp_authority_of(a, h).map(Some))
        .transpose()?;
    let revocation = present(spec.get("revocation"))
        .map(|r| revocation_source_of(r, h).map(Some))
        .transpose()?;
    Ok(SignatureConfig {
        mode: defined(spec.get("mode")).map(|m| m.as_str().and_then(SignatureMode::from_name)),
        allow_certify: spec.get("allowCertify").and_then(Value::as_bool),
        // `signer` is a vector's scripted key; `signingKey` the setting as an
        // app registers it (a browser host through `epdf-web`), read as a
        // per-call key is.
        signing_key: match present(spec.get("signer")) {
            Some(spec) => Some(config_key(spec, h)?),
            None => present(spec.get("signingKey")).map(|k| call_key(k, h)).transpose()?,
        }
        .map(Some),
        trust,
        timestamp_trust,
        timestamp_authority,
        revocation,
        validation_revocation,
        document_timestamp: spec.get("documentTimestamp").and_then(Value::as_bool),
    })
}

/// `updateSettings(changes)`'s argument: only the settings it names, each
/// `null` for none. A key is a per-call key ([`call_key`]), `trust` and
/// `timestampTrust` a port as [`changed_trust`] reads one, and an authority
/// or a revocation source (`revocation` or `validationRevocation`) is read
/// as the registration reads one. The plain settings read as
/// [`config_of`] reads them.
fn changes_of(value: Option<&Value>, h: &Harness) -> Result<SignatureConfig, Error> {
    let Some(changes) = present(value) else { return Ok(SignatureConfig::default()) };
    let member = |name: &str| defined(changes.get(name));
    let nullable = |name: &str| member(name).map(|v| (!v.is_null()).then_some(v));
    Ok(SignatureConfig {
        signing_key: nullable("signingKey")
            .map(|k| k.map(|k| call_key(&k, h)).transpose())
            .transpose()?,
        mode: member("mode").map(|m| m.as_str().and_then(SignatureMode::from_name)),
        timestamp_authority: nullable("timestampAuthority")
            .map(|a| a.map(|a| timestamp_authority_of(&a, h)).transpose())
            .transpose()?,
        revocation: nullable("revocation")
            .map(|r| r.map(|r| revocation_source_of(&r, h)).transpose())
            .transpose()?,
        validation_revocation: nullable("validationRevocation")
            .map(|r| {
                r.map(|r| revocation_source_named(&r, "validationRevocation.fetch", h)).transpose()
            })
            .transpose()?,
        document_timestamp: changes.get("documentTimestamp").and_then(Value::as_bool),
        trust: nullable("trust")
            .map(|t| t.map(|t| changed_trust(&t, h)).transpose())
            .transpose()?,
        timestamp_trust: nullable("timestampTrust")
            .map(|t| t.map(|t| changed_trust(&t, h)).transpose())
            .transpose()?,
        allow_certify: changes.get("allowCertify").and_then(Value::as_bool),
    })
}

// ── arguments ─────────────────────────────────────────────────────────────────

fn mark_of(value: Option<&Value>) -> Option<Mark> {
    let value = present(value)?;
    if let Some(asset_id) = value.get("assetId") {
        return Some(Mark::Asset {
            asset_id: match asset_id {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            },
        });
    }
    Some(Mark::Source { source: value.get("source").cloned().unwrap_or_else(undefined) })
}

fn sign_input(value: &Value, h: &Harness) -> Result<SignFieldInput, Error> {
    Ok(SignFieldInput {
        field: value.get("field").cloned().unwrap_or_else(undefined),
        mark: mark_of(value.get("mark")),
        signing_key: present(value.get("signingKey")).map(|k| call_key(k, h)).transpose()?,
        signer: defined(value.get("signer")),
        appearance: defined(value.get("appearance")),
        certify: defined(value.get("certify")),
        lock: defined(value.get("lock")),
        timestamp_authority: call_authority(value.get("timestampAuthority"), h)?,
        contents_size_bytes: defined(value.get("contentsSizeBytes")),
    })
}

/// `finish(options)`'s options, without a signal: the call adds its own
/// ([`with_call_signal`]).
fn finish_options(value: Option<&Value>, h: &Harness) -> Result<SignatureFinishOptions, Error> {
    let Some(value) = value else {
        return Ok(SignatureFinishOptions::default());
    };
    let lock = match value.get("lock") {
        None => None,
        Some(lock) if is_undefined(lock) => None,
        Some(Value::Null) => Some(None),
        Some(lock) => Some(Some(lock.clone())),
    };
    Ok(SignatureFinishOptions {
        field: defined(value.get("field")),
        signing_key: present(value.get("signingKey")).map(|k| call_key(k, h)).transpose()?,
        timestamp_authority: call_authority(value.get("timestampAuthority"), h)?,
        signer: defined(value.get("signer")),
        certify: defined(value.get("certify")),
        lock,
        contents_size_bytes: defined(value.get("contentsSizeBytes")),
        signal: None,
    })
}

fn prepare_input(value: &Value, h: &Harness) -> Result<PrepareSignatureInput, Error> {
    Ok(PrepareSignatureInput {
        field: value.get("field").cloned().unwrap_or_else(undefined),
        mark: mark_of(value.get("mark")),
        appearance: defined(value.get("appearance")),
        signer: defined(value.get("signer")),
        certify: defined(value.get("certify")),
        lock: defined(value.get("lock")),
        sub_filter: defined(value.get("subFilter")),
        digest: defined(value.get("digest")),
        timestamp_authority: call_authority(value.get("timestampAuthority"), h)?,
        contents_size_bytes: defined(value.get("contentsSizeBytes")),
    })
}

fn validate_options(value: Option<&Value>, signal: AbortSignal) -> SignatureValidateOptions {
    let signal = Some(signal);
    let Some(opts) = present(value) else {
        return SignatureValidateOptions { signal, ..Default::default() };
    };
    let at = present(opts.get("validationTime")).map(|at| {
        match at.get("kind").and_then(Value::as_str) {
            Some("earliest-timestamp") => Requested::Earliest,
            Some("timestamp") => Requested::At(ValidationTime::Timestamp {
                stamped_at: at.get("genTime").and_then(Value::as_str).unwrap_or_default().into(),
            }),
            _ => Requested::At(ValidationTime::Now),
        }
    });
    SignatureValidateOptions {
        validation_time: at,
        until: present(opts.get("until")).and_then(Value::as_str).map(str::to_string),
        signal,
    }
}

fn optional(value: Option<Value>) -> Value {
    value.unwrap_or(Value::Null)
}

fn unsubscribe_ref(h: &Harness, un: Unsubscribe) -> Outcome {
    Outcome::Returned(h.register_fn(Rc::new(move |_| {
        un.call();
        Outcome::undefined()
    })))
}

/// An event hook: subscribe a scripted callback, return its unsubscribe.
fn hook<E: Serialize + 'static>(
    h: &Harness,
    spec: Option<&Value>,
    subscribe: impl FnOnce(Box<dyn Fn(&E) -> Result<(), Error>>) -> Unsubscribe,
) -> Outcome {
    let callback = h.callback(spec.unwrap_or(&Value::Null));
    let off = subscribe(Box::new(move |event: &E| match callback.call(vec![to_value(event)]) {
        Answer::Throws(error) => Err(error),
        _ => Ok(()),
    }));
    unsubscribe_ref(h, off)
}

fn value_promise<T: Clone + 'static>(
    promise: Promise<T>,
    map: impl Fn(&T) -> Value + 'static,
) -> Outcome {
    Outcome::Promise(promise.map(move |v| Ok(map(&v))))
}

/// A call with the signal of the options it was given.
fn signalled<T: Clone + 'static>(
    options: Option<&Value>,
    run: impl FnOnce(OperationOptions) -> Promise<T>,
) -> Promise<T> {
    with_call_signal(options, |signal| run(OperationOptions { signal: Some(signal) }))
}

fn call_signature(
    cap: &SignatureCapability,
    method: &str,
    args: &[Value],
    h: &Harness,
) -> Result<Outcome, Error> {
    let arg = |i: usize| args.get(i).filter(|v| !is_undefined(v));
    let field = || arg(0).cloned().unwrap_or_else(undefined);
    Ok(match method {
        "getSettings" => Outcome::Text(cap.0.printed.settings.get_or_print(&cap.settings_json())),
        "updateSettings" => {
            cap.update_settings(&changes_of(arg(0), h)?);
            Outcome::undefined()
        }
        "resetSettings" => {
            cap.reset_settings();
            Outcome::undefined()
        }
        "getSnapshot" => Outcome::Returned(optional(cap.get_snapshot())),
        "getStatus" => Outcome::Returned(json!(cap.get_status().as_str())),
        "listSignatures" => {
            Outcome::Text(cap.0.printed.signatures.get_or_print(&cap.list_signatures()))
        }
        "listUnsignedFields" => {
            Outcome::Text(cap.0.printed.unsigned.get_or_print(&cap.list_unsigned_fields()))
        }
        "getSignature" => Outcome::Returned(optional(cap.get_signature(&field()))),
        "listVerdicts" => match cap.list_verdicts() {
            Some(verdicts) => Outcome::Text(cap.0.printed.verdicts.get_or_print(&verdicts)),
            None => Outcome::Returned(Value::Null),
        },
        "getDocumentVerdict" => {
            Outcome::Returned(cap.get_document_verdict().map_or(Value::Null, |v| (*v).clone()))
        }
        "hasPendingVerdicts" => Outcome::Returned(json!(cap.has_pending_verdicts())),
        "hasValidationFailed" => Outcome::Returned(json!(cap.has_validation_failed())),
        "getVerdict" => Outcome::Returned(optional(cap.get_verdict(&field()))),
        "getProtection" => Outcome::Returned(optional(cap.get_protection())),
        "getPending" => Outcome::Returned(cap.get_pending_json()),
        "isBusy" => Outcome::Returned(json!(cap.is_busy())),
        "getMode" => Outcome::Returned(json!(cap.get_mode().as_str())),
        "getTarget" => Outcome::Returned(optional(cap.get_target())),
        "refresh" => {
            value_promise(signalled(arg(0), |o| cap.refresh(o)), |()| epdf_kernel::undefined())
        }
        "validate" => value_promise(
            with_call_signal(arg(0), |signal| cap.validate(validate_options(arg(0), signal))),
            |v| (**v).clone(),
        ),
        "validateField" => Outcome::Promise(with_call_signal(arg(1), |signal| {
            cap.validate_field(field(), validate_options(arg(1), signal))
        })),
        "analyzeChanges" => {
            Outcome::Promise(signalled(arg(1), |o| cap.analyze_changes(field(), o)))
        }
        "readRevision" => Outcome::Promise(signalled(arg(1), |o| cap.read_revision(field(), o))),
        "setTarget" => {
            cap.set_target(present(arg(0)).cloned());
            Outcome::undefined()
        }
        "requestInspection" => {
            cap.request_inspection(field());
            Outcome::undefined()
        }
        "reveal" => {
            cap.reveal(&field());
            Outcome::undefined()
        }
        "sign" => {
            let input = sign_input(&field(), h)?;
            Outcome::Promise(signalled(arg(1), |o| cap.sign(input, o)))
        }
        "prepareSignature" => {
            let input = prepare_input(&field(), h)?;
            Outcome::Promise(signalled(arg(1), |o| cap.prepare_signature(input, o)))
        }
        "completeSignature" => {
            let id = arg(0).map(|v| crate::js::template(Some(v))).unwrap_or_default();
            let cms = arg(1).map(bytes).unwrap_or_default();
            Outcome::Promise(signalled(arg(2), |o| cap.complete_signature(id, cms, o)))
        }
        "cancelPending" => Outcome::promise_unit(signalled(arg(0), |o| cap.cancel_pending(o))),
        "addValidationInfo" => Outcome::Promise(signalled(arg(1), |o| {
            cap.add_validation_info(present(arg(0)).cloned(), o)
        })),
        "fillField" => {
            let mark = mark_of(arg(1)).ok_or_else(|| Error::new("[signature harness] no mark"))?;
            Outcome::promise_unit(signalled(arg(2), |o| cap.fill_field(field(), mark, o)))
        }
        "clearField" => Outcome::promise_unit(signalled(arg(1), |o| cap.clear_field(field(), o))),
        "placeMark" => {
            let mark = mark_of(arg(0)).ok_or_else(|| Error::new("[signature harness] no mark"))?;
            let target = arg(1).cloned().unwrap_or(Value::Null);
            let target = match target.get("field") {
                Some(field) => PlaceTarget::Field(field.clone()),
                None => PlaceTarget::Free(target),
            };
            value_promise(
                signalled(arg(2), |o| cap.place_mark(mark, target, o)),
                PlaceMarkResult::to_json,
            )
        }
        "finish" => {
            let options = finish_options(arg(0), h)?;
            Outcome::Promise(with_call_signal(arg(0), |signal| {
                cap.finish(SignatureFinishOptions { signal: Some(signal), ..options })
            }))
        }
        "canFinish" => Outcome::Returned(json!(cap.can_finish())),
        "canSign" => Outcome::Returned(json!(cap.can_sign(&field()))),
        "canFill" => Outcome::Returned(json!(cap.can_fill(&field()))),
        "canCertify" => Outcome::Returned(json!(cap.can_certify())),
        "canReadRevision" => Outcome::Returned(json!(cap.can_read_revision())),
        "canAddValidationInfo" => Outcome::Returned(json!(cap.can_add_validation_info())),
        "onSettingsChanged" => {
            let callback = h.callback(arg(0).unwrap_or(&Value::Null));
            let off = cap.on_settings_changed_json(move |settings, changed| {
                match callback.call(vec![json!({ "settings": settings, "changedKeys": changed })]) {
                    Answer::Throws(error) => Err(error),
                    _ => Ok(()),
                }
            });
            unsubscribe_ref(h, off)
        }
        "onSigned" => hook(h, arg(0), |f| cap.on_signed(f)),
        "onFilled" => hook(h, arg(0), |f| cap.on_filled(f)),
        "onCleared" => hook(h, arg(0), |f| cap.on_cleared(f)),
        "onValidated" => hook(h, arg(0), |f| cap.on_validated(f)),
        "onProtectionChanged" => hook(h, arg(0), |f| cap.on_protection_changed(f)),
        "onInvalidationPredicted" => hook(h, arg(0), |f| cap.on_invalidation_predicted(f)),
        "onTargetChanged" => hook(h, arg(0), |f| cap.on_target_changed(f)),
        "onSignRequested" => hook(h, arg(0), |f| cap.on_sign_requested(f)),
        "onInspectionRequested" => hook(h, arg(0), |f| cap.on_inspection_requested(f)),
        other => Outcome::Threw(Error::new(format!("[scenario] \"{other}\" is not a function"))),
    })
}

// ── the annotation probe ──────────────────────────────────────────────────────

/// The suite's `signature-annotation` probe: `stamps.arm` and
/// `stamps.isArmed` over the document's annotation plugin.
#[derive(Clone)]
pub struct AnnotationProbe(AnnotationCapability);

/// The probe's token (`env.token('signature-annotation')`).
pub static ANNOTATION_PROBE: LazyLock<Token<AnnotationProbe>> =
    LazyLock::new(|| Token::new("signature-annotation"));

fn annotation_probe() -> AnyPlugin {
    define::<Value, Value>("signature-annotation")
        .document_scoped()
        .requires(ANNOTATION.any())
        .create(&ANNOTATION_PROBE, |cx| Ok((AnnotationProbe(cx.get(&ANNOTATION)?), None)))
        .build()
}

fn call_probe(probe: &AnnotationProbe, method: &str, args: &[Value]) -> Outcome {
    match method {
        "arm" => {
            let input = StampInput::read(args.first().unwrap_or(&Value::Null));
            Outcome::promise_unit(probe.0.stamps_arm(input, None))
        }
        "isArmed" => Outcome::Returned(json!(probe.0.stamps_is_armed())),
        other => Outcome::Threw(Error::new(format!("[scenario] \"{other}\" is not a function"))),
    }
}

impl HarnessPlugin for Signature {
    fn factories(&self) -> Vec<&'static str> {
        vec!["signature", "signature-annotation"]
    }

    fn build(&self, factory: &str, config: &Value, h: &Harness) -> Result<AnyPlugin, Error> {
        if factory == "signature-annotation" {
            return Ok(annotation_probe());
        }
        // A live harness logs nothing, so its kernel leaves the thread's sink
        // alone: two of them may go in any order.
        let console = (!h.is_live()).then(|| install_console(h));
        if !h.is_live() {
            // A case's checks are numbered from 0.
            CHECK_ORDINALS.with(|ordinals| ordinals.borrow_mut().clear());
        }
        let plugin = match present(Some(config)) {
            None => signature_plugin(SignatureConfig::default()),
            Some(spec) if spec.get("shape").is_none() => signature_plugin(config_of(spec, h)?),
            // `signature.plugin.ts`'s definition over the unit-test shape:
            // the settings from the definition, none registered.
            Some(_) => signature_plugin_with(Rc::new(PortTable::default()), None),
        };
        Ok(match console {
            Some(console) => keep_alive(plugin, console),
            None => plugin,
        })
    }

    fn tokens(&self) -> Vec<AnyToken> {
        vec![SIGNATURE.any().clone(), ANNOTATION_PROBE.any().clone()]
    }

    fn call(
        &self,
        capability: &Rc<dyn Any>,
        method: &str,
        args: Vec<Value>,
        h: &Harness,
    ) -> Option<Outcome> {
        if let Some(probe) = capability.downcast_ref::<AnnotationProbe>() {
            return Some(call_probe(probe, method, &args));
        }
        let cap = capability.downcast_ref::<SignatureCapability>()?;
        Some(call_signature(cap, method, &args, h).unwrap_or_else(Outcome::Threw))
    }

    fn members(&self, capability: &Rc<dyn Any>) -> Option<Vec<&'static str>> {
        capability.downcast_ref::<SignatureCapability>()?;
        Some(MEMBERS.to_vec())
    }
}

/// The plugin, holding `guard` for as long as the kernel holds it.
fn keep_alive(plugin: AnyPlugin, guard: Rc<ConsoleGuard>) -> AnyPlugin {
    let mut def = Rc::try_unwrap(plugin).unwrap_or_else(|_| unreachable!("a fresh plugin"));
    if let Some(create) = def.create.take() {
        def.create = Some(Rc::new(move |cx| {
            let _held = &guard;
            create(cx)
        }));
    }
    Rc::new(def)
}

// ── functions ─────────────────────────────────────────────────────────────────

fn initial_signature_state_fn(_: &[Value]) -> Result<Value, Error> {
    Ok(to_value(&initial_signature_state()))
}

fn state_arg(value: &Value) -> Result<Rc<SignatureState>, Error> {
    SignatureState::from_json(value).map(Rc::new)
}

fn member(value: Option<&Value>) -> Option<Rc<Value>> {
    value.filter(|v| !v.is_null() && !is_undefined(v)).cloned().map(Rc::new)
}

fn set_verdicts_fn(a: &[Value]) -> Result<Value, Error> {
    Ok(to_value(&*set_verdicts(&state_arg(&a[0])?, member(a.get(1)), member(a.get(2)))))
}

fn mark_verdicts_pending_fn(a: &[Value]) -> Result<Value, Error> {
    Ok(to_value(&*mark_verdicts_pending(&state_arg(&a[0])?)))
}

fn mark_validation_failed_fn(a: &[Value]) -> Result<Value, Error> {
    Ok(to_value(&*mark_validation_failed(&state_arg(&a[0])?)))
}

fn newly_invalidated_fn(a: &[Value]) -> Result<Value, Error> {
    let previous = a.first().filter(|v| !v.is_null() && !is_undefined(v));
    Ok(Value::Array(newly_invalidated(previous, &a[1])))
}

fn set_busy_fn(a: &[Value]) -> Result<Value, Error> {
    let busy = a.get(1).is_some_and(crate::js::truthy);
    Ok(to_value(&*set_busy(&state_arg(&a[0])?, busy)))
}

/// The suite's `setTarget(target, field)`: the transition from a state
/// whose target is `target`, and whether it changed.
fn set_target_fn(a: &[Value]) -> Result<Value, Error> {
    let before = Rc::new(SignatureState { target: member(a.first()), ..initial_signature_state() });
    let state = set_target(&before, member(a.get(1)));
    Ok(json!({ "changed": !Rc::ptr_eq(&state, &before), "state": to_value(&*state) }))
}

fn mark_role_of_fn(a: &[Value]) -> Result<Value, Error> {
    Ok(to_value(&mark_role_of(a[0].get("name").and_then(Value::as_str).unwrap_or_default())))
}

fn same_ref_fn(a: &[Value]) -> Result<Value, Error> {
    Ok(json!(same_field_ref(&a[0], &a[1])))
}

/// The pure functions, by the names the vectors use.
pub fn functions() -> FunctionTable {
    vec![
        ("initialSignatureState", initial_signature_state_fn),
        ("setVerdicts", set_verdicts_fn),
        ("markVerdictsPending", mark_verdicts_pending_fn),
        ("markValidationFailed", mark_validation_failed_fn),
        ("newlyInvalidated", newly_invalidated_fn),
        ("setBusy", set_busy_fn),
        ("setTarget", set_target_fn),
        ("markRoleOf", mark_role_of_fn),
        ("sameRef", same_ref_fn),
    ]
}

// ── seams for the plugin's own tests ──────────────────────────────────────────

#[cfg(feature = "test-seams")]
pub use crate::sync::validation::{Validator, replace_validator};

/// `validation.validateNow()`: one of the plugin's own judgements, as
/// `packages/plugin/signature/test/sync/validation.test.ts` starts one.
pub fn validate_now(signature: &SignatureCapability) {
    signature.validate_now();
}

/// `validation.revalidateSoon()`: invalidate now and judge once the edits
/// pause, as `packages/plugin/signature/test/sync/validation.test.ts` stands
/// for an edit.
pub fn revalidate_soon(signature: &SignatureCapability) {
    signature.revalidate_soon();
}
