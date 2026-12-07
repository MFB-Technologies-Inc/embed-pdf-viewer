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
    let global: Object = js_sys::global().unchecked_into();
    let key = JsValue::from_str("crypto");
    let saved = Object::get_own_property_descriptor(&global, &key);
    let gone = Object::new();
    Reflect::set(&gone, &"value".into(), &JsValue::UNDEFINED).unwrap();
    Reflect::set(&gone, &"configurable".into(), &JsValue::TRUE).unwrap();
    Object::define_property(&global, &key, &gone);
    let result = body();
    Object::define_property(&global, &key, &saved.unchecked_into());
    result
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
