//! The sync codec in a shipping crate's build: 2,000 doubles of 17
//! significant digits that upstream's codec wrote are written again to the
//! same bytes. Run alone (`cargo test -p epdf-uniffi`), `epdf-engine`'s
//! dev-dependencies, and the `serde_json` features they turn on, are absent,
//! and without `float_roundtrip` on `epdf-engine`'s own `serde_json` about
//! one in four is read one unit off in the last place (CU-C5 fix round 1).
//! Built together with `epdf-engine`'s tests it can't see that;
//! `crates/epdf-engine/tests/serde_json_features.rs` can.

use epdf_engine::sync::{SyncTransferOptions, parse_sync_change, stringify_sync_change};

const CHANGE_DOUBLES: &str =
    include_str!("../../epdf-engine/src/sync/tests/fixtures/codec/change-doubles.json");

#[test]
fn a_change_with_17_digit_doubles_is_written_again_to_the_same_bytes() {
    let change = parse_sync_change(CHANGE_DOUBLES, SyncTransferOptions::default()).unwrap();
    let again = stringify_sync_change(&change, SyncTransferOptions::default()).unwrap();
    let differing = again
        .split(',')
        .zip(CHANGE_DOUBLES.split(','))
        .filter(|(left, right)| left != right)
        .count();
    assert_eq!(differing, 0, "{differing} numbers came back otherwise");
    assert_eq!(again, CHANGE_DOUBLES);
}
