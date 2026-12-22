//! The codec round trip against upstream (Review Focus 1): each fixture is
//! what upstream's `codec.ts` writes, made by
//! `docs/research/upstream-catchup-2026-12-18/scripts/codec-round-trip.sh write`.
//! The Rust codec reads it and writes it again to the same bytes. With
//! `SYNC_CODEC_OUT=<dir>` it also leaves what it wrote there, for the
//! script's `check`, where upstream reads the Rust text back.

use serde_json::Value;

use crate::sync::codec::{SyncInputCheck, assert_sync_input, json_text};
use crate::sync::{
    SyncResources, SyncTransferOptions, parse_sync_answer, parse_sync_change, parse_sync_snapshot,
    stringify_sync_answer, stringify_sync_change, stringify_sync_snapshot,
};

const CHANGE: &str = include_str!("fixtures/codec/change.json");
const ANSWER: &str = include_str!("fixtures/codec/answer.json");
const ANSWER_BARE: &str = include_str!("fixtures/codec/answer-bare.json");
const SNAPSHOT: &str = include_str!("fixtures/codec/snapshot.json");
const SNAPSHOT_TEXT: &str = include_str!("fixtures/codec/snapshot-text.json");
const CHANGE_BASE_REORDERED: &str = include_str!("fixtures/codec/change-base-reordered.json");
const CHANGE_DOUBLES: &str = include_str!("fixtures/codec/change-doubles.json");

fn change_again(text: &str) -> String {
    let change = parse_sync_change(text, SyncTransferOptions::default()).unwrap();
    stringify_sync_change(&change, SyncTransferOptions::default()).unwrap()
}

fn answer_again(text: &str) -> String {
    let answer = parse_sync_answer(text, SyncTransferOptions::default()).unwrap();
    stringify_sync_answer(&answer, SyncTransferOptions::default()).unwrap()
}

/// An in-memory snapshot crosses as the JSON of its base and records,
/// checked as `assertSyncInput` checks it.
fn snapshot_again(text: &str) -> String {
    let value: Value = serde_json::from_str(text).unwrap();
    assert_sync_input(&value, Some(&SyncResources::new()), SyncInputCheck::Manifest).unwrap();
    json_text(&value)
}

fn snapshot_text_again(text: &str) -> String {
    let snapshot = parse_sync_snapshot(text, SyncTransferOptions::default()).unwrap();
    stringify_sync_snapshot(&snapshot, SyncTransferOptions::default()).unwrap()
}

fn leave(name: &str, text: &str) {
    if let Some(dir) = std::env::var_os("SYNC_CODEC_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), text).unwrap();
    }
}

#[test]
fn a_change_upstream_wrote_is_written_again_to_the_same_bytes() {
    let again = change_again(CHANGE);
    leave("change.json", &again);
    assert_eq!(again, CHANGE);
}

#[test]
fn an_answer_upstream_wrote_is_written_again_to_the_same_bytes() {
    let again = answer_again(ANSWER);
    leave("answer.json", &again);
    assert_eq!(again, ANSWER);
}

/// An answer that leaves out the bytes the submission already holds.
#[test]
fn an_answer_without_resources_upstream_wrote_is_written_again_to_the_same_bytes() {
    let again = answer_again(ANSWER_BARE);
    leave("answer-bare.json", &again);
    assert_eq!(again, ANSWER_BARE);
}

#[test]
fn a_snapshot_upstream_wrote_is_written_again_to_the_same_bytes() {
    let again = snapshot_again(SNAPSHOT);
    leave("snapshot.json", &again);
    assert_eq!(again, SNAPSHOT);
}

#[test]
fn a_snapshot_text_upstream_wrote_is_written_again_to_the_same_bytes() {
    let again = snapshot_text_again(SNAPSHOT_TEXT);
    leave("snapshot-text.json", &again);
    assert_eq!(again, SNAPSHOT_TEXT);
}

/// 2,000 doubles of 17 significant digits: read without `serde_json`'s
/// `float_roundtrip`, about one in four comes back one unit off in the last
/// place (477 of this fixture), and the text written again differs. `crates/epdf-uniffi/tests/
/// sync_codec_doubles.rs` reads the same text in a shipping crate's build.
#[test]
fn a_change_with_17_digit_doubles_upstream_wrote_is_written_again_to_the_same_bytes() {
    let again = change_again(CHANGE_DOUBLES);
    leave("change-doubles.json", &again);
    assert_eq!(again, CHANGE_DOUBLES);
}

/// A divergence (CU-C5-D4): the typed base writes its fields in its own
/// order, where upstream keeps the order the text had. Every text the
/// engine itself writes has them in that order.
#[test]
fn a_change_whose_base_names_its_fields_out_of_order_is_written_with_them_in_order() {
    let again = change_again(CHANGE_BASE_REORDERED);
    leave("change-base-reordered.json", &again);
    assert_ne!(again, CHANGE_BASE_REORDERED);
    assert_eq!(again, CHANGE);
}

/// A divergence (CU-C5-D2): upstream's `JSON.parse` reads a lone surrogate,
/// a number past `f64` and nesting past 128; `serde_json` refuses them, so
/// the change is refused as text that is no change.
#[test]
fn text_json_parse_reads_and_serde_json_refuses_is_no_change() {
    let deep = format!("{}1{}", "[".repeat(200), "]".repeat(200));
    for contents in ["\"\\ud800\"", "1e400", deep.as_str()] {
        let text = CHANGE.replacen("\"approved\"", contents, 1);
        assert_ne!(text, CHANGE);
        let error = parse_sync_change(&text, SyncTransferOptions::default()).unwrap_err();
        assert_eq!(error.code, crate::error::EngineErrorCode::InvalidArg, "{contents}");
    }
}
