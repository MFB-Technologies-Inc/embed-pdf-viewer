# CU-C6c decisions

Decisions made while giving the signature harness its `updateSettings` arm and checking the other
plugin harnesses for the same class of gap. None adds a Rust-only divergence: the plugins' own
behaviour was already upstream's, and every change here is in how a harness (the path the browser
proxy takes too) reads a call or prints an event.

## CU-C6c-D1. `updateSettings` reads its changes the way the registration reads its config

Decision: the new arm in `crates/plugins/signature/src/harness.rs` (`changes_of`) builds a
`SignatureConfig` from the call's argument and hands it to `SignatureCapability::update_settings`,
which already existed (`crates/plugins/signature/src/controller.rs:177`). `mode` is read as
`config_of` reads it, `allowCertify` and `documentTimestamp` as booleans, a `signingKey` as a
per-call key (`call_key`: a port whose `sign` is a callback, or a callback that answers one),
`trust` as a port whose `anchors` is a callback, and an authority or revocation source as the
registration reads one. `null` clears each.
Reason: the TypeScript `updateSettings` is the kernel's generic settings merge
(`packages/core/main/src/settings.ts:143`), with the four ports replaced whole. The Rust store does
that merge already; the harness only has to turn JSON into the typed config.
Cost: input outside the `SignatureSettings` type reads differently. An unknown mode name reads as
`null`, a non-boolean flag and an unknown key are dropped, where the TypeScript store keeps
whatever it is given. The registration path and the stamp harness's arm behave the same way, so
this adds no new case. Reverse: pass unknown members through to the store as raw JSON.

## CU-C6c-D2. The settings event says `changedKeys` in four more places

Decision: the signature, stamp and actions harnesses and the form controller's JSON event printed
`{settings, changed}`. The kernel's event is `{settings, changedKeys}`
(`packages/core/main/src/settings.ts:65`), and the other harnesses print that. All four now say
`changedKeys`. The stamp test `the_settings_verbs_replay_and_the_host_is_restored`, which pinned
the old name, reads `changedKeys`.
Reason: found by the new signature vector case; the same shape in a browser listener gets
`event.changedKeys === undefined`. Each is a one-word fix. The form controller's
`on_settings_changed` has the harness as its only caller.
Cost: a vector case each for actions and form, and the form case counts in
`crates/plugins/form/tests/conformance.rs` go from 268 to 269. Reverse: revert `805aa986c`.

## CU-C6c-D3. The annotation harness gets its `onSettingsChanged` arm; metadata's `custom` is not a gap

Decision: `scripts/cu-c6c/member-arms.py` lists every member a harness names with no arm that
names it. It finds three at `13554ecaa`: signature `updateSettings`, annotation
`onSettingsChanged`, and metadata `custom`. The annotation arm is added over
`InstanceSettings::events`, as the signature one reads them. Metadata's `custom` is the nested
capability the harness answers by dotted calls (`custom.update`,
`crates/plugins/metadata/src/harness.rs:2-3`), so it stays.
Reason: the annotation arm is a trivial port; the brief says fix those.
Cost: one vector case in `annotation-crud.ts`. Reverse: revert `6abfa83ac`.

## CU-C6c-D4. Pinned by vectors, a fail-first run each, and one core-wasm test

Decision: five vector cases (`update-settings-mode-and-key` and `update-settings-announces` in
`signature-plugin.ts`, `settings-announced` in `annotation-crud.ts`,
`settings-changes-are-announced` in `actions.ts` and `form-groups.ts`). Each crate's conformance
test was run with the old source restored and failed on its new case before the fix. The core-wasm
test in `packages/core-wasm/test/signature-transport.test.ts` fails on the `13554ecaa` wasm with the
browser's own message, `[scenario] "updateSettings" is not a function`, and passes on the rebuilt
one.
Reason: the brief's step 3.
Cost: none beyond the cases. Reverse: none needed.

## CU-C6c-D5. The worktree's `target` is a symlink to `/workspaces/target`

Decision: `ln -sfn /workspaces/target /workspaces/wt/CU-C2/target`, as `cu-c6b/wasm.sh` does,
because `crates/epdf-web/scripts/build.sh` reads `<repo>/target`. It is ignored by git.
Cost: none. Reverse: remove the link.

## CU-C6c-D6. i18n's settings reads still refuse on purpose

Decision: left as is. `crates/plugins/i18n/src/harness.rs:286` answers `getSettings` and
`onSettingsChanged` with a thrown "returns functions the replay does not print". It has an arm, so
the script does not list it, but a browser call through the proxy throws.
Reason: the settings hold loader functions; printing them needs a wire form the replay lacks,
which is not a trivial port.
Cost: a browser app on the Rust kernel cannot read the i18n settings through the capability.
Reverse: a question for the controller.
