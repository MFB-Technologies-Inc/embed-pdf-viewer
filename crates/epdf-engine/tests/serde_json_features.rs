//! `epdf-engine`'s normal dependency on `serde_json` carries
//! `float_roundtrip` (CU-C5 fix rounds 1 and 2). The sync codec writes a
//! number again to the bytes it read only when the number reads exactly;
//! without the feature some 17-digit doubles read one unit off in the last
//! place. A test that parses numbers can't guard this: in any build that also
//! compiles this crate's tests, a dev-dependency turns the feature on through
//! Cargo's feature unification. This reads the manifest as Cargo resolves it instead.

use std::process::Command;

#[test]
fn the_normal_serde_json_dependency_reads_numbers_exactly() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .args(["--manifest-path", manifest])
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let engine = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|package| package["name"] == "epdf-engine")
        .expect("epdf-engine in the metadata");
    let normal: Vec<&serde_json::Value> = engine["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|dependency| dependency["name"] == "serde_json" && dependency["kind"].is_null())
        .collect();
    assert_eq!(normal.len(), 1, "one normal serde_json dependency");
    let features = normal[0]["features"].as_array().unwrap();
    assert!(
        features.iter().any(|feature| feature == "float_roundtrip"),
        "epdf-engine's normal serde_json dependency lacks float_roundtrip: {features:?}"
    );
}
