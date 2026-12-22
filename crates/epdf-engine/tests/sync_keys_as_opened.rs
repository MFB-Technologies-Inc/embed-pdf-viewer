//! `doc.sync` reads no key at open: a page's keys are read at its first
//! need, and must be read while the page is still as the file was opened
//! (`packages/engine/main/test/sync-keys-as-opened.test.ts`). Every write
//! kind of the wire runs on one engine, and each one that can be undone is
//! undone and redone; the keys of every annotation the file came with must
//! then be the same as on an engine that wrote nothing.
//!
//! Upstream watches `pagesWrittenBy` and `readPageKeys` with `vi.mock`;
//! here [`probe`] records each. Upstream's per-write `test` calls are one
//! loop here, each failure naming its kind and case.

mod common;

use common::sync_network::*;
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::features::sync::probe;
use epdf_engine::host::RequestEffect;
use epdf_engine::page_space::boundary::WireKind;
use epdf_engine::sync::encode_sync_key;
use epdf_engine::sync::types::{SyncChange, SyncKey};
use serde_json::{Value, json};

const FAKE_CMS: [u8; 5] = [0x30, 3, 2, 1, 1];
const NEW_LIST: [u8; 7] = [0x30, 0x05, 0x04, 0x03, 0x6e, 0x65, 0x77];

fn p(n: u64) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

fn fqn(name: &str) -> Value {
    json!({ "kind": "fqn", "name": name })
}

fn boxed(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y, "width": 30, "height": 20 })
}

