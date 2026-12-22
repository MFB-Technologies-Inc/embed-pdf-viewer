//! Annotation sync on this engine, timed (`packages/engine/main/test/sync-bench.test.ts`).
//!
//! Run with `EPDF_SYNC_BENCH=1 cargo test --release -p epdf-engine --test sync_bench -- --nocapture`.
//! `EPDF_SYNC_CASE` selects one fixture or `trace`; `EPDF_SYNC_ROUNDS`
//! sets the rounds (5). Times are milliseconds after one warmup round; each
//! result is one JSON line. `scans` counts the raw annotation reads
//! (`EPDFPage_GetAnnotRaw`), where upstream counts
//! `RawAnnotationReader.listOne`. Upstream's heap figures have no
//! counterpart here and are left out.
//!
//! `EPDF_SYNC_BENCH_MODES=off` runs the `off` mode alone: the one the base
//! engine, which has no sync, can run, for the sync-off comparison.
//!
//! The limits case runs with `EPDF_SYNC_BENCH_LIMITS=1`, as upstream's does.

mod common;

use std::collections::BTreeMap;
use std::time::Instant;

use common::sync_network::*;
use epdf_engine::error::EngineErrorCode;
use pdfium::call_count::{self, Call};
use serde_json::{Value, json};

fn fixture(pages: usize, per: usize, squares: bool) -> Vec<u8> {
    let mut objects: BTreeMap<usize, String> = BTreeMap::new();
    objects.insert(
        1,
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] /DA (/Helv 12 Tf 0 g) >> >>"
            .into(),
    );
    objects.insert(3, "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [20 620 200 650] /P 4 0 R /V () >>".into());
    let mut kids = Vec::new();
    let mut next = 4;
    for i in 0..pages {
        let index = next;
        next += 1;
        kids.push(format!("{index} 0 R"));
        let mut annots: Vec<String> = if i == 0 { vec!["3 0 R".into()] } else { Vec::new() };
        for _ in 0..per {
            let n = next;
            next += 1;
            annots.push(format!("{n} 0 R"));
            let kind = if squares {
                "/Subtype /Square"
            } else {
                "/Subtype /Link /A << /S /URI /URI (https://example.com) >>"
            };
            objects
                .insert(n, format!("<< /Type /Annot {kind} /Rect [10 10 20 20] /NM (item-{n}) >>"));
        }
        objects.insert(
            index,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Annots [{}] >>",
                annots.join(" ")
            ),
        );
    }
    objects.insert(2, format!("<< /Type /Pages /Count {pages} /Kids [{}] >>", kids.join(" ")));
    let ordered: Vec<&str> = objects.values().map(String::as_str).collect();
    assert_eq!(ordered.len(), objects.keys().last().copied().unwrap_or(0));
    mini_pdf(&ordered)
}

const FIXTURES: [(&str, usize, usize); 6] = [
    ("heavy", 1, 0),
    ("links", 2000, 25),
    ("small", 100, 10),
    ("empty", 5000, 0),
    ("files", 1, 0),
    ("paused", 2, 1500),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Enabled,
    Listener,
    Off,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Enabled => "enabled",
            Mode::Listener => "listener",
            Mode::Off => "off",
        }
    }
}

fn open(engine: &Engine, bytes: &[u8], mode: Mode) -> Doc {
    let options = OpenOptions {
        sync: (mode != Mode::Off).then_some(SyncOrder::Client),
        user_id: Some("bench".into()),
        display_name: Some("bench".into()),
        scope: Some(vec!["*".into()]),
        prefix: None,
    };
    engine.open("bench", Source::Bytes(bytes), &options).expect("open")
}

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 4 })
}

fn rect() -> Value {
    json!({ "x": 50, "y": 50, "width": 20, "height": 20 })
}

#[derive(Default)]
struct Timer {
    ms: BTreeMap<String, f64>,
    scans: BTreeMap<String, u64>,
}

impl Timer {
    fn time<T>(&mut self, name: &str, f: impl FnOnce() -> T) -> T {
        let before = call_count::get(Call::GetAnnotRaw);
        let start = Instant::now();
        let answer = f();
        self.ms.insert(name.into(), start.elapsed().as_secs_f64() * 1000.0);
        self.scans.insert(name.into(), call_count::get(Call::GetAnnotRaw) - before);
        answer
    }
}

fn png() -> Vec<u8> {
    make_png(8, 4, [255, 255, 255, 255])
}

