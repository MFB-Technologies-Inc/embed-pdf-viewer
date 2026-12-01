//! Signing as a person's last step (#1187): `vectors/changes/signing-flow.json`,
//! every test of `runSigningFlowConformance.ts` as the TypeScript worker saw
//! it, replayed through `Host::call`.
//!
//! Regenerate the vector, deliberately, with:
//!   pnpm --filter @embedpdf/tooling-engine-conformance run changes
//!
//! The suite is one engine with several documents open, and a later step
//! opens what an earlier one answered (the contract its `beforeAll` builds,
//! a signed file, a signed revision). So the replay is one `Host`, its
//! documents named as the vector names them (`d1`, `d2`, ...), the cases in
//! order, each open's answer (the document's security and protection)
//! compared like any other. What changes every run is a name in the vector: bytes an answer
//! carries (`{ "$bytes": "b3" }`), a file version's SHA-256 (`"<sha:2>"`)
//! and a signing's id (`"pred-op-2"`). The first answer that carries a name
//! gives it this engine's value; every later answer is held to that value,
//! and a request that names it sends it. An open of `$bytes` opens what this
//! engine answered under the name.
//!
//! An appearance is compared by what the suite reads of its pixels (its
//! size, its largest alpha, and which earlier raster of the same widget in
//! the case it equals pixel for pixel), not by the pixels, which two builds
//! of the rasterizer may draw a bit apart (`annotation_appearance.rs`).
//! Each `forms.list` also holds `epdf_signature_core::field_value_facts_of`
//! and `field_holds_value` (what the signature plugin's `finish()` reads) to
//! what `fieldHoldsValue(fieldValueFactsOf(field))` said of the same read.
//! An analysis is compared without its steps' object by object `changes`,
//! which quote made-up names and dates. Everything else is compared as
//! `change_ops.rs` compares it: the masks, the `Host`'s own members left
//! out, a change's events.

mod common;

use std::collections::{BTreeSet, HashMap};

use common::recorded::{
    HOST_ONLY, differences, distinct_uuids, event_init, expected_result, mask, unhex,
};
use epdf_engine::host::Host;
use serde::Deserialize;
use serde_json::{Map, Value, json};

const SCHEMA_VERSION: u32 = 1;
const FILE: &str = "signing-flow.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VectorFile {
    schema_version: u32,
    kind: String,
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    covers: String,
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    /// The document the step is for, as the vector names it.
    doc: String,
    /// The open request the engine sent, when the step opens `doc`.
    #[serde(default)]
    open: Option<Value>,
    /// What the open answered: the document's security and its protection.
    #[serde(default)]
    answer: Option<Value>,
    #[serde(default)]
    exchanges: Vec<Exchange>,
    /// What the change published (`changeEvents` over its answer).
    #[serde(default)]
    events: Option<Value>,
    /// Each field a `forms.list` answered, by name: whether it holds a value.
    #[serde(default)]
    holds_value: Option<Map<String, Value>>,
}

#[derive(Debug, Deserialize)]
struct Exchange {
    request: Value,
    answer: Value,
    #[serde(default)]
    uuids: Option<usize>,
}

/// A name the vector gives a value the engine makes up: a signing's id
/// (`pred-op-n`, as `withFixedOpIds` names a version 4 UUID) or a SHA-256.
fn is_name(s: &str) -> bool {
    s.starts_with("pred-op-") || (s.starts_with("<sha:") && s.ends_with('>'))
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// What the suite reads of a raster (`appearanceRaster`): its pixels
/// without the row padding.
fn pixels_of(raster: &Value, payloads: &[Vec<u8>]) -> Option<Vec<u8>> {
    let width = raster.get("width")?.as_u64()? as usize;
    let height = raster.get("height")?.as_u64()? as usize;
    let stride = raster.get("stride")?.as_u64()? as usize;
    let data = payloads.get(raster.pointer("/data/payload")?.as_u64()? as usize)?;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        pixels.extend_from_slice(data.get(y * stride..y * stride + width * 4)?);
    }
    Some(pixels)
}

struct Flow {
    host: Host,
    next_job: u64,
    /// Bytes this engine answered, by the vector's name for them.
    bytes: HashMap<String, Vec<u8>>,
    /// This engine's value for each name the vector gives a made-up value:
    /// a SHA-256's for the whole file, a signing id's for its case.
    names: HashMap<String, Value>,
    /// Each raster of the case so far: its widget and mode, and its pixels.
    rasters: Vec<(String, Vec<u8>)>,
}

