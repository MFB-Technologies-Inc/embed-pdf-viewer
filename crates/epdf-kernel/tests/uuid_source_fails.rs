//! A host's UUID source that fails, as `crypto.getRandomValues` does where a browser has no Web
//! Crypto: TypeScript's `generateUuidV7` throws its error out of the call that stages a change
//! (`packages/core/main/src/changes.ts`), and the queue goes on. The Rust kernel returns it.
use epdf_kernel::{
    Error, Promise,
    changes::{DocumentChanges, StagedChange},
    identity::{
        try_fill_random, try_generate_uuid, try_generate_uuid_v7, with_fallible_uuid_source,
    },
    rt,
};
use serde_json::json;
use std::rc::Rc;

fn no_web_crypto() -> Error {
    Error::named("TypeError", "Cannot read properties of undefined (reading 'getRandomValues')")
}

#[test]
fn a_failing_source_fails_the_draws_with_its_error() {
    let guard = with_fallible_uuid_source(Rc::new(|_| Err(no_web_crypto())), Rc::new(|| 0.0));
    assert_eq!(try_generate_uuid(), Err(no_web_crypto()));
    assert_eq!(try_generate_uuid_v7(None), Err(no_web_crypto()));
    let mut out = [0u8; 20];
    assert_eq!(try_fill_random(&mut out), Err(no_web_crypto()));
    drop(guard);
    assert!(try_generate_uuid_v7(None).is_ok());
}

#[test]
fn a_change_staged_while_the_source_fails_is_refused_and_the_queue_goes_on() {
    rt::reset();
    let q = DocumentChanges::new(
        Rc::new(|_, _| Promise::pending().0),
        Rc::new(|| {}),
        Rc::new(|e| panic!("{e}")),
    );
    let queue = q.for_plugin("test", None);
    let change = || StagedChange::ops(json!({"key":"edit"}), vec![json!({"type":"metadata.set"})]);
    let guard = with_fallible_uuid_source(Rc::new(|_| Err(no_web_crypto())), Rc::new(|| 0.0));
    let refused = queue.stage(change()).err().map(|e| (e.name, e.message));
    assert_eq!(refused, Some((no_web_crypto().name, no_web_crypto().message)));
    let held = queue.hold(json!({"key":"drag"}), None).unwrap();
    assert_eq!(held.set(vec![json!({"type":"metadata.set"})], vec![]), Err(no_web_crypto()));
    assert!(q.shown().is_empty(), "nothing is staged");
    drop(guard);
    // The source back, the same queue stages.
    assert!(queue.stage(change()).is_ok());
    held.set(vec![json!({"type":"metadata.set"})], vec![]).unwrap();
    assert_eq!(q.shown().len(), 2);
}