fn run(engine: &Engine, bytes: &[u8], label: &str, mode: Mode) -> Value {
    let listener = mode == Mode::Listener;
    let heavy = label == "heavy";
    let mut t = Timer::default();
    let page = page();
    let mut doc = t.time("open", || open(engine, bytes, mode));
    if listener {
        doc.listen();
    }
    if label == "paused" {
        let other = doc.call(json!({ "kind": "pages.list" })).unwrap()["pages"][1]["ref"].clone();
        doc.apply(json!({ "ops": [{ "type": "pages.rotate", "pages": [other], "rotation": 90 }] }))
            .unwrap();
        t.time("afterRotation", || {
            for _ in 0..20 {
                doc.create(&page, json!({ "subtype": "square", "rect": rect() })).unwrap();
            }
        });
        // Upstream counts `listOne` decodes, none here; a create reads its
        // own annotation back raw, twice, and none of the page's 1,500
        // squares.
        assert!(t.scans["afterRotation"] <= 40, "{:?}", t.scans);
        doc.close();
        return json!({ "mode": mode.name(), "label": label, "listener": listener, "ms": t.ms, "scans": t.scans });
    }
    t.time("fill", || {
        doc.call(json!({ "kind": "forms.setValue", "ref": { "kind": "fqn", "name": "name" }, "value": { "value": "hello" } }))
            .unwrap()
    });
    let parent = t.time("first", || {
        doc.create(&page, json!({ "subtype": "text", "rect": rect(), "contents": "note" })).unwrap()
    })["annotation"]["ref"]
        .clone();
    let mut last_op = String::new();
    t.time("repeat", || {
        for i in 0..6 {
            let updated = doc.update(&parent, json!({ "contents": format!("note{i}") })).unwrap();
            last_op = updated["meta"]["opId"].as_str().unwrap().to_owned();
        }
    });
    *t.ms.get_mut("repeat").unwrap() /= 6.0;
    t.time("undo", || doc.undo(&last_op).unwrap());
    if heavy {
        t.time("many", || {
            for i in 0..10 {
                let ops: Vec<Value> = (0..25)
                    .map(|j| {
                        json!({ "type": "annotations.create", "page": page,
                            "data": { "subtype": "square", "rect": rect(), "contents": format!("many-{i}-{j}") } })
                    })
                    .collect();
                doc.apply(json!({ "ops": ops })).unwrap();
            }
        });
        let mut link = parent.clone();
        let png = png();
        let file = vec![1u8; 1024 * 64];
        let started = Instant::now();
        let before = call_count::get(Call::GetAnnotRaw);
        t.time("replies", || {
            for _ in 0..20 {
                link = doc
                    .create(
                        &page,
                        json!({ "subtype": "text", "rect": rect(), "reply": { "to": link } }),
                    )
                    .unwrap()["annotation"]["ref"]
                    .clone();
            }
        });
        t.time("resources", || {
            for _ in 0..2 {
                doc.create_with(
                    &page,
                    json!({ "subtype": "file-attachment", "rect": rect(), "file": { "name": "shared.bin" }, "reply": { "to": link } }),
                    &[("file", &file)],
                    None,
                )
                .unwrap();
                doc.create_with(
                    &page,
                    json!({ "subtype": "stamp", "rect": { "x": 50, "y": 50, "width": 160, "height": 80 }, "name": "Approved",
                        "reply": { "to": link } }),
                    &[("appearance", &png)],
                    None,
                )
                .unwrap();
            }
        });
        let removed = t.time("remove", || doc.delete(&parent).unwrap());
        t.time("restore", || doc.undo(removed["meta"]["opId"].as_str().unwrap()).unwrap());
        t.ms.insert("thread".into(), started.elapsed().as_secs_f64() * 1000.0);
        t.scans.insert("thread".into(), call_count::get(Call::GetAnnotRaw) - before);
    }
    if label == "files" {
        t.time("attachments", || {
            for index in 0..8u8 {
                doc.create_with(
                    &page,
                    json!({ "subtype": "file-attachment", "rect": rect(), "file": { "name": format!("example-{index}.bin") } }),
                    &[("file", &vec![index + 1; 256 * 1024])],
                    None,
                )
                .unwrap();
            }
        });
    }
    if mode != Mode::Off {
        let snap = t.time("snapshot", || doc.snapshot().unwrap());
        let expected = if heavy {
            275
        } else if label == "files" {
            9
        } else {
            1
        };
        assert_eq!(snap.records.len(), expected, "{label}");
        let mut peer = open(engine, bytes, mode);
        t.time("apply", || peer.apply_snapshot(&snap).unwrap());
        let restored = peer.snapshot().unwrap();
        assert_eq!(restored.records.len(), snap.records.len());
        assert_eq!(restored.resources, snap.resources);
        if label == "files" {
            assert_eq!(snap.resources.len(), 8);
        }
        peer.close();
    }
    doc.close();
    // A fresh document isolates the first write that must read every page's keys.
    if matches!(label, "links" | "small" | "empty") {
        let mut fresh = open(engine, bytes, mode);
        if listener {
            fresh.listen();
        }
        t.time("rotateFirst", || {
            fresh
                .apply(
                    json!({ "ops": [{ "type": "pages.rotate", "pages": [page], "rotation": 90 }] }),
                )
                .unwrap()
        });
        if mode != Mode::Off {
            let refused = fresh.snapshot().unwrap_err();
            assert_eq!(refused.details.unwrap()["reason"], "needs-new-base");
        }
        fresh.close();
    }
    json!({ "mode": mode.name(), "label": label, "listener": listener, "ms": t.ms, "scans": t.scans })
}

