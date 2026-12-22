#!/usr/bin/env python3
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/mutate.py, unchanged but for this line.
"""CU-C9 (2026-12-14): the mutants the Swift sync tests are proved RED against, after
../cu-c8/mutate.py. Each is in the Swift wrapper, so one framework serves every run.

usage: mutate.py <checkout> <mutant>   applies one mutant in place and prints the files it changed;
`git checkout -- <file>...` undoes it. `mutate.py --list` prints the names.
"""
import sys

SOURCES = 'platforms/apple/EmbedPDF/Sources/EmbedPDF/'
SYNC, VIEWER = SOURCES + 'Sync.swift', SOURCES + 'PDFViewer.swift'
BYTES = 'openDocument(bytes: data, options: OpenDocumentOptions(name: name, password: password, activate: activate, sync: sync, annotationNamePrefix: annotationNamePrefix))'
CATCH = 'PDFError.swift'
KERNEL = 'self.code = code.map(Code.init(rawValue:)) ?? .operationFailed'

MUTANTS = {
    'drops-sync': (VIEWER, BYTES, BYTES.replace('sync: sync', 'sync: false')),
    'forces-sync': (VIEWER, BYTES, BYTES.replace('sync: sync', 'sync: true')),
    'drops-prefix': (VIEWER, BYTES, BYTES.replace('annotationNamePrefix: annotationNamePrefix', 'annotationNamePrefix: nil')),
    'drops-author': (SYNC, 'SyncApplyOptions(author: author, origin: origin)', 'SyncApplyOptions(author: nil, origin: origin)'),
    'drops-origin': (SYNC, 'SyncApplyOptions(author: author, origin: origin)', 'SyncApplyOptions(author: author, origin: nil)'),
    'never-ends': (SYNC, 'func onEnd() { continuation.finish() }', 'func onEnd() {}'),
    'empty-snapshot': (SYNC, 'snapshot: snapshot, options: options',
                       'snapshot: SyncSnapshot(base: snapshot.base, records: [], resources: [:]), options: options'),
    'hides-reasons': (SOURCES + CATCH, KERNEL,
                      'self.code = code.map(Code.init(rawValue:)).map { $0 == .otherVersion || $0 == .needsNewBase ? .conflict : $0 } ?? .operationFailed'),
    'ignores-cancel': (SYNC, 'change: change, options: options, cancel: token)', 'change: change, options: options, cancel: CancelToken())'),
}

if sys.argv[1] == '--list':
    print(' '.join(MUTANTS))
    sys.exit()
path, old, new = MUTANTS[sys.argv[2]]
full = f'{sys.argv[1]}/{path}'
text = open(full).read()
if text.count(old) != 1:
    sys.exit(f'{sys.argv[2]}: {old!r} is not in {path} once')
open(full, 'w').write(text.replace(old, new))
print(f'{sys.argv[2]}: {path}')
