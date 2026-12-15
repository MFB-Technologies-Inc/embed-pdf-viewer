#!/usr/bin/env python3
"""CU-C8 (2026-12-14): the mutants the wrapper tests are proved RED against (CU-C8-D3).

usage: mutate.py <checkout> <mutant>   applies one mutant in place; `git checkout -- <file>` undoes it.

Each mutant changes what an engine does with the open option `sync`, so the three tests fail
for what they check, not for a missing API: `*-drops-sync` opens every document without sync
(the record test and the author test fail), `*-forces-sync` opens every document with it (the
sync-off test fails), and `*-drops-author` applies every change without its author (the author
test fails because the records are written). `native-*` is the native engine the Kotlin and .NET wrappers and the
viewer-host tests run on; `web-*` is the browser's: its engine contract over the TypeScript
engine, and `documentSync` for the author.
"""
import sys

NATIVE = 'crates/epdf-viewer-host/src/native_engine.rs'
NATIVE_LINE = 'let sync = option("sync") == Some(Value::Bool(true));'
WEB = 'crates/epdf-web/src/engine.rs'
WEB_LINE = 'fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {'

CORE_WASM = 'packages/core-wasm/src/sync.ts'

MUTANTS = {
    'native-drops-author': (NATIVE, 'let author = member("author");', 'let author = member("author").filter(|_| false);'),
    'web-drops-author': (CORE_WASM, "options === undefined ? [change] : [change, options]", "[change]"),
    'native-drops-sync': (NATIVE, NATIVE_LINE, 'let sync = option("sync") == Some(Value::Bool(true)) && false;'),
    'native-forces-sync': (NATIVE, NATIVE_LINE, 'let sync = option("sync") == Some(Value::Bool(true)) || true;'),
    'web-drops-sync': (WEB, WEB_LINE, WEB_LINE + '\n        let options = Some(options.map_or_else(|| serde_json::json!({}), |mut o| { o["sync"] = Value::Bool(false); o }));'),
    'web-forces-sync': (WEB, WEB_LINE, WEB_LINE + '\n        let options = Some(options.map_or_else(|| serde_json::json!({}), |mut o| { o["sync"] = Value::Bool(true); o }));'),
}

checkout, mutant = sys.argv[1], sys.argv[2]
path, old, new = MUTANTS[mutant]
full = f'{checkout}/{path}'
text = open(full).read()
if text.count(old) != 1:
    sys.exit(f'{mutant}: {old!r} is not in {path} once')
open(full, 'w').write(text.replace(old, new))
print(f'{mutant}: {path}')