/// Replay on each checkout: fresh ids and times normalized, revision
/// counters, links, annotation data and resource digests kept.
fn trace(engine: &Engine, mode: Mode) {
    let bytes = fixture(1, 0, false);
    let mut a = open(engine, &bytes, mode);
    let mut b = open(engine, &bytes, mode);
    let page = page();
    let sent = if mode == Mode::Listener { Some(a.listen()) } else { None };
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let uuid = regex::Regex::new(r"(?i)[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}").unwrap();
    let date = regex::Regex::new(r"^(D:)?\d{4}-?\d{2}-?\d{2}(T|\d)").unwrap();
    let mut check = |a: &mut Doc, b: &mut Doc, step: &str| {
        let mut devices = Vec::new();
        for doc in [&mut *a, &mut *b] {
            let snapshot = doc.snapshot().unwrap();
            for (id, bytes) in &snapshot.resources {
                assert_eq!(*id, resource_id(bytes));
            }
            let records: Vec<Value> =
                snapshot.records.iter().map(|r| r.as_value().clone()).collect();
            let resources: Vec<&String> = snapshot.resources.keys().collect();
            devices.push(json!({ "records": records, "resources": resources, "annotations": doc.list(&page) }));
        }
        let sent: Vec<Value> = sent
            .as_ref()
            .map(|sent| {
                sent.borrow_mut()
                    .drain(..)
                    .map(|change| {
                        Value::Array(change.records.iter().map(|r| r.as_value().clone()).collect())
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut value =
            json!({ "mode": mode.name(), "step": step, "devices": devices, "sent": sent });
        blank_dates(&mut value, &date);
        let text = value.to_string();
        let text = uuid.replace_all(&text, |found: &regex::Captures| {
            let id = found[0].to_owned();
            let next = format!("id-{}", names.len());
            names.entry(id).or_insert(next).clone()
        });
        println!("{text}");
    };
    let root = a
        .create(&page, json!({ "subtype": "text", "rect": rect(), "contents": "root" }))
        .unwrap()["annotation"]["ref"]
        .clone();
    check(&mut a, &mut b, "create");
    let child = a
        .create(&page, json!({ "subtype": "text", "rect": rect(), "contents": "first", "reply": { "to": root } }))
        .unwrap()["annotation"]["ref"]
        .clone();
    check(&mut a, &mut b, "reply");
    a.create_with(
        &page,
        json!({ "subtype": "file-attachment", "rect": rect(), "file": { "name": "example.bin" }, "reply": { "to": child } }),
        &[("file", &[5, 4, 3])],
        None,
    )
    .unwrap();
    check(&mut a, &mut b, "attach");
    let before = a.snapshot().unwrap();
    b.apply_snapshot(&epdf_engine::sync::types::SyncSnapshot {
        records: before.records[1..].to_vec(),
        ..before.clone()
    })
    .unwrap();
    check(&mut a, &mut b, "children first");
    b.apply_snapshot(&epdf_engine::sync::types::SyncSnapshot {
        records: before.records[..1].to_vec(),
        resources: Default::default(),
        ..before.clone()
    })
    .unwrap();
    check(&mut a, &mut b, "parent");
    b.apply_snapshot(&before).unwrap();
    check(&mut a, &mut b, "duplicate");
    a.update(&child, json!({ "contents": "edited" })).unwrap();
    check(&mut a, &mut b, "update");
    let removed = a.delete(&root).unwrap();
    check(&mut a, &mut b, "delete");
    let now = a.snapshot().unwrap();
    b.apply_snapshot(&now).unwrap();
    check(&mut a, &mut b, "delete at peer");
    let undo = a.undo(removed["meta"]["opId"].as_str().unwrap()).unwrap();
    check(&mut a, &mut b, "undo");
    let now = a.snapshot().unwrap();
    b.apply_snapshot(&now).unwrap();
    check(&mut a, &mut b, "restore at peer");
    b.apply_snapshot(&before).unwrap();
    check(&mut a, &mut b, "older replay");
    a.undo(undo["meta"]["opId"].as_str().unwrap()).unwrap();
    check(&mut a, &mut b, "redo");
}

fn blank_dates(value: &mut Value, date: &regex::Regex) {
    match value {
        Value::String(text) if date.is_match(text) => *value = json!("<date>"),
        Value::Array(items) => items.iter_mut().for_each(|item| blank_dates(item, date)),
        Value::Object(map) => map.values_mut().for_each(|item| blank_dates(item, date)),
        _ => {}
    }
}

#[test]
fn annotation_sync_on_the_engine() {
    if std::env::var_os("EPDF_SYNC_BENCH").is_none() {
        return;
    }
    let rounds: i64 =
        std::env::var("EPDF_SYNC_ROUNDS").ok().map_or(5, |n| n.parse().expect("rounds"));
    assert!(rounds > 0);
    let selection = std::env::var("EPDF_SYNC_CASE").unwrap_or_else(|_| "all".into());
    let modes: Vec<Mode> = match std::env::var("EPDF_SYNC_BENCH_MODES").as_deref() {
        Ok("off") => vec![Mode::Off],
        _ => vec![Mode::Enabled, Mode::Listener, Mode::Off],
    };
    let engine = Engine::default();
    if selection == "trace" {
        for &mode in &modes {
            if mode != Mode::Off {
                trace(&engine, mode);
            }
        }
    } else {
        assert!(selection == "all" || FIXTURES.iter().any(|(label, ..)| *label == selection));
    }
    for (label, pages, per) in FIXTURES {
        if selection != "all" && selection != label {
            continue;
        }
        let bytes = fixture(pages, per, label == "paused");
        for round in -1..rounds {
            for i in 0..modes.len() {
                let mode =
                    modes[((round + i as i64 + modes.len() as i64) % modes.len() as i64) as usize];
                let mut result = run(&engine, &bytes, label, mode);
                if round >= 0 {
                    result["round"] = json!(round);
                    println!("{result}");
                }
            }
        }
    }
}

// Two distinct replies exceed the default aggregate limit only once both must wait.
#[test]
fn a_refused_thread_delete_leaves_the_pdf_and_keys_intact() {
    if std::env::var_os("EPDF_SYNC_BENCH_LIMITS").is_none() {
        return;
    }
    let engine = Engine::default();
    let bytes = fixture(1, 0, false);
    let mut doc = open(&engine, &bytes, Mode::Enabled);
    let page = page();
    let parent = doc.create(&page, json!({ "subtype": "text", "rect": rect() })).unwrap()["annotation"]["ref"].clone();
    let mut children = Vec::new();
    for byte in [1u8, 2] {
        let made = doc
            .create_with(
                &page,
                json!({ "subtype": "file-attachment", "rect": rect(), "file": { "name": format!("child-{byte}.bin") },
                    "reply": { "to": parent } }),
                &[("file", &vec![byte; 26 * 1024 * 1024])],
                None,
            )
            .unwrap();
        children.push(made["annotation"]["ref"].clone());
    }
    let key = doc.key_of(&parent).unwrap().expect("a key");
    let refused = doc.delete(&parent).unwrap_err();
    assert_eq!(refused.code, EngineErrorCode::PayloadTooLarge, "{refused:?}");
    assert_eq!(refused.details.as_ref().unwrap()["limit"], "bundleBytes", "{refused:?}");
    assert_eq!(doc.ref_of(&key).unwrap(), Some(parent.clone()));
    assert_eq!(doc.list(&page).iter().filter(|a| a["subtype"] != "widget").count(), 3);
    doc.delete(&children[0]).unwrap();
    doc.delete(&parent).unwrap();
    assert_eq!(doc.ref_of(&key).unwrap(), None);
    let sizes: Vec<usize> = doc.snapshot().unwrap().resources.values().map(Vec::len).collect();
    assert_eq!(sizes, vec![26 * 1024 * 1024]);
}
