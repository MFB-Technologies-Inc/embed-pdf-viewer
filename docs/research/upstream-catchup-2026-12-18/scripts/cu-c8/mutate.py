#!/usr/bin/env python3
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/mutate.py, unchanged but for this line.
"""CU-C8 (2026-12-14): the mutants the wrapper tests are proved RED against (CU-C8-D3).

usage: mutate.py <checkout> <mutant>   applies one mutant in place and prints the files it changed;
`git checkout -- <file>...` undoes it.

Each mutant changes what an engine does with the open option `sync`, so the three tests fail
for what they check, not for a missing API: `*-drops-sync` opens every document without sync
(the record test and the author test fail), `*-forces-sync` opens every document with it (the
sync-off test fails), and `*-drops-author` applies every change without its author (the author
test fails because the records are written). `native-*` is the native engine the Kotlin and .NET wrappers and the
viewer-host tests run on; `web-*` is the browser's: its engine contract over the TypeScript
engine, and `documentSync` for the author.

Fix round 1 adds mutants of several edits, each edit failing other tests: `*-wrapper-gaps` applies a
snapshot without its records, opens without `annotationNamePrefix`, hides the reasons
`other-version` and `needs-new-base`, and drops `origin`. `*-drops-origin` drops it in the wrapper
itself, `*-never-ends` never hears of the close, `*-null-author` takes a null author as the trusted
restore, and `web-never-aborts` ignores an abort.
"""
import sys

NATIVE = 'crates/epdf-viewer-host/src/native_engine.rs'
NATIVE_LINE = 'let sync = option("sync") == Some(Value::Bool(true));'
WEB = 'crates/epdf-web/src/engine.rs'
WEB_LINE = 'fn open(&self, input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {'

CORE_WASM = 'packages/core-wasm/src/sync.ts'
HOST_SYNC = 'crates/epdf-viewer-host/src/sync.rs'
EXPORTS = 'crates/epdf-web/src/exports.rs'
KOTLIN = 'platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Sync.kt'
DOTNET = 'platforms/dotnet/EmbedPDF.Viewer/Sync.cs'
APPLY_ARGS = "options === undefined ? [change] : [change, options]"

MUTANTS = {
    'native-drops-author': (NATIVE, 'let author = member("author");', 'let author = member("author").filter(|_| false);'),
    'web-drops-author': (CORE_WASM, APPLY_ARGS, "[change]"),
    'native-drops-sync': (NATIVE, NATIVE_LINE, 'let sync = option("sync") == Some(Value::Bool(true)) && false;'),
    'native-forces-sync': (NATIVE, NATIVE_LINE, 'let sync = option("sync") == Some(Value::Bool(true)) || true;'),
    'web-drops-sync': (WEB, WEB_LINE, WEB_LINE + '\n        let options = Some(options.map_or_else(|| serde_json::json!({}), |mut o| { o["sync"] = Value::Bool(false); o }));'),
    'web-forces-sync': (WEB, WEB_LINE, WEB_LINE + '\n        let options = Some(options.map_or_else(|| serde_json::json!({}), |mut o| { o["sync"] = Value::Bool(true); o }));'),
    'native-wrapper-gaps': [
        (HOST_SYNC, 'Ok(vec![snapshot_in(&snapshot)?, options_in(&options)])',
         '{ let mut s = snapshot_in(&snapshot)?; s["records"] = json!([]); Ok(vec![s, options_in(&options)]) }'),
        (NATIVE, 'let prefix = option("annotationNamePrefix");', 'let prefix = option("annotationNamePrefix").filter(|_| false);'),
        (HOST_SYNC, '.filter(|r| REASONS.contains(r))', '.filter(|r| REASONS[..1].contains(r))'),
        (HOST_SYNC, 'value["origin"] = Value::Object(o);', 'let _ = o;'),
    ],
    'native-never-ends': (HOST_SYNC, 'closed.abort(Error::new("the document closed"));', 'let _ = &closed;'),
    'web-wrapper-gaps': [
        (CORE_WASM, APPLY_ARGS, "[{ ...change, records: 'opId' in change ? change.records : [] }]"),
        (CORE_WASM, 'return wire.promise(id) as AbortableCall<T>;',
         'return wire.promise(id).catch((e) => { if (e.details?.reason !== "sync-disabled") delete e.details; throw e; }) as AbortableCall<T>;'),
        (WEB, WEB_LINE, WEB_LINE + '\n        let options = options.map(|mut o| { o.as_object_mut().map(|o| o.remove("annotationNamePrefix")); o });'),
    ],
    'web-never-ends': (EXPORTS, 'let off = subscriptions.upgrade().and_then(|s| s.borrow_mut().remove(&id));',
                       'let off = subscriptions.upgrade().and_then(|_| None::<Unsubscribe>);'),
    'web-null-author': (CORE_WASM, "'author' in options && !options.author", "false && 'author' in options"),
    'web-never-aborts': (CORE_WASM, 'return wire.promise(id) as AbortableCall<T>;',
                         'return Object.assign(wire.promise(id), { abort: () => {} }) as AbortableCall<T>;'),
    'kotlin-drops-origin': (KOTLIN, 'SyncApplyOptions(author = author, origin = origin)', 'SyncApplyOptions(author = author, origin = null)'),
    'kotlin-null-author': (KOTLIN, 'Objects.requireNonNull(author, "author")', 'author'),
    'dotnet-drops-origin': (DOTNET, 'o.Origin is { } g ?', 'o.Origin is { } g && g.At == "never" ?'),
    'dotnet-null-author': (DOTNET, 'ArgumentNullException.ThrowIfNull(value, nameof(Author));', ''),
}

checkout, mutant = sys.argv[1], sys.argv[2]
edits = MUTANTS[mutant]
changed = []
for path, old, new in edits if isinstance(edits, list) else [edits]:
    full = f'{checkout}/{path}'
    text = open(full).read()
    if text.count(old) != 1:
        sys.exit(f'{mutant}: {old!r} is not in {path} once')
    open(full, 'w').write(text.replace(old, new))
    if path not in changed:
        changed.append(path)
print(f'{mutant}: {" ".join(changed)}')
