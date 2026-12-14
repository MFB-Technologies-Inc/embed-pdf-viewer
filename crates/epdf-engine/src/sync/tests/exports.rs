//! The crate side of `packages/engine/core/test/entry-graph.test.ts:107`:
//! the engine reaches the planners and the state (upstream's `/runtime`
//! entry). That nothing outside the crate does is the `compile_fail`
//! examples on [`crate::sync`].

// ts: packages/engine/core/test/entry-graph.test.ts:107
#[test]
fn exposes_sync_planning_and_state_only_to_engine_implementations() {
    let _apply = crate::sync::plan::plan_sync_apply;
    let _answer = crate::sync::answer::plan_sync_answer;
    let _local = crate::sync::local::plan_local_change;
    let _records = crate::sync::records::records_of;
    let _state = crate::sync::state::empty_sync_state;
}