impl Flow {
    fn job(&mut self) -> u64 {
        self.next_job += 1;
        self.next_job
    }

    /// `recorded` as this engine is sent it: its job and document, each
    /// name it binds as this engine's value, and the bytes it names (`$hex`
    /// or `$bytes`) as payloads.
    fn request(&mut self, recorded: &Value, doc: &str) -> Result<(Value, Vec<Vec<u8>>), String> {
        fn walk(
            flow: &Flow,
            value: &mut Value,
            payloads: &mut Vec<Vec<u8>>,
            missing: &mut Vec<String>,
        ) {
            match value {
                Value::String(s) if is_name(s) => {
                    if let Some(bound) = flow.names.get(s.as_str()) {
                        *value = bound.clone();
                    } else {
                        assert!(s.starts_with("pred-op-"), "a request names {s} before any answer");
                    }
                }
                Value::Object(map) if map.len() == 1 && map.contains_key("$hex") => {
                    let bytes = unhex(map["$hex"].as_str().expect("hex"));
                    *value = json!({ "payload": payloads.len() });
                    payloads.push(bytes);
                }
                Value::Object(map) if map.len() == 1 && map.contains_key("$bytes") => {
                    let name = map["$bytes"].as_str().expect("a name");
                    match flow.bytes.get(name) {
                        Some(bytes) => {
                            *value = json!({ "payload": payloads.len() });
                            payloads.push(bytes.clone());
                        }
                        None => missing.push(name.to_owned()),
                    }
                }
                Value::Object(map) => {
                    map.values_mut().for_each(|v| walk(flow, v, payloads, missing));
                }
                Value::Array(items) => {
                    items.iter_mut().for_each(|v| walk(flow, v, payloads, missing));
                }
                _ => {}
            }
        }
        let mut request = recorded.clone();
        let mut payloads = Vec::new();
        let mut missing = Vec::new();
        walk(self, &mut request, &mut payloads, &mut missing);
        if !missing.is_empty() {
            return Err(format!("names bytes no answer carried here: {}", missing.join(", ")));
        }
        request["jobId"] = json!(self.job());
        request["docId"] = json!(doc);
        Ok((request, payloads))
    }

    /// `actual` with what the vector names in `expected` put as the vector
    /// puts it: bytes stored under their name, a raster as what the suite
    /// reads of it, a made-up value bound to its name (or held to the value
    /// already bound). What doesn't line up is left for the comparison.
    fn reconcile(&mut self, actual: &mut Value, expected: &Value, payloads: &[Vec<u8>]) {
        match (actual, expected) {
            (actual, Value::Object(e)) if e.len() == 1 && e.contains_key("$bytes") => {
                let name = e["$bytes"].as_str().expect("a name").to_owned();
                let at = actual.get("payload").and_then(Value::as_u64);
                if let Some(bytes) = at.and_then(|n| payloads.get(n as usize)) {
                    self.bytes.insert(name, bytes.clone());
                    *actual = expected.clone();
                }
            }
            (actual @ Value::String(_), Value::String(name)) if is_name(name) => {
                let value = actual.as_str().unwrap_or_default();
                match self.names.get(name.as_str()) {
                    Some(bound) if bound == actual => *actual = expected.clone(),
                    Some(_) => {}
                    // One to one: a value already bound to another name is
                    // left for the comparison to report.
                    None if (!name.starts_with("<sha:") || is_sha256(value))
                        && !self.names.values().any(|bound| bound == actual) =>
                    {
                        self.names.insert(name.clone(), actual.clone());
                        *actual = expected.clone();
                    }
                    None => {}
                }
            }
            (Value::Object(a), Value::Object(e)) => {
                let raster_facts = e.get("raster").and_then(|r| r.get("$raster")).is_some();
                if raster_facts
                    && let Some(pixels) = a.get("raster").and_then(|r| pixels_of(r, payloads))
                {
                    let key = json!([a.get("ref"), a.get("mode")]).to_string();
                    let max_alpha = pixels.iter().skip(3).step_by(4).copied().max().unwrap_or(0);
                    let same = self.rasters.iter().position(|(k, p)| *k == key && *p == pixels);
                    self.rasters.push((key, pixels));
                    let raster = a["raster"].as_object_mut().expect("a raster");
                    raster.remove("data");
                    raster.remove("stride");
                    raster.insert("$raster".into(), json!({ "maxAlpha": max_alpha, "same": same }));
                }
                for (key, entry) in e {
                    if key == "raster" && raster_facts {
                        continue;
                    }
                    if let Some(value) = a.get_mut(key) {
                        self.reconcile(value, entry, payloads);
                    }
                }
            }
            (Value::Array(a), Value::Array(e)) if a.len() == e.len() => {
                for (value, entry) in a.iter_mut().zip(e) {
                    self.reconcile(value, entry, payloads);
                }
            }
            _ => {}
        }
    }

