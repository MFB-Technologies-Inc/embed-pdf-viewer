//! `vectors/plugins/form-*.json`, generated from `packages/plugin/form`.

use epdf_plugin_actions::harness::Actions;
use epdf_plugin_annotation::harness::Annotation;
use epdf_plugin_form::harness::{self, Form};
use epdf_plugin_interaction::harness::Interaction;
use epdf_plugin_render::harness::Render;
use epdf_plugin_stage::harness::Stage;
use plugin_conformance::{Registry, assert_suite, load};

fn registry() -> Registry {
    Registry::new().with(Interaction).with(Actions).with(Render).with(Annotation).with(Form)
}

fn scenarios(file: &str) {
    assert_suite(file, &registry(), &Vec::new());
}

#[test]
fn core_functions_match_the_typescript() {
    assert_suite("plugins/form-core.json", &Registry::new(), &harness::functions());
}

#[test]
fn core_lifecycle_matches_the_typescript() {
    scenarios("plugins/form-core-lifecycle.json");
}

#[test]
fn fill_matches_the_typescript() {
    scenarios("plugins/form-fill.json");
}

#[test]
fn design_matches_the_typescript() {
    scenarios("plugins/form-design.json");
}

#[test]
fn actions_integration_matches_the_typescript() {
    scenarios("plugins/form-actions.json");
}

#[test]
fn scripting_matches_the_typescript() {
    scenarios("plugins/form-scripting.json");
}

/// Groups, the design group, radio names, control anchors and the cursor
/// over controls that take none (`src/suites/form-groups.ts`); one case
/// brings the Stage in.
#[test]
fn groups_and_controls_match_the_typescript() {
    assert_suite("plugins/form-groups.json", &registry().with(Stage), &Vec::new());
}

/// Who fields are for, what they are for, the boxes' dress, prefill, own
/// date checks, `validateValues` in a scratch realm, image fields and the
/// design and field tools (#1166 to #1183, `src/suites/form-purposes.ts`).
#[test]
fn purposes_assignment_and_image_fields_match_the_typescript() {
    scenarios("plugins/form-purposes.json");
}

/// Calculations, the cursor and submits that count for what started them
/// (`src/suites/form-asks.ts`, upstream #1323 and #1324), with the Stage.
#[test]
fn what_started_a_script_matches_the_typescript() {
    assert_suite("plugins/form-asks.json", &registry().with(Stage), &Vec::new());
}

/// The nine files hold 301 cases, every one replayed: a regenerated vector
/// that drops one is noticed.
#[test]
fn every_form_case_replays() {
    let counts: Vec<(&str, usize)> = [
        "plugins/form-actions.json",
        "plugins/form-asks.json",
        "plugins/form-core-lifecycle.json",
        "plugins/form-core.json",
        "plugins/form-design.json",
        "plugins/form-fill.json",
        "plugins/form-groups.json",
        "plugins/form-purposes.json",
        "plugins/form-scripting.json",
    ]
    .into_iter()
    .map(|file| (file, load(file)["cases"].as_array().map_or(0, Vec::len)))
    .collect();
    assert_eq!(
        counts,
        vec![
            ("plugins/form-actions.json", 13),
            ("plugins/form-asks.json", 32),
            ("plugins/form-core-lifecycle.json", 3),
            ("plugins/form-core.json", 104),
            ("plugins/form-design.json", 35),
            ("plugins/form-fill.json", 31),
            ("plugins/form-groups.json", 15),
            ("plugins/form-purposes.json", 22),
            ("plugins/form-scripting.json", 46),
        ]
    );
    assert_eq!(counts.iter().map(|(_, n)| n).sum::<usize>(), 301);
}