/// Three pages, as an app may get them: a file no engine wrote. Each
/// annotation is an object of its own but one, written in its page's list.
fn tricky_file(links: usize) -> Vec<u8> {
    let rect = |x: u32, y: u32| format!("/Rect [{x} {y} {} {}]", x + 20, y + 20);
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [12 0 R 20 0 R] /CO [12 0 R] /DR << /Font << /Helv 6 0 R >> >> /DA (/Helv 0 Tf 0 g) >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [7 0 R 8 0 R 9 0 R 10 0 R 11 0 R 21 0 R 13 0 R << /Type /Annot /Subtype /Square /Rect [300 300 350 350] /C [0 0 1] >>] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [14 0 R 15 0 R 16 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [17 0 R 18 0 R 19 0 R 20 0 R] >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        format!("<< /Type /Annot /Subtype /Text {} /NM (twin) /Contents (twin a) /P 3 0 R >>", rect(10, 10)),
        format!("<< /Type /Annot /Subtype /Text {} /NM (twin) /Contents (twin b) /P 3 0 R >>", rect(40, 10)),
        format!("<< /Type /Annot /Subtype /Text {} /NM (only) /Contents (only) /Popup 10 0 R /P 3 0 R >>", rect(70, 10)),
        "<< /Type /Annot /Subtype /Popup /Rect [100 10 200 60] /Parent 9 0 R /P 3 0 R >>".into(),
        format!("<< /Type /Annot /Subtype /Text {} /NM (reply) /Contents (reply) /IRT 9 0 R /P 3 0 R >>", rect(70, 40)),
        "<< /FT /Tx /T (name) /V (filled) /DA (/Helv 0 Tf 0 g) /Kids [21 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Square /Rect [10 140 60 190] /NM (paired) /C [1 0 0] /P 3 0 R >>".into(),
        format!("<< /Type /Annot /Subtype /Text {} /NM (only) /Contents (only on two) /P 4 0 R >>", rect(10, 10)),
        "<< /Type /Annot /Subtype /Square /Rect [40 40 90 90] /C [0 1 0] /P 4 0 R >>".into(),
        format!("<< /Type /Annot /Subtype /Text {} /NM (twin) /Contents (twin on two) /P 4 0 R >>", rect(100, 10)),
        format!("<< /Type /Annot /Subtype /Text {} /NM (third) /Contents (third) /P 5 0 R >>", rect(10, 10)),
        "<< /Type /Annot /Subtype /Redact /Rect [200 200 260 260] /NM (third) /P 5 0 R >>".into(),
        "<< /Type /Annot /Subtype /Circle /Rect [40 40 90 90] /C [0 0 0] /P 5 0 R >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (sig) /Rect [10 300 150 340] /F 4 /P 5 0 R >>".into(),
        "<< /Type /Annot /Subtype /Widget /Parent 12 0 R /Rect [10 100 150 120] /NM (paired) /F 4 /P 3 0 R >>".into(),
    ];
    for i in 0..links {
        let n = 22 + i;
        objects[2] = objects[2].replacen("/Annots [", &format!("/Annots [{n} 0 R "), 1);
        objects.push(format!(
            "<< /Type /Annot /Subtype /Link {} /NM (link-{i}) /A << /S /URI /URI (https://example.com) >> >>",
            rect(10, 10)
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    mini_pdf(&objects)
}

fn result_of(reply: Value) -> Value {
    match reply.get("result") {
        Some(result) => result.clone(),
        None => reply,
    }
}

/// What every case shares: two engines, the file, and what the file holds.
struct Ctx {
    one: Engine,
    two: Engine,
    file: Vec<u8>,
    artwork: Vec<u8>,
    /// Every annotation the file came with, widgets included.
    file_annotations: Vec<Value>,
    annotation_bundle: (Value, Vec<Vec<u8>>),
    form_bundle: (Value, Vec<Vec<u8>>),
}

fn ctx() -> Ctx {
    let one = Engine::default();
    let two = Engine::default();
    let file = tricky_file(0);
    let artwork = std::fs::read(
        test_support::workspace_root()
            .join("packages/engine/main/test/fixtures/signature_artwork.pdf"),
    )
    .expect("the artwork");
    let mut ctx = Ctx {
        one,
        two,
        file,
        artwork,
        file_annotations: Vec::new(),
        annotation_bundle: (Value::Null, Vec::new()),
        form_bundle: (Value::Null, Vec::new()),
    };
    let mut listing = ctx.open_two();
    for page in [3, 4, 5] {
        ctx.file_annotations.extend(listing.list(&p(page)));
    }
    let widgets =
        result_of(listing.call(json!({ "kind": "forms.list" })).unwrap())["widgets"].clone();
    ctx.file_annotations.extend(widgets.as_array().unwrap().iter().cloned());
    ctx.annotation_bundle = listing.export(None);
    let (forms, payloads) = listing
        .raw(
            json!({ "kind": "forms.export", "selection": { "fields": [fqn("name")] } }),
            Vec::new(),
        )
        .expect("forms.export");
    ctx.form_bundle = (result_of(forms)["bundle"].clone(), payloads);
    listing.close();
    probe::reset();
    ctx
}

impl Ctx {
    fn options() -> OpenOptions {
        OpenOptions {
            sync: Some(SyncOrder::Client),
            user_id: Some("user".into()),
            display_name: Some("user".into()),
            scope: Some(vec!["*".into()]),
            prefix: None,
        }
    }

    fn open_on(&self, engine: &Engine) -> Doc {
        engine
            .open("sync-keys-as-opened", Source::Bytes(&self.file), &Self::options())
            .expect("open")
    }

    fn open_one(&self) -> Doc {
        self.open_on(&self.one)
    }

    fn open_two(&self) -> Doc {
        self.open_on(&self.two)
    }

    fn annotation_of(&self, page: u64, test: impl Fn(&Value) -> bool) -> Value {
        self.file_annotations
            .iter()
            .find(|a| a["ref"]["page"]["objectNumber"] == page && test(a))
            .unwrap_or_else(|| panic!("the file lacks an annotation a case names"))["ref"]
            .clone()
    }

    fn named(&self, page: u64, nm: &str, contents: Option<&str>) -> Value {
        self.annotation_of(page, |a| a["nm"] == nm && contents.is_none_or(|c| a["contents"] == c))
    }

    fn widget_of(&self, page: u64) -> Value {
        self.annotation_of(page, |a| a["subtype"] == "widget")
    }

    /// The records `write` sends, written on another copy of the file.
    fn records_of(
        &self,
        write: impl Fn(&Ctx, &mut Doc) -> Result<Value, EngineError>,
    ) -> SyncChange {
        let mut source = self.open_two();
        let changes = source.listen();
        write(self, &mut source).expect("the write");
        source.close();
        let changes = changes.borrow();
        assert_eq!(changes.len(), 1);
        changes[0].clone()
    }

    /// Records that delete the first twin, written on another copy.
    fn delete_twin(&self) -> SyncChange {
        self.records_of(|ctx, doc| doc.delete(&ctx.named(3, "twin", Some("twin a"))))
    }

    /// The key of each annotation the file came with, as `doc` names it now.
    fn file_keys(&self, doc: &mut Doc) -> Vec<(String, Option<String>)> {
        self.file_annotations
            .iter()
            .map(|a| {
                let key = doc.key_of(&a["ref"]).expect("keyOf");
                (ref_text(&a["ref"]), key.as_ref().map(encode_sync_key))
            })
            .collect()
    }
}

type Write = fn(&Ctx, &mut Doc) -> Result<Value, EngineError>;

enum Writes {
    Cases(Vec<Write>),
    /// A kind the local engine never sends: it must read the pages it
    /// needs, every page unless `pages` names them.
    NeverSent {
        why: &'static str,
        request: Value,
        pages: Option<Vec<u32>>,
    },
}

fn call(doc: &mut Doc, request: Value) -> Result<Value, EngineError> {
    doc.call(request).map(result_of)
}

/// One or more writes for every write kind of the wire.
fn writes() -> Vec<(&'static str, Writes)> {
    use Writes::*;
    vec![
        (
            "signatures.complete",
            Cases(vec![|_, doc| {
                let prepared = call(
                    doc,
                    json!({ "kind": "signatures.prepare", "input": { "field": fqn("sig") } }),
                )?;
                doc.raw(
                json!({ "kind": "signatures.complete", "input": { "signingId": prepared["signingId"],
                    "expectedVersion": prepared["expectedVersion"] } }),
                vec![FAKE_CMS.to_vec()],
            )
            .map(|(reply, _)| result_of(reply))
            }]),
        ),
        (
            "signatures.addValidationInfo",
            Cases(vec![|_, doc| {
                doc.raw(
                    json!({ "kind": "signatures.addValidationInfo", "crls": [{ "payload": 0 }] }),
                    vec![NEW_LIST.to_vec()],
                )
                .map(|(reply, _)| result_of(reply))
            }]),
        ),
        (
            "metadata.update",
            Cases(vec![|_, doc| {
                call(doc, json!({ "kind": "metadata.update", "patch": { "title": "changed" } }))
            }]),
        ),
        (
            "metadata.updateCustom",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "metadata.updateCustom", "patch": { "Probe": "changed" } }),
                )
            }]),
        ),
        (
            "annotations.create",
            Cases(vec![
                |_, doc| {
                    doc.create(
                        &p(4),
                        json!({ "subtype": "text", "rect": boxed(200.0, 10.0), "nm": "one more" }),
                    )
                },
                |_, doc| {
                    doc.create(&p(3), json!({ "subtype": "square", "rect": boxed(200.0, 200.0) }))
                },
            ]),
        ),
        (
            "annotations.update",
            Cases(vec![
                |ctx, doc| {
                    doc.update(&ctx.named(3, "twin", Some("twin a")), json!({ "nm": "renamed" }))
                },
                |ctx, doc| {
                    doc.update(&ctx.named(3, "only", None), json!({ "contents": "changed" }))
                },
            ]),
        ),
        (
            "document.apply",
            Cases(vec![
                |ctx, doc| {
                    doc.apply(json!({ "ops": [{ "type": "annotations.delete", "ref": ctx.named(3, "twin", Some("twin a")) }] }))
                },
                |ctx, doc| {
                    doc.apply(json!({ "ops": [
                { "type": "annotations.update", "ref": ctx.named(3, "twin", Some("twin b")), "patch": { "nm": "b" } },
                { "type": "annotations.delete", "ref": ctx.named(5, "third", Some("third")) },
            ] }))
                },
                |ctx, doc| {
                    doc.apply(json!({ "ops": [{ "type": "annotations.copy", "refs": [ctx.named(3, "twin", Some("twin a"))], "page": p(4) }] }))
                },
                |ctx, doc| {
                    doc.apply(json!({ "ops": [{ "type": "forms.deleteWidget", "widget": ctx.widget_of(3) }] }))
                },
                |_, doc| doc.apply(json!({ "ops": [{ "type": "pages.delete", "pages": [p(3)] }] })),
                |ctx, doc| {
                    let deleted = doc.delete(&ctx.named(3, "twin", Some("twin a")))?;
                    doc.undo(deleted["meta"]["opId"].as_str().expect("an op id"))
                },
            ]),
        ),
        (
            "document.applyChanges",
            NeverSent {
                why: "a server runs it, for the changes of its editing sessions",
                request: json!({ "kind": "document.applyChanges", "effect": "write", "changes": [] }),
                pages: None,
            },
        ),
        (
            "annotations.delete",
            Cases(vec![
                |ctx, doc| doc.delete(&ctx.named(3, "twin", Some("twin a"))),
                |ctx, doc| doc.delete(&ctx.named(3, "only", None)),
                |ctx, doc| doc.delete(&ctx.named(5, "third", Some("third"))),
            ]),
        ),
        (
            "annotations.flatten",
            Cases(vec![|ctx, doc| {
                call(
                    doc,
                    json!({ "kind": "annotations.flatten", "page": p(3), "refs": [ctx.named(3, "twin", Some("twin a"))], "usage": "display" }),
                )
            }]),
        ),
        (
            "annotations.import",
            Cases(vec![|ctx, doc| doc.import(ctx.annotation_bundle.clone(), "restore")]),
        ),
        (
            "sync.answer",
            NeverSent {
                why: "the worker takes server answers before the public open option is available",
                request: json!({
                    "kind": "sync.answer",
                    "effect": "write",
                    "answer": {
                        "records": [{ "key": { "kind": "named", "page": p(3), "name": "only" }, "data": null }],
                        "none": [{ "kind": "named", "page": p(4), "name": "twin" }],
                    },
                }),
                pages: Some(vec![4, 3]),
            },
        ),
        (
            "sync.apply",
            Cases(vec![|ctx, doc| {
                let change = ctx.delete_twin();
                doc.apply_change(&change).map(|result| json!({ "applied": result.applied.len() }))
            }]),
        ),
        (
            "annotations.reorder",
            Cases(vec![|ctx, doc| {
                call(
                    doc,
                    json!({ "kind": "annotations.reorder", "page": p(3), "refs": [ctx.named(3, "twin", Some("twin b"))], "position": "start" }),
                )
            }]),
        ),
        (
            "forms.setValue",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.setValue", "ref": fqn("name"), "value": { "value": "changed" } }),
                )
            }]),
        ),
        (
            "forms.reset",
            Cases(vec![|_, doc| {
                call(doc, json!({ "kind": "forms.reset", "refs": [fqn("name")] }))
            }]),
        ),
        (
            "forms.import",
            Cases(vec![|ctx, doc| {
                let (bundle, payloads) = ctx.form_bundle.clone();
                doc.raw(json!({ "kind": "forms.import", "bundle": bundle, "attribution": "restore", "values": true, "mayScript": true }), payloads)
                .map(|(reply, _)| result_of(reply))
            }]),
        ),
        (
            "forms.importValues",
            Cases(vec![|ctx, doc| {
                let (bundle, payloads) = ctx.form_bundle.clone();
                doc.raw(json!({ "kind": "forms.importValues", "bundle": bundle, "attribution": "restore" }), payloads)
                .map(|(reply, _)| result_of(reply))
            }]),
        ),
        ("forms.repair", Cases(vec![|_, doc| call(doc, json!({ "kind": "forms.repair" }))])),
        (
            "forms.createField",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.createField", "draft": { "kind": "text", "name": "probe",
                "widgets": [{ "page": p(4), "rect": boxed(200.0, 200.0) }] } }),
                )
            }]),
        ),
        (
            "forms.updateField",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.updateField", "ref": fqn("name"), "patch": { "required": true } }),
                )
            }]),
        ),
        (
            "forms.setSignatureAppearance",
            Cases(vec![|ctx, doc| {
                doc.raw(json!({ "kind": "forms.setSignatureAppearance", "ref": fqn("sig"), "pdf": { "payload": 0 } }), vec![ctx.artwork.clone()])
                .map(|(reply, _)| result_of(reply))
            }]),
        ),
        (
            "forms.deleteField",
            Cases(vec![|_, doc| {
                call(doc, json!({ "kind": "forms.deleteField", "ref": fqn("name") }))
            }]),
        ),
        (
            "forms.addWidget",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.addWidget", "ref": fqn("name"), "placement": { "page": p(4), "rect": boxed(200.0, 300.0) } }),
                )
            }]),
        ),
        (
            "forms.detachWidget",
            Cases(vec![|_, doc| {
                let added = call(
                    doc,
                    json!({ "kind": "forms.addWidget", "ref": fqn("name"), "placement": { "page": p(4), "rect": boxed(200.0, 300.0) } }),
                )?;
                let widgets = added["field"]["widgets"].as_array().expect("widgets");
                let widget = widgets.last().expect("a widget")["ref"].clone();
                call(
                    doc,
                    json!({ "kind": "forms.detachWidget", "ref": fqn("name"), "widget": widget }),
                )
            }]),
        ),
        (
            "forms.deleteWidget",
            Cases(vec![|ctx, doc| {
                call(doc, json!({ "kind": "forms.deleteWidget", "widget": ctx.widget_of(3) }))
            }]),
        ),
        (
            "forms.reorderCalculations",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.reorderCalculations", "fields": [fqn("name")], "position": "start" }),
                )
            }]),
        ),
        (
            "forms.reorderWidgets",
            Cases(vec![|ctx, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.reorderWidgets", "page": p(3), "widgets": [ctx.widget_of(3)], "position": "start" }),
                )
            }]),
        ),
        (
            "forms.updateWidget",
            Cases(vec![|ctx, doc| {
                call(
                    doc,
                    json!({ "kind": "forms.updateWidget", "widget": ctx.widget_of(3), "patch": { "rect": boxed(10.0, 220.0) } }),
                )
            }]),
        ),
        (
            "pages.setName",
            Cases(vec![|_, doc| {
                call(doc, json!({ "kind": "pages.setName", "name": "probe", "page": p(3) }))
            }]),
        ),
        (
            "pages.removeName",
            Cases(vec![|_, doc| {
                call(doc, json!({ "kind": "pages.setName", "name": "probe", "page": p(3) }))?;
                call(doc, json!({ "kind": "pages.removeName", "name": "probe" }))
            }]),
        ),
        (
            "pages.flatten",
            Cases(vec![|_, doc| {
                call(doc, json!({ "kind": "pages.flatten", "pages": [p(3)], "usage": "display" }))
            }]),
        ),
        (
            "redaction.apply",
            Cases(vec![|ctx, doc| {
                let redaction = ctx.annotation_of(5, |a| a["subtype"] == "redact");
                call(
                    doc,
                    json!({ "kind": "redaction.apply", "scope": { "annotations": [redaction] } }),
                )
            }]),
        ),
        (
            "measure.setScale",
            NeverSent {
                why: "the local engine sets a page's scale as a change op",
                request: json!({ "kind": "measure.setScale", "effect": "write", "page": p(3) }),
                pages: None,
            },
        ),
        (
            "pieceInfo.update",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "pieceInfo.update", "application": "EMBD_Probe", "patch": { "name": "piece" } }),
                )
            }]),
        ),
        (
            "pieceInfo.delete",
            Cases(vec![|_, doc| {
                call(
                    doc,
                    json!({ "kind": "pieceInfo.update", "application": "EMBD_Probe", "patch": { "name": "piece" } }),
                )?;
                call(doc, json!({ "kind": "pieceInfo.delete", "application": "EMBD_Probe" }))
            }]),
        ),
    ]
}

