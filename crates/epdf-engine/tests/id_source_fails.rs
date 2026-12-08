//! A host whose id source fails: the call that wanted a fresh id answers
//! the source's error, as TypeScript's `generateUuidV7` throws a catchable
//! error where `crypto.getRandomValues` fails, and the host serves the next
//! call. Before, `SystemIdSource` panicked (`getrandom::fill(..).expect(..)`).

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{call, call_err, open_fixture, page_ref};
use epdf_engine::error::{EngineError, EngineErrorCode};
use epdf_engine::host::Host;
use epdf_engine::ids::{IdSource, SeededIdSource};
use serde_json::{Value, json};

const RICH: &str = "tooling/engine-conformance/fixtures/annotation_kinds.pdf";

/// A seeded source that fails while `failing` is set.
#[derive(Debug)]
struct Switchable {
    failing: Rc<Cell<bool>>,
    seeded: SeededIdSource,
}

impl IdSource for Switchable {
    fn fill_random(&self, bytes: &mut [u8; 16]) -> Result<(), EngineError> {
        if self.failing.get() {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "the test's id source has no entropy",
            ));
        }
        self.seeded.fill_random(bytes)
    }
}

fn square(page: &Value) -> Value {
    json!({ "kind": "annotations.create", "docId": "d", "page": page,
            "draft": { "subtype": "square",
                       "box": { "x": 10.0, "y": 10.0, "width": 40.0, "height": 40.0 } } })
}

fn listed(host: &mut Host, page: &Value) -> usize {
    let list = call(host, json!({ "kind": "annotations.list", "docId": "d", "pages": [page] }));
    list["annotations"].as_array().map_or(0, Vec::len)
}

#[test]
fn a_failing_id_source_fails_the_call_and_the_host_goes_on() {
    let failing = Rc::new(Cell::new(false));
    let mut host = Host::new().with_determinism(
        Box::new(epdf_engine::clock::SystemClock),
        Box::new(Switchable { failing: failing.clone(), seeded: SeededIdSource::new(3) }),
    );
    let (_, pon) = open_fixture(&mut host, RICH);
    let page = page_ref(pon);
    let before = listed(&mut host, &page);

    failing.set(true);
    // A create left without a name draws a fresh UUIDv7 for its `/NM`.
    let error = call_err(&mut host, square(&page));
    assert_eq!(error["code"], json!("Unknown"), "{error}");
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|m| m.contains("the test's id source has no entropy")),
        "{error}"
    );
    // Nothing was written, and what needs no fresh id still answers.
    assert_eq!(listed(&mut host, &page), before);

    failing.set(false);
    let created = call(&mut host, square(&page));
    assert_eq!(created["event"]["type"], json!("annotations.created"), "{created}");
    assert_eq!(listed(&mut host, &page), before + 1);
}
