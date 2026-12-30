# CU-K3: the platform capability

Every kernel now has `PLATFORM`: opening an address, saving a file, asking the user for one, and showing a
document's message. The app's own function wins over the host's, and it's read at each call, so a settings change
reaches the next one. `kernel/platform.json.zst` replays 29 of 29. With no platform given, no address opens, no
message shows, and a file is refused as `unsupported`.

The code is in `crates/epdf-kernel/src/platform.rs` and `crates/epdf-kernel/src/app_functions.rs`. The table that
holds functions beside the JSON settings, `crates/epdf-kernel/src/setting_handles.rs`, came out of the one for
sync connections, and both use it now. `CU-K3-D1` to `CU-K3-D6` in `decisions-kernel.md` say where a signature
differs from the plan and why.

Two more settings work as a result. The app's `printer` prints before the host's, and a print keeps the printer it
started with. The app's `fetch` downloads a URL before the host's does.

## Upstream tests outside the vectors

| Upstream | Rust |
|---|---|
| `platform.test.ts:512`, `:530`, `:558`, `:571`, `:585`, `:600` | `crates/epdf-kernel/tests/platform.rs` |
| `platform.test.ts:160` | none, a TypeScript type test |
| `platform.test.ts:540`, `:617` | none here: a JavaScript function's `this` is CU-W's |
| `platform.test.ts:662` | none: Rust has no `createTestContext` |
| `settings.test.ts:62` | `crates/epdf-kernel/tests/platform.rs`, for the values; the types are TypeScript's |
| `settings.test.ts:188` | `crates/epdf-kernel/tests/viewer_sync_settings.rs` |
| `plan-validation.test.ts:46` | `crates/epdf-kernel/tests/platform.rs` |
| `print.test.ts:401`, `:419`, `:428`, `:444`, `:463` | `crates/epdf-kernel/tests/print.rs` |

## What the replay says now

No case stops at `not ported (CU-K3)` any more, and 23 cases of the later tasks turned green by themselves: 3 in
`actions-asks`, 4 in `actions-dispatcher`, 1 in `actions-lifecycle`, 4 in `actions-script`, 1 in `stage-opening`,
1 in `form-asks`, 6 in `link` and 3 in `outline`. The sections of CU-K4 and CU-P1 to CU-P4 in `CU-V.md` now list
only what is still red. Two of CU-P4's cases, one in `link` and one in `outline`, need CU-P1 first.

## Open

No native host and no browser passes a platform yet. That is CU-H and CU-W. Until then the native viewers and
core-wasm open, save and show exactly what they did before.