/// The kinds whose cases are not undone, and why: `UndoUnavailable`'s
/// reason, or an undo that writes nothing.
fn not_undone(kind: &str) -> &'static str {
    match kind {
        "signatures.complete"
        | "signatures.addValidationInfo"
        | "annotations.flatten"
        | "sync.apply"
        | "forms.repair"
        | "pages.setName"
        | "pages.removeName"
        | "pages.flatten"
        | "redaction.apply"
        | "pieceInfo.update"
        | "pieceInfo.delete" => "expired",
        "forms.import" | "forms.importValues" | "forms.reorderCalculations" => "writes nothing",
        _ => "undone",
    }
}

/// Undo the last job of `kind` the engine got, then redo it; or why it
/// isn't undone.
fn undo_and_redo(doc: &mut Doc, kind: &str) -> String {
    let asked = probe::asked();
    let op_id = asked
        .iter()
        .rev()
        .find(|(asked, _)| asked == kind)
        .and_then(|(_, op_id)| op_id.clone())
        .unwrap_or_else(|| panic!("no {kind} job with an opId was sent"));
    let undo = match doc.undo(&op_id) {
        Ok(undo) => undo,
        Err(error) if error.code == EngineErrorCode::UndoUnavailable => {
            return error
                .details
                .as_ref()
                .and_then(|d| d["reason"].as_str())
                .unwrap_or("?")
                .to_owned();
        }
        Err(error) => panic!("{kind}: the undo failed: {error:?}"),
    };
    let items = undo["items"].as_array().expect("items");
    if items.iter().all(|item| item["type"] == "skipped") {
        return "writes nothing".into();
    }
    doc.undo(undo["meta"]["opId"].as_str().expect("the undo's op id")).expect("the redo");
    "undone".into()
}

