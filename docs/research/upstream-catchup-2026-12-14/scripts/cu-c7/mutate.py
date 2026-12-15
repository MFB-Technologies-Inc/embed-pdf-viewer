#!/usr/bin/env python3
"""CU-C7 mutations: each breaks one rule of the port, builds the wasm, runs the two ported files,
and puts the sources back. usage: mutate.py <name> ; logs to /workspaces/logs/CU-C7/mut-<name>.log"""
import os, shutil, subprocess, sys
W = "/workspaces/wt/CU-C7"
F = f"{W}/crates/plugins/form/src"
S = f"{W}/crates/plugins/signature/src"
MUTATIONS = {
    # whenSynced starts a read: a failed read is read again at once
    "when-synced-reads": [(f"{F}/read/fields.rs",
        "    pub fn when_synced(&self) -> Promise<()> {\n        self.fields.settled()",
        "    pub fn when_synced(&self) -> Promise<()> {\n        self.fields.refresh()")],
    # the close does not end the waits
    "no-while-open": [
        (f"{F}/write/fields.rs", "me.cancellable(signal, me.cx.while_open(me.fields.settled()))",
         "me.cancellable(signal, me.fields.settled())"),
        (f"{S}/sync/signatures.rs", "self.cancellable(signal, self.cx().while_open(read))",
         "self.cancellable(signal, read)")],
    # the caller's cancel does not end the waits
    "no-cancellable": [
        (f"{F}/write/fields.rs", "me.cancellable(signal, me.cx.while_open(me.fields.settled()))",
         "me.cx.while_open(me.fields.settled())"),
        (f"{S}/sync/signatures.rs", "self.cancellable(signal, self.cx().while_open(read))",
         "{ let _ = signal; self.cx().while_open(read) }")],
    # repair's wait starts a read: a failed read is read again at once
    "repair-reads": [(f"{F}/write/fields.rs",
        "me.cancellable(signal, me.cx.while_open(me.fields.settled()))",
        "me.cancellable(signal, me.cx.while_open(me.fields.refresh()))")],
    # a wait the close or a cancel ends rejects the call
    "wait-rejects": [
        (f"{F}/write/fields.rs", "let _ = me.cancellable(signal, me.cx.while_open(me.fields.settled())).await;",
         "me.cancellable(signal, me.cx.while_open(me.fields.settled())).await?;"),
        (f"{S}/sync/signatures.rs", "            let _ = waiting.await;\n            Ok(())",
         "            waiting.await")],
    # busy is written after the close
    "busy-after-close": [(f"{S}/services/store.rs", "if running == 0 && this.cx().is_open() {",
                          "if running == 0 {")],
    # the history clears after the close
    "history-after-close": [(f"{W}/crates/plugins/history/src/controller.rs", "        if inner.cx.is_open()\n            && event",
                          "        if event")],
    # a second completion of a signing being completed goes to the engine
    "no-conflict": [(f"{S}/sync/signatures.rs", "if self.completing.borrow().contains_key(&signing_id) {",
                     "if false && self.completing.borrow().contains_key(&signing_id) {")],
}
name = sys.argv[1]
edits = MUTATIONS[name]
saved = {}
try:
    for path, old, new in edits:
        if path not in saved:
            saved[path] = open(path).read()
        s = open(path).read()
        assert s.count(old) == 1, (path, old)
        open(path, "w").write(s.replace(old, new))
    log = f"/workspaces/logs/CU-C7/mut-{name}.log"
    build = subprocess.run(["bash", "/workspaces/scripts/cu-c7-run.sh", f"mut-{name}-build.log",
                            "pnpm", "--filter", "@embedpdf/core-wasm", "run", "build:wasm"],
                           capture_output=True, text=True)
    print("build", build.returncode)
    run = subprocess.run(["bash", "/workspaces/scripts/cu-c7-run.sh", f"mut-{name}.log", "bash", "-c",
                          "cd packages/core-wasm && timeout 900 npx vitest run test/form-repair.integration.test.ts test/signature-version-read.test.ts"],
                         capture_output=True, text=True)
    print("tests", run.returncode)
finally:
    for path, text in saved.items():
        open(path, "w").write(text)
    print("restored", len(saved))