    /// Open `doc` as the recorded `open` request does, with the bytes it names.
    /// The answer, when one is recorded, is compared too: the document's
    /// security and the protection its signatures put on it, which every
    /// later request's authority carries, with the moment the security was
    /// probed as `"<probed>"`.
    fn open(&mut self, doc: &str, recorded: &Value, answer: Option<&Value>) -> Result<(), String> {
        let (request, payloads) = self.request(recorded, doc)?;
        let response = self.host.call_filled(&request.to_string(), payloads);
        let mut envelope: Value =
            serde_json::from_str(&response.json).expect("the open answers JSON");
        if let Some(error) = envelope.get("error") {
            return Err(format!("{doc} would not open: {error}"));
        }
        let Some(resolve) = answer.and_then(|answer| answer.get("resolve")) else {
            return answer.map_or(Ok(()), |a| Err(format!("{doc} opened, expected {a}")));
        };
        let mut actual = envelope.get_mut("result").map(Value::take).unwrap_or(Value::Null);
        if let Some(fields) = actual.as_object_mut() {
            for key in HOST_ONLY {
                fields.remove(key);
            }
        }
        if let Some(probed) = actual.pointer_mut("/security/securityProbedAt")
            && probed.is_number()
        {
            *probed = json!("<probed>");
        }
        let actual = test_support::canonical_numbers(&mask(&actual));
        let expected = test_support::canonical_numbers(&expected_result(resolve, &actual));
        if actual != expected {
            let mut found = Vec::new();
            differences(&actual, &expected, "", &mut found, 8);
            return Err(found.join("\n    "));
        }
        Ok(())
    }

    /// Send one recorded exchange and compare its answer; `Err` says how
    /// it differs.
    fn exchange(
        &mut self,
        doc: &str,
        exchange: &Exchange,
        holds_value: Option<&Map<String, Value>>,
        published: &mut Option<Value>,
    ) -> Result<(), String> {
        let (request, payloads) = self.request(&exchange.request, doc)?;
        let response = self.host.call_filled(&request.to_string(), payloads);
        let mut envelope: Value =
            serde_json::from_str(&response.json).expect("every response is JSON");
        let outcome = match envelope.get_mut("error") {
            Some(error) => Err(error.take()),
            None => Ok(envelope.get_mut("result").map(Value::take).unwrap_or(Value::Null)),
        };
        match (exchange.answer.get("resolve"), exchange.answer.get("reject"), outcome) {
            (Some(resolve), None, Ok(mut actual)) => {
                if let Some(fields) = actual.as_object_mut() {
                    if let Some(events) = fields.get("events") {
                        *published = Some(events.clone());
                    }
                    for key in HOST_ONLY {
                        fields.remove(key);
                    }
                }
                // A save answers its size, and its bytes as the one payload
                // (`bytes_response`), as `change_ops.rs` reads a save.
                if resolve.pointer("/bytes/$bytes").is_some()
                    && actual.get("bytes").is_none()
                    && response.payloads.len() == 1
                    && let Some(fields) = actual.as_object_mut()
                {
                    fields.insert("bytes".into(), json!({ "payload": 0 }));
                }
                // The vector leaves out an analysis's object by object changes
                // (`withoutObjectChanges`): they quote made-up names and dates.
                if exchange.request["kind"] == "signatures.analyze"
                    && let Some(steps) =
                        actual.pointer_mut("/analysis/steps").and_then(Value::as_array_mut)
                {
                    for step in steps.iter_mut().filter_map(Value::as_object_mut) {
                        step.remove("changes");
                    }
                }
                // A close answers no result where the worker answers only its tag.
                if actual.is_null() {
                    actual = json!({});
                }
                let expected = expected_result(resolve, &actual);
                if let Some(holds) = holds_value {
                    held_as_recorded(&actual, holds)?;
                }
                self.reconcile(&mut actual, &expected, &response.payloads);
                if let Some(count) = exchange.uuids {
                    let mut found = BTreeSet::new();
                    distinct_uuids(&actual, &mut found);
                    if found.len() != count {
                        return Err(format!(
                            "{} distinct made-up names, expected {count}",
                            found.len()
                        ));
                    }
                }
                let actual = test_support::canonical_numbers(&mask(&actual));
                let expected = test_support::canonical_numbers(&expected);
                if actual != expected {
                    let mut found = Vec::new();
                    differences(&actual, &expected, "", &mut found, 8);
                    return Err(found.join("\n    "));
                }
                Ok(())
            }
            (Some(_), None, Err(error)) => Err(format!("refused {error}")),
            (None, Some(code), Err(error)) if error["code"] == *code => Ok(()),
            (None, Some(code), Err(error)) => Err(format!("refused {error}, expected {code}")),
            (None, Some(code), Ok(actual)) => Err(format!("answered {actual}, expected {code}")),
            _ => panic!("an exchange records neither a resolve nor a reject"),
        }
    }
}