#[test]
fn every_write_kind_of_the_protocol_has_its_writes_here() {
    let mut listed: Vec<&str> = writes().iter().map(|(kind, _)| *kind).collect();
    listed.sort();
    let mut protocol: Vec<&str> = WireKind::ALL
        .iter()
        .map(|(kind, _)| *kind)
        .filter(|kind| {
            matches!(
                RequestEffect::of(kind),
                Some(RequestEffect::Write | RequestEffect::ContentWrite)
            )
        })
        .collect();
    protocol.sort();
    assert_eq!(listed, protocol);
}

#[test]
fn the_file_shows_a_wrong_read_its_names_give_these_keys() {
    let ctx = ctx();
    let mut doc = ctx.open_two();
    let mut kind_of = |reference: Value| -> Value {
        doc.key_of(&reference)
            .unwrap()
            .map(|key| key.to_value()["kind"].clone())
            .unwrap_or(Value::Null)
    };
    assert_eq!(kind_of(ctx.named(3, "twin", Some("twin a"))), "base");
    assert_eq!(kind_of(ctx.named(3, "twin", Some("twin b"))), "base");
    assert_eq!(kind_of(ctx.named(3, "only", None)), "named");
    assert_eq!(kind_of(ctx.widget_of(3)), Value::Null);
    assert_eq!(
        kind_of(ctx.annotation_of(3, |a| a["subtype"] == "square" && a["nm"] == "paired")),
        "base"
    );
    assert_eq!(kind_of(ctx.named(4, "twin", None)), "named");
    assert_eq!(kind_of(ctx.named(5, "third", Some("third"))), "base");
    // One annotation is no object of its own: its ref is its place in the file.
    assert!(ctx.file_annotations.iter().any(|a| a["ref"]["kind"] == "baseIndex"));
}

