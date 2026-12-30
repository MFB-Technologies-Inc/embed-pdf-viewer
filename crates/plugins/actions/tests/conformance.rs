//! `vectors/plugins/actions*.json`, generated from `packages/plugin/actions`.

use epdf_plugin_actions::harness::{Actions, functions};
use plugin_conformance::{Registry, assert_suite};

fn registry() -> Registry {
    Registry::new().with(Actions)
}

#[test]
fn functions_match_the_typescript() {
    assert_suite("plugins/actions.json", &Registry::new(), &functions());
}

#[test]
fn dispatcher_matches_the_typescript() {
    assert_suite("plugins/actions-dispatcher.json", &registry(), &Vec::new());
}

#[test]
fn submit_matches_the_typescript() {
    assert_suite("plugins/actions-submit.json", &registry(), &Vec::new());
}

#[test]
fn triggers_match_the_typescript() {
    assert_suite("plugins/actions-triggers.json", &registry(), &Vec::new());
}

#[test]
fn lifecycle_matches_the_typescript() {
    assert_suite("plugins/actions-lifecycle.json", &registry(), &Vec::new());
}

#[test]
fn script_matches_the_typescript() {
    assert_suite("plugins/actions-script.json", &registry(), &Vec::new());
}

#[test]
fn hover_matches_the_typescript() {
    assert_suite("plugins/actions-hover.json", &registry(), &Vec::new());
}

/// What an action asks the reader: a link, a dialog, a print, a submit
/// (`src/suites/actions-asks.ts`, upstream #1307 and #1317).
#[test]
fn asks_match_the_typescript() {
    assert_suite("plugins/actions-asks.json", &registry(), &Vec::new());
}

/// What a document that opens may do (`src/suites/actions-asks.ts`, upstream
/// #1324).
#[test]
fn openings_match_the_typescript() {
    assert_suite("plugins/actions-opening.json", &registry(), &Vec::new());
}

/// The document's own scripts around `documents.save()`
/// (`src/suites/actions-asks.ts`, upstream #1309).
#[test]
fn saves_match_the_typescript() {
    assert_suite("plugins/actions-save.json", &registry(), &Vec::new());
}
