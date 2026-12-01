# CU-C2 decisions

Decisions made while merging upstream viewer `7b7201308` into `research/catchup-2026-12-01-plugins`
and measuring the start state against `8981b9b5d`. None is a Rust-only divergence.

## CU-C2-D1. The merge sits on CU-C1's records commit, with the runtime merge fetched from its bundle

Decision: `scripts/sync-upstream.sh --from catchup/upstream-7b7201308 --runtime-commit
b1b66a3f957ba1f3a70130d5d5b7770a020be7d5` ran in `/workspaces/wt/CU-C2` on `6808164e3` (CU-C1-D6),
without `--push`. Before it, `git submodule update --init` checked out `runtime-src` at
`571ae44f4`, and that clone fetched `42f70f654` from embedpdf/runtime (the bundle's other
prerequisite) and `catchup/2026-12-01-runtime` from `/workspaces/bundles/runtime-catchup-2026-12-01.bundle`.
The script fast-forwarded the clone's `research/multi-platform-rust-core` from the fork's
`571ae44f4` to `b1b66a3f9`, merged the viewer, set the pointer and committed `14cb72da6`.
Reason: the brief keeps commits in the container, and a blobless clone can't serve objects it
never fetched (2026-11-30 CU-C2-D2).
Cost: the submodule branch in `/workspaces/wt/CU-C2` names a commit only this machine has until
the user allows the runtime push (D-3). The script's closing note says payload `fb7e86bc8c325722`
is not published.
Reverse: reset the branch to `6808164e3` and reset the submodule clone's branch to `571ae44f4`.

## CU-C2-D2. `attach_widget` takes the export value; every current caller passes `None`

Decision: `Document::attach_widget` (`crates/pdfium/src/form_write.rs`) gains `export_value:
Option<&str>`, sent as a NUL-terminated UTF-16 string or a null pointer, between `on_state` and
`split_object_number`, matching runtime#139's prototype. The three callers
(`crates/epdf-engine/src/features/forms/field.rs` create and add-widget,
`crates/epdf-engine/src/features/signature/mutator.rs`) pass `None`. Commit `486f1a7b1`.
Reason: the five-argument call does not match the new bindings. `None` keeps the old meaning, the
value is the on-state name, which is what upstream's TypeScript passes for a new field
(`packages/engine/services/src/features/forms/FormMutator.ts`, `NULL_PTR`) and a timestamp field
(`timestampField.ts:59`). Upstream passes a value in two other places, both #1190: `addWidgets`
writes a toggle's value into the field's `/Opt` list (`FormMutator.ts:1201`), and
`addedWidgetsBack`, the undo of a removed widget, puts it back (`formChanges.ts:568`). Those are
`forms.repeat`'s `/Opt` groups and belong to CU-C4; the Rust add-widget caller at
`field.rs:1717` is where the first one lands.
Cost: until CU-C4, a widget added to a checkbox or radio group that keeps its values in `/Opt`
gets no entry of its own, which runtime#139 says a group with such a list refuses or misreads.
No vector covers that yet.
Reverse: revert `486f1a7b1` (the workspace then fails to build).

## CU-C2-D3. No safe wrapper for `EPDFForm_HasFieldValuesList` here

Decision: `pdfium-sys`'s generated bindings already carry the export (CU-C1); no wrapper was added
in `crates/pdfium`.
Reason: nothing in the build needs it. Its only reader upstream is `readFormSnapshot.ts`
(`hasValuesList` on checkbox and radio rows), a field-row change that CU-C4 makes with the snapshot
port.
Cost: CU-C4 adds a one-line wrapper.
Reverse: add `Document::has_field_values_list` now.

## CU-C2-D4. `pnpm-lock.yaml` stays as merged

Decision: the merge commit's lockfile is the lockfile.
Reason: git merged upstream's 9 added lines with no conflict, and `pnpm install --frozen-lockfile`
at the merge reports "Lockfile is up to date, resolution step is skipped"
(`/workspaces/logs/CU-C2/prep-head.log`).
Cost: none.
Reverse: `pnpm install --no-frozen-lockfile` in the container and commit what changes.

## CU-C2-D5. The `8981b9b5d` baseline is measured fresh

Decision: the baseline columns come from `/workspaces/wt/base`, detached at `8981b9b5d`, prepped
with `WASM32_EH_PIN=/workspaces/wasm32-eh-pin-571ae44f4.json` and its own linux-arm64 pin
(`a0b1daa34`), on its published wasm32 payload, with target `/workspaces/target-base`. The head
builds wasm32 without the Rust core: "no published payload for runtime state e65572a16c44f995".
The base suite ran while the CU-C3 regeneration ran beside it.
Reason: no record measures `8981b9b5d` in this image on this date, and date-sensitive tests (the
expired OCSP fixtures) change with the day.
Cost: one suite run of container time and a second target dir. The parallel run is the likely
reason the base had two viewer full-screen failures where the head had one; the reruns in the
CU-C2 report settle them.
Reverse: none needed.