#[test]
fn a_kind_never_sent_locally_reads_the_pages_it_needs() {
    // ts: packages/engine/main/test/sync-keys-as-opened.test.ts:430
    for (kind, writes) in writes() {
        if let Writes::NeverSent { why, request, pages } = writes {
            assert_eq!(
                probe::pages_written_by(&request),
                pages,
                "{kind} reads the pages it needs ({why})"
            );
        }
    }
}

#[test]
fn the_files_keys_after_each_write_are_the_keys_as_opened() {
    let ctx = ctx();
    let mut failures = Vec::new();
    for (kind, writes) in writes() {
        let Writes::Cases(cases) = writes else { continue };
        for (index, write) in cases.into_iter().enumerate() {
            let mut quiet = ctx.open_two();
            let mut written = ctx.open_one();
            probe::reset();
            if let Err(error) = write(&ctx, &mut written) {
                failures.push(format!("{kind} ({}): the write failed: {error:?}", index + 1));
                continue;
            }
            let sent: Vec<String> = probe::asked().into_iter().map(|(kind, _)| kind).collect();
            if !sent.iter().any(|sent| sent == kind) {
                failures.push(format!(
                    "{kind} ({}): never asked which pages it writes: {sent:?}",
                    index + 1
                ));
            }
            let (after, opened) = (ctx.file_keys(&mut written), ctx.file_keys(&mut quiet));
            if after != opened {
                failures.push(format!("{kind} ({}): keys {after:?} != {opened:?}", index + 1));
            }
            written.close();
            quiet.close();
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn each_writes_undo_and_redo_read_no_page_and_leave_the_keys_as_opened() {
    let ctx = ctx();
    let mut quiet = ctx.open_two();
    let as_opened = ctx.file_keys(&mut quiet);
    quiet.close();
    let mut failures = Vec::new();
    for (kind, writes) in writes() {
        let Writes::Cases(cases) = writes else { continue };
        for (index, write) in cases.into_iter().enumerate() {
            let mut written = ctx.open_one();
            probe::reset();
            if let Err(error) = write(&ctx, &mut written) {
                failures.push(format!("{kind} ({}): the write failed: {error:?}", index + 1));
                continue;
            }
            let reads = probe::key_reads();
            let outcome = undo_and_redo(&mut written, kind);
            if outcome != not_undone(kind) {
                failures.push(format!(
                    "{kind} ({}): {outcome}, not {}",
                    index + 1,
                    not_undone(kind)
                ));
            }
            if probe::key_reads() != reads {
                failures.push(format!("{kind} ({}): the undo or redo read a page", index + 1));
            }
            let keys = ctx.file_keys(&mut written);
            if keys != as_opened {
                failures.push(format!("{kind} ({}): keys {keys:?} != {as_opened:?}", index + 1));
            }
            written.close();
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn named_key(page: u64, name: &str) -> SyncKey {
    SyncKey::from_value(&json!({ "kind": "named", "page": p(page), "name": name })).unwrap()
}

#[test]
fn the_first_call_after_open_on_a_page_nothing_touched_reads_that_page_only() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    probe::reset();
    let reference = ctx.named(4, "only", None);
    let key = doc.key_of(&reference).unwrap().unwrap();
    assert_eq!(key, named_key(4, "only"));
    assert_eq!(doc.ref_of(&key).unwrap(), Some(reference));
    assert_eq!(probe::pages_read(), vec![4]);
}

#[test]
fn after_a_rename_the_key_is_still_the_name_as_opened() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    let reference = ctx.named(3, "only", None);
    doc.update(&reference, json!({ "nm": "renamed" })).unwrap();
    let key = named_key(3, "only");
    assert_eq!(doc.key_of(&reference).unwrap(), Some(key.clone()));
    assert_eq!(doc.ref_of(&key).unwrap(), Some(reference));
    // The other annotation of that name, on its own page, keeps its key.
    assert_eq!(doc.key_of(&ctx.named(4, "only", None)).unwrap(), Some(named_key(4, "only")));
}

#[test]
fn a_deleted_pages_keys_show_nothing_and_show_again_after_the_delete_is_undone() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    let reference = ctx.named(4, "twin", None);
    let key = named_key(4, "twin");
    let deleted = call(&mut doc, json!({ "kind": "document.apply", "change": { "ops": [{ "type": "pages.delete", "pages": [p(4)] }] } }))
        .unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), None);
    assert_eq!(doc.key_of(&reference).unwrap(), Some(key.clone()));
    doc.undo(deleted["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), Some(reference.clone()));
    assert_eq!(doc.key_of(&reference).unwrap(), Some(key));
}

#[test]
fn a_flattened_annotations_key_shows_nothing() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    let reference = ctx.named(4, "only", None);
    let key = named_key(4, "only");
    assert_eq!(doc.ref_of(&key).unwrap(), Some(reference.clone()));
    call(&mut doc, json!({ "kind": "annotations.flatten", "page": p(4), "refs": [reference], "usage": "display" })).unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), None);
    assert_eq!(doc.key_of(&reference).unwrap(), Some(key));
}

