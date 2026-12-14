//! What an undo leaves out when it asks whether its subject is as the
//! change left it (`services/src/features/changes/internal/undoComparison.ts`,
//! #1239).
//!
//! A checked receiver credits the sender for an undo, and the sender
//! restores the earlier editor. That difference alone must leave the same
//! undo available on both devices. The annotation property and its
//! `/EMBD_Metadata` string go together; raw captures still restore every
//! key.

/// `NOT_A_CHANGE`: each annotation property an undo's comparison leaves
/// out, with the `/EMBD_Metadata` string that holds it.
const NOT_A_CHANGE: &[(&str, &str)] = &[("modifiedBy", "UpdatedBy")];

/// `IGNORED_ANNOTATION_KEYS`: the properties a comparison of annotations by
/// value leaves out.
pub const IGNORED_ANNOTATION_KEYS: &[&str] = &[NOT_A_CHANGE[0].0];

/// `IGNORED_METADATA_STRINGS`: the `/EMBD_Metadata` strings the canonical
/// bytes a guard compares leave out, separated by spaces.
pub const IGNORED_METADATA_STRINGS: &str = NOT_A_CHANGE[0].1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_annotation_key_and_its_metadata_string_go_together() {
        assert_eq!(IGNORED_ANNOTATION_KEYS, ["modifiedBy"]);
        assert_eq!(IGNORED_METADATA_STRINGS, "UpdatedBy");
        assert_eq!(NOT_A_CHANGE.len(), 1, "one entry each: list them all in both constants");
    }
}
