//! Port of `packages/engine/core/test/entry-graph.test.ts:99` ("annotation
//! sync exports"): the record format and the author checks are public, for
//! backends. Line 107, that planning and state are the engine's own, is the
//! `compile_fail` examples on `epdf_engine::sync` and the crate-side test in
//! `src/sync/tests/exports.rs`.

use epdf_engine::sync;

// ts: packages/engine/core/test/entry-graph.test.ts:99
#[test]
fn keeps_the_record_format_and_author_checks_available_to_backends() {
    let _check = sync::check_sync_record;
    let _parse = sync::parse_sync_change;
    let _compare = sync::compare_sync_revisions;
    let _encode = sync::encode_sync_key;
}