#[test]
fn filling_and_undoing_a_field_leave_every_page_unread_and_all_annotation_keys_intact() {
    let ctx = ctx();
    let mut quiet = ctx.open_two();
    let mut doc = ctx.open_one();
    let expected = ctx.file_keys(&mut quiet);
    probe::reset();
    call(
        &mut doc,
        json!({ "kind": "forms.setValue", "ref": fqn("name"), "value": { "value": "first" } }),
    )
    .unwrap();
    let filled = doc
        .apply(json!({ "ops": [{ "type": "forms.setValue", "field": fqn("name"), "value": { "value": "second" } }] }))
        .unwrap();
    doc.undo(filled["meta"]["opId"].as_str().unwrap()).unwrap();
    assert!(doc.snapshot().unwrap().records.is_empty());
    assert_eq!(probe::key_reads(), 0);
    assert_eq!(ctx.file_keys(&mut doc), expected);
}

#[test]
fn a_page_read_stays_read_a_refused_write_leaves_its_reads_and_nothing_reads_them_again() {
    let ctx = ctx();
    let mut quiet = ctx.open_two();
    let as_opened = ctx.file_keys(&mut quiet);
    quiet.close();
    let mut doc = ctx.open_one();
    probe::reset();
    call(&mut doc, json!({ "kind": "forms.updateField", "ref": fqn("no such field"), "patch": { "required": true } }))
        .expect_err("no such field");
    assert_eq!(probe::key_reads(), 3);
    doc.delete(&ctx.named(3, "twin", Some("twin a"))).unwrap();
    assert_eq!(ctx.file_keys(&mut doc), as_opened);
    assert_eq!(probe::key_reads(), 3);
}

#[test]
fn on_a_syncing_document_a_write_whose_kind_leaves_out_a_page_it_changes_fails_naming_the_page_and_reads_none()
 {
    let ctx = ctx();
    let mut quiet = ctx.open_two();
    let as_opened = ctx.file_keys(&mut quiet);
    quiet.close();
    // A layer document: the failed write is taken back.
    let mut doc = ctx
        .one
        .open(
            "sync-keys-as-opened",
            Source::Layer { base: &ctx.file, layer: None },
            &Ctx::options(),
        )
        .expect("open");
    probe::reset();
    // As if the update named no page.
    probe::name_no_pages_once();
    let refused = doc.update(&ctx.named(3, "only", None), json!({ "nm": "renamed" })).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::Unknown, "{refused:?}");
    assert_eq!(refused.details.as_ref().unwrap()["page"], 3);
    assert_eq!(probe::key_reads(), 0);
    assert_eq!(ctx.file_keys(&mut doc), as_opened);
}

#[test]
fn a_lookup_needs_doc_annotate_read() {
    let ctx = ctx();
    let options = OpenOptions {
        scope: Some(vec!["doc.open".into()]),
        user_id: None,
        display_name: None,
        ..Ctx::options()
    };
    let mut doc =
        ctx.one.open("sync-keys-as-opened", Source::Bytes(&ctx.file), &options).expect("open");
    assert!(doc.key_of(&ctx.named(3, "only", None)).is_err());
    assert!(doc.ref_of(&named_key(3, "only")).is_err());
}

fn needs_new_base(error: &EngineError) {
    assert_eq!(error.code, EngineErrorCode::Conflict, "{error:?}");
    assert_eq!(error.details.as_ref().unwrap()["reason"], "needs-new-base", "{error:?}");
}

/// Each change to the working copy that needs a new base
/// (`changes`).
fn working_copy_changes() -> Vec<(&'static str, Write)> {
    vec![
        ("delete", |_, doc| {
            doc.apply(json!({ "ops": [{ "type": "pages.delete", "pages": [p(4)] }] }))
        }),
        ("insert", |_, doc| {
            doc.apply(json!({ "ops": [{ "type": "pages.insertBlank", "spec": { "size": { "width": 200, "height": 200 } } }] }))
        }),
        ("rotate", |_, doc| {
            doc.apply(
                json!({ "ops": [{ "type": "pages.rotate", "pages": [p(4)], "rotation": 90 }] }),
            )
        }),
        ("reorder", |_, doc| {
            doc.apply(json!({ "ops": [{ "type": "pages.reorder", "pages": [p(4)], "position": "start" }] }))
        }),
        ("flatten annotation", |ctx, doc| {
            call(
                doc,
                json!({ "kind": "annotations.flatten", "page": p(4), "refs": [ctx.named(4, "only", None)], "usage": "display" }),
            )
        }),
        ("flatten page", |_, doc| {
            call(doc, json!({ "kind": "pages.flatten", "pages": [p(4)], "usage": "display" }))
        }),
        ("redact", |ctx, doc| {
            let redaction = ctx.annotation_of(5, |a| a["subtype"] == "redact");
            call(doc, json!({ "kind": "redaction.apply", "scope": { "annotations": [redaction] } }))
        }),
    ]
}

/// A copy of the file opened in server order.
fn open_server(ctx: &Ctx) -> Doc {
    let options = OpenOptions { sync: Some(SyncOrder::Server), ..Ctx::options() };
    ctx.one.open("server-order", Source::Bytes(&ctx.file), &options).expect("open")
}

