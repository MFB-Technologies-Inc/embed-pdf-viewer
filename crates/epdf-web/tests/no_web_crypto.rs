//! A host without Web Crypto: the browser's UUID source fails with the error TypeScript's
//! `generateUuid` throws reading `globalThis.crypto.getRandomValues`, and the module goes on.
//! Before, `getrandom::fill(..).expect(..)` panicked, which traps the wasm module.

use epdf_kernel::identity::{try_fill_random, try_generate_uuid, try_generate_uuid_v7};
use epdf_web::runtime::{reset, start_clock};
use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// Run `body` with `globalThis.crypto` undefined, then put it back.
fn without_web_crypto<T>(body: impl FnOnce() -> T) -> T {
    with_crypto(&JsValue::UNDEFINED, body)
}

/// Run `body` with `globalThis.crypto` set to `crypto`, then put it back.
fn with_crypto<T>(crypto: &JsValue, body: impl FnOnce() -> T) -> T {
    let global: Object = js_sys::global().unchecked_into();
    let key = JsValue::from_str("crypto");
    let saved = Object::get_own_property_descriptor(&global, &key);
    let replaced = Object::new();
    Reflect::set(&replaced, &"value".into(), crypto).unwrap();
    Reflect::set(&replaced, &"configurable".into(), &JsValue::TRUE).unwrap();
    Object::define_property(&global, &key, &replaced);
    let result = body();
    Object::define_property(&global, &key, &saved.unchecked_into());
    result
}

/// Each draw's error, as (name, message).
fn draw_failures() -> Vec<(String, String)> {
    let mut out = [0u8; 8];
    [try_generate_uuid().err(), try_generate_uuid_v7(None).err(), try_fill_random(&mut out).err()]
        .into_iter()
        .map(|failure| {
            let failure = failure.expect("the draw fails");
            (failure.name, failure.message)
        })
        .collect()
}

#[wasm_bindgen_test]
fn without_web_crypto_a_uuid_fails_with_typescripts_error_and_the_module_goes_on() {
    reset();
    start_clock();
    let failures = without_web_crypto(|| {
        let mut out = [0u8; 8];
        [
            try_generate_uuid().err(),
            try_generate_uuid_v7(None).err(),
            try_fill_random(&mut out).err(),
        ]
    });
    for failure in failures {
        let failure = failure.expect("the draw fails");
        assert_eq!(
            (failure.name.as_str(), failure.message.as_str()),
            ("TypeError", "Cannot read properties of undefined (reading 'getRandomValues')")
        );
    }
    // Web Crypto back: the same module draws again.
    assert_ne!(try_generate_uuid().unwrap(), try_generate_uuid().unwrap());
    reset();
}

/// Every way `globalThis.crypto.getRandomValues(bytes)` fails reaches the draw as the host
/// threw it: `crypto` null, a `crypto` with no `getRandomValues`, and a `getRandomValues` that
/// throws its own error. Before, the source rebuilt the text for an undefined `crypto` and gave
/// `getrandom`'s otherwise; then V8 named the call `arg0.getRandomValues`, where TypeScript's
/// `generateUuid` (`packages/engine/core/src/identity/uuid.ts`) gets
/// `globalThis.crypto.getRandomValues`.
#[wasm_bindgen_test]
fn the_hosts_own_error_reaches_the_draw() {
    reset();
    start_clock();
    let null = with_crypto(&JsValue::NULL, draw_failures);
    for failure in null {
        assert_eq!(
            (failure.0.as_str(), failure.1.as_str()),
            ("TypeError", "Cannot read properties of null (reading 'getRandomValues')")
        );
    }
    let empty = with_crypto(&Object::new(), draw_failures);
    for failure in empty {
        assert_eq!(
            (failure.0.as_str(), failure.1.as_str()),
            ("TypeError", "globalThis.crypto.getRandomValues is not a function")
        );
    }
    let throwing = Object::new();
    let thrower =
        js_sys::Function::new_no_args("throw new RangeError('the quota of this host is spent')");
    Reflect::set(&throwing, &"getRandomValues".into(), &thrower).unwrap();
    let thrown = with_crypto(&throwing, draw_failures);
    for failure in thrown {
        assert_eq!(
            (failure.0.as_str(), failure.1.as_str()),
            ("RangeError", "the quota of this host is spent")
        );
    }
    assert_ne!(try_generate_uuid().unwrap(), try_generate_uuid().unwrap());
    reset();
}
