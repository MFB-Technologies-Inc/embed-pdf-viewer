//! `readValidationPool` over a security store the engine refuses to read
//! because one kind holds more than its limit (`revocation/pool.ts:115-134`).
//! Validation reads such a store as a pool that says so; collection stops.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::engine::{DocumentHandle, DocumentSecurity, EngineCall};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::store::Unsubscribe;
use epdf_signature_core::revocation::pool::{PoolPurpose, read_validation_pool};
use serde_json::{Value, json};

const TOO_LARGE: &str =
    "the document's security store exceeds the limit of 2000 entries for certificates";

/// A document whose security store answers `getValidationInfo` with `error`.
struct Doc {
    error: Error,
}

impl DocumentHandle for Doc {
    fn id(&self) -> String {
        "store".into()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        unimplemented!("reading the store reads no security")
    }
    fn has(&self, _: &str) -> bool {
        true
    }
    fn call(&self, path: &str, _: Option<u32>, _: Vec<Value>) -> EngineCall<Value> {
        match path {
            "signatures.getValidationInfo" => Promise::rejected(self.error.clone()),
            other => Promise::rejected(Error::new(format!("unexpected {other}"))),
        }
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Ok(0)
    }
    fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        Unsubscribe::new(|| {})
    }
}

fn block_on<T: 'static>(future: impl std::future::Future<Output = T> + 'static) -> T {
    let out: Rc<RefCell<Option<T>>> = Rc::default();
    let slot = out.clone();
    rt::spawn(async move {
        *slot.borrow_mut() = Some(future.await);
    });
    rt::run_until_stalled();
    out.borrow_mut().take().expect("the future settled")
}

fn refusing(code: &str, message: &str) -> Rc<dyn DocumentHandle> {
    Rc::new(Doc {
        error: Error::engine(code, message)
            .with("details", json!({ "limit": "certificates", "max": 2000, "value": 2001 })),
    })
}

#[test]
fn a_store_past_its_limit_is_read_for_validation_as_a_pool_that_names_the_limit() {
    let doc = refusing("PayloadTooLarge", TOO_LARGE);
    let pool =
        block_on(async move { read_validation_pool(&doc, PoolPurpose::Validate).await }).unwrap();
    assert_eq!(pool.store_limit.as_deref(), Some(TOO_LARGE));
    assert!(pool.certificates().is_empty());
    assert!(pool.answers().is_empty());
}

#[test]
fn a_store_past_its_limit_stops_collection() {
    let doc = refusing("PayloadTooLarge", TOO_LARGE);
    let error = block_on(async move { read_validation_pool(&doc, PoolPurpose::Collect).await })
        .err()
        .expect("collection refuses");
    assert_eq!(error.code(), Some("PayloadTooLarge"));
    assert_eq!(error.message, TOO_LARGE);
}

#[test]
fn an_engine_that_cannot_read_validation_data_offers_none() {
    for purpose in [PoolPurpose::Validate, PoolPurpose::Collect] {
        let doc = refusing("NotImplemented", "no validation data here");
        let pool = block_on(async move { read_validation_pool(&doc, purpose).await }).unwrap();
        assert_eq!(pool.store_limit, None);
        assert!(pool.certificates().is_empty());
    }
}

#[test]
fn any_other_refusal_is_passed_on_whatever_the_purpose() {
    for purpose in [PoolPurpose::Validate, PoolPurpose::Collect] {
        let doc = refusing("Unknown", "the store is unreadable");
        let error = block_on(async move { read_validation_pool(&doc, purpose).await })
            .err()
            .expect("the refusal is passed on");
        assert_eq!(error.code(), Some("Unknown"));
    }
}