#[test]
fn each_change_rolls_back_with_pending_server_edits_then_succeeds_after_settlement() {
    // ts: packages/engine/main/test/sync-keys-as-opened.test.ts:611
    let ctx = ctx();
    for (name, write) in working_copy_changes() {
        let mut doc = open_server(&ctx);
        doc.update(&ctx.named(3, "only", None), json!({ "contents": "pending" })).unwrap();
        let pending = doc.pending().unwrap();
        assert_eq!(pending.len(), 1, "{name}");
        let before = doc.call(json!({ "kind": "pages.list" })).unwrap();
        let page = doc.list(&p(4));
        let third = doc.list(&p(5));
        call(&mut doc, json!({ "kind": "redaction.apply", "scope": { "pages": [p(4)] } }))
            .unwrap_or_else(|error| panic!("{name}: applying no redactions: {error:?}"));
        let refused = write(&ctx, &mut doc).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::Conflict, "{name}: {refused:?}");
        assert_eq!(
            refused.details.as_ref().unwrap(),
            &json!({ "reason": "pending-submissions" }),
            "{name}"
        );
        assert_eq!(doc.call(json!({ "kind": "pages.list" })).unwrap(), before, "{name}");
        assert_eq!(doc.list(&p(4)), page, "{name}");
        assert_eq!(doc.list(&p(5)), third, "{name}");
        assert_eq!(doc.pending().unwrap(), pending, "{name}");
        // Upstream refuses the edit (`refuse(pending[0]!)`). Putting back a
        // refused edit of an annotation the file came with reads the file's
        // own state (`SessionView::file_record`), which answers
        // NotImplemented until refusal restore lands. CU-C4c switches this
        // to `refuse(&pending[0])`, as upstream, once `file_record` exists;
        // until then the server confirms the edit, which settles it all the
        // same.
        let mut confirmed = refuse(&pending[0]);
        confirmed.records = pending[0].change.records.clone();
        confirmed.none.clear();
        doc.answer(&confirmed).unwrap();
        write(&ctx, &mut doc).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        needs_new_base(&doc.snapshot().unwrap_err());
        assert!(doc.pending().unwrap().is_empty(), "{name}");
    }
}

/// Signing puts the document on new bytes, as the changes above do
/// (`handleSignaturesPrepare`'s `assertNoPending`). Not an upstream case.
#[test]
fn signing_refuses_with_pending_server_edits_then_succeeds_after_settlement() {
    let ctx = ctx();
    let mut doc = open_server(&ctx);
    doc.update(&ctx.named(3, "only", None), json!({ "contents": "pending" })).unwrap();
    let pending = doc.pending().unwrap();
    let prepare = json!({ "kind": "signatures.prepare", "input": { "field": fqn("sig") } });
    let refused = call(&mut doc, prepare.clone()).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::Conflict, "{refused:?}");
    assert_eq!(refused.details.as_ref().unwrap(), &json!({ "reason": "pending-submissions" }));
    assert_eq!(doc.pending().unwrap(), pending);
    let mut confirmed = refuse(&pending[0]);
    confirmed.records = pending[0].change.records.clone();
    confirmed.none.clear();
    doc.answer(&confirmed).unwrap();
    let prepared = call(&mut doc, prepare).unwrap();
    doc.raw(
        json!({ "kind": "signatures.complete", "input": { "signingId": prepared["signingId"],
            "expectedVersion": prepared["expectedVersion"] } }),
        vec![FAKE_CMS.to_vec()],
    )
    .unwrap();
    assert!(doc.pending().unwrap().is_empty());
}

#[test]
fn a_server_batch_cannot_hide_edits_behind_a_page_change_in_either_order() {
    // ts: packages/engine/main/test/sync-keys-as-opened.test.ts:645
    let ctx = ctx();
    let mut doc = open_server(&ctx);
    let rotate = json!({ "type": "pages.rotate", "pages": [p(4)], "rotation": 90 });
    let edit = json!({
        "type": "annotations.update",
        "ref": ctx.named(3, "only", None),
        "patch": { "contents": "lost" },
    });
    let before = doc.list(&p(3));
    let layout = doc.call(json!({ "kind": "pages.list" })).unwrap();
    for ops in [[rotate.clone(), edit.clone()], [edit.clone(), rotate.clone()]] {
        let refused = doc.apply(json!({ "ops": ops })).unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::Conflict, "{refused:?}");
        assert_eq!(refused.details.as_ref().unwrap(), &json!({ "reason": "mixed-base-change" }));
        assert_eq!(doc.call(json!({ "kind": "pages.list" })).unwrap(), layout);
        assert_eq!(doc.list(&p(3)), before);
    }
    doc.apply(json!({ "ops": [] })).unwrap();
    assert!(doc.pending().unwrap().is_empty());
    assert!(doc.snapshot().unwrap().records.is_empty());
}

#[test]
fn each_change_to_the_working_copy_pauses_exchange_while_editing_and_key_lookup_continue() {
    let ctx = ctx();
    for (name, write) in working_copy_changes() {
        let change = ctx.records_of(|ctx, doc| {
            doc.apply(json!({ "ops": [
                { "type": "annotations.update", "ref": ctx.named(3, "only", None), "patch": { "contents": "late" } },
                { "type": "annotations.delete", "ref": ctx.named(4, "only", None) },
                { "type": "annotations.update", "ref": ctx.named(4, "twin", None), "patch": { "contents": "later" } },
            ] }))
        });
        let mut doc = ctx.open_one();
        let sent = doc.listen();
        let events_before = doc.events.borrow().len();
        let wrote = write(&ctx, &mut doc).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        assert!(doc.events.borrow().len() > events_before, "{name}: no event: {wrote}");
        let before = doc.list(&p(3));
        needs_new_base(&doc.apply_change(&change).unwrap_err());
        assert_eq!(doc.list(&p(3)), before, "{name}");
        needs_new_base(&doc.snapshot().unwrap_err());
        let reference = ctx.named(3, "only", None);
        doc.update(&reference, json!({ "contents": "local" })).unwrap();
        assert!(doc.key_of(&reference).unwrap().is_some(), "{name}");
        assert!(sent.borrow().is_empty(), "{name}");
        let bytes = doc.download();
        let reopen = OpenOptions { user_id: None, display_name: None, ..Ctx::options() };
        let mut reopened =
            ctx.two.open("new-base", Source::Bytes(&bytes), &reopen).expect("reopen");
        assert!(reopened.snapshot().unwrap().records.is_empty(), "{name}");
        let other = reopened.apply_change(&change).unwrap_err();
        assert_eq!(other.code, EngineErrorCode::Conflict, "{name}");
        assert_eq!(other.details.as_ref().unwrap()["reason"], "other-version", "{name}");
    }
}