/// Whether each field `actual` (a `forms.list` answer) lists holds a value,
/// by the signature plugin's rule, is what the TypeScript rule said of the
/// same read.
fn held_as_recorded(actual: &Value, recorded: &Map<String, Value>) -> Result<(), String> {
    let fields = actual.get("fields").and_then(Value::as_array).ok_or("no fields to judge")?;
    let judged: Map<String, Value> = fields
        .iter()
        .map(|field| {
            let facts = epdf_signature_core::field_value_facts_of(field);
            let name = field["name"].as_str().unwrap_or_default().to_owned();
            (name, json!(epdf_signature_core::field_holds_value(&facts)))
        })
        .collect();
    if judged == *recorded {
        Ok(())
    } else {
        Err(format!("holds a value: {} expected {}", Value::Object(judged), json!(recorded)))
    }
}

/// Every test of `runSigningFlowConformance.ts`, after the contract its
/// `beforeAll` builds, against one engine: the mark drawn in, the signing
/// that keeps it, the day written before the signing, the prepared form
/// that takes no change, what a signing with no lock locks kind by kind, the
/// radio group whose button exports nothing, and the next signer.
#[test]
fn a_signer_finishes_and_the_next_signer_finishes_the_same_way() {
    let path = test_support::corpus::vectors_dir("changes").join(FILE);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let vectors: VectorFile = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{FILE}: {e}"));
    assert_eq!(vectors.schema_version, SCHEMA_VERSION, "{FILE}: vector envelope moved");
    assert_eq!(vectors.kind, "signatures.signingFlow");
    assert_eq!(vectors.cases.len(), 9, "{FILE}: the contract and the runner's 8 tests");

    let mut flow = Flow {
        host: Host::new(),
        next_job: 0,
        bytes: HashMap::new(),
        names: HashMap::new(),
        rasters: Vec::new(),
    };
    let mut failures = Vec::new();
    for case in &vectors.cases {
        flow.rasters.clear();
        // `withFixedOpIds` numbers a case's own ids from 1.
        flow.names.retain(|name, _| !name.starts_with("pred-op-"));
        for (s, step) in case.steps.iter().enumerate() {
            let mut published = None;
            let mut outcome = match &step.open {
                Some(open) => flow.open(&step.doc, open, step.answer.as_ref()),
                None => Ok(()),
            };
            for exchange in &step.exchanges {
                if outcome.is_ok() {
                    outcome = flow.exchange(
                        &step.doc,
                        exchange,
                        step.holds_value.as_ref(),
                        &mut published,
                    );
                }
            }
            if let (Ok(()), Some(expected)) = (&outcome, &step.events) {
                let actual = Value::Array(
                    published
                        .as_ref()
                        .and_then(Value::as_array)
                        .map(|events| events.iter().map(event_init).collect())
                        .unwrap_or_default(),
                );
                let actual = test_support::canonical_numbers(&mask(&actual));
                if actual != test_support::canonical_numbers(expected) {
                    let mut found = Vec::new();
                    differences(&actual, expected, "/events", &mut found, 8);
                    outcome = Err(found.join("\n    "));
                }
            }
            if let Err(how) = outcome {
                let kind =
                    step.exchanges.first().map_or(json!("open"), |e| e.request["kind"].clone());
                failures.push(format!("{} step {s} {kind}: {}\n    {how}", case.name, case.covers));
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