#[test]
fn creating_an_annotation_after_rotation_never_decodes_unrelated_link_actions() {
    // Listing the whole page would exceed the action model limit.
    let ctx = ctx();
    let file = tricky_file(520);
    let options = OpenOptions { display_name: None, ..Ctx::options() };
    let mut doc = ctx.one.open("many-links", Source::Bytes(&file), &options).expect("open");
    doc.apply(json!({ "ops": [{ "type": "pages.rotate", "pages": [p(4)], "rotation": 90 }] }))
        .unwrap();
    let made =
        doc.create(&p(3), json!({ "subtype": "square", "rect": boxed(20.0, 200.0) })).unwrap();
    let annotation = &made["annotation"];
    let key = doc.key_of(&annotation["ref"]).unwrap().expect("a key");
    assert_eq!(key, named_key(3, annotation["nm"].as_str().unwrap()));
    assert_eq!(doc.ref_of(&key).unwrap(), Some(annotation["ref"].clone()));
    needs_new_base(&doc.snapshot().unwrap_err());
}

#[test]
fn paused_exchange_keeps_the_keys_of_a_renamed_thread_through_delete_undo_and_redo() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    let sent = doc.listen();
    doc.apply(json!({ "ops": [{ "type": "pages.rotate", "pages": [p(4)], "rotation": 90 }] }))
        .unwrap();
    let note = doc
        .create(&p(3), json!({ "subtype": "text", "rect": boxed(10.0, 10.0), "nm": "given" }))
        .unwrap();
    let note_ref = note["annotation"]["ref"].clone();
    let reply = doc
        .create(
            &p(3),
            json!({ "subtype": "text", "rect": boxed(10.0, 10.0), "reply": { "to": note_ref } }),
        )
        .unwrap();
    let reply_ref = reply["annotation"]["ref"].clone();
    let key = doc.key_of(&note_ref).unwrap().expect("a key");
    let child = doc.key_of(&reply_ref).unwrap().expect("a key");
    assert_ne!(key.to_value()["name"], "given");
    doc.update(&note_ref, json!({ "nm": "new" })).unwrap();
    assert_eq!(doc.key_of(&note_ref).unwrap(), Some(key.clone()));
    let removed = doc.delete(&note_ref).unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), None);
    assert_eq!(doc.ref_of(&child).unwrap(), None);
    assert_eq!(doc.key_of(&reply_ref).unwrap(), Some(child.clone()));
    let undone = doc.undo(removed["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), Some(note_ref));
    assert_eq!(doc.ref_of(&child).unwrap(), Some(reply_ref));
    doc.undo(undone["meta"]["opId"].as_str().unwrap()).unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), None);
    assert_eq!(doc.ref_of(&child).unwrap(), None);
    needs_new_base(&doc.snapshot().unwrap_err());
    assert!(sent.borrow().is_empty());
}

#[test]
fn applying_no_redactions_keeps_the_current_base() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    let saved = doc.snapshot().unwrap();
    call(&mut doc, json!({ "kind": "redaction.apply", "scope": { "pages": [p(4)] } })).unwrap();
    assert_eq!(doc.snapshot().unwrap(), saved);
}

#[test]
fn undo_cannot_resume_the_old_exchange() {
    let ctx = ctx();
    let mut doc = ctx.open_one();
    let deleted =
        doc.apply(json!({ "ops": [{ "type": "pages.delete", "pages": [p(4)] }] })).unwrap();
    doc.undo(deleted["meta"]["opId"].as_str().unwrap()).unwrap();
    needs_new_base(&doc.snapshot().unwrap_err());
}

#[test]
fn reading_keys_needs_no_download_permission_but_exporting_records_does() {
    let ctx = ctx();
    let options = OpenOptions {
        scope: Some(vec!["doc.open".into(), "doc.annotate.read".into()]),
        user_id: None,
        display_name: None,
        ..Ctx::options()
    };
    let mut doc = ctx.one.open("read-only", Source::Bytes(&ctx.file), &options).expect("open");
    assert!(doc.key_of(&ctx.named(3, "only", None)).unwrap().is_some());
    assert!(doc.snapshot().is_err());
    assert!(doc.try_listen().is_err());
}

/// Review focus 5, sync off: on a document opened without sync, no write
/// kind asks which pages it writes or reads a page's keys, so the sync
/// costs it nothing.
#[test]
fn on_a_document_without_sync_no_write_kind_reads_a_key() {
    let ctx = ctx();
    let options = OpenOptions { sync: None, ..Ctx::options() };
    let mut failures = Vec::new();
    for (kind, writes) in writes() {
        let Writes::Cases(cases) = writes else { continue };
        if kind == "sync.apply" {
            continue;
        }
        for (index, write) in cases.into_iter().enumerate() {
            let mut doc =
                ctx.one.open("sync-off", Source::Bytes(&ctx.file), &options).expect("open");
            probe::reset();
            if let Err(error) = write(&ctx, &mut doc) {
                failures.push(format!("{kind} ({}): the write failed: {error:?}", index + 1));
                continue;
            }
            if !probe::asked().is_empty() || probe::key_reads() != 0 {
                failures.push(format!(
                    "{kind} ({}): asked {:?}, read {}",
                    index + 1,
                    probe::asked(),
                    probe::key_reads()
                ));
            }
            doc.close();
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
