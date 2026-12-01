#!/usr/bin/env python3
"""CU-C9c-swift (2026-11-30): the Swift rows of the final table, one column
per log directory of swift-tests.sh. A cell is EmbedPDFTests, EmbedPDFModelsTests,
EmbedPDFUITests: each swift-testing run's count, with "of N" on the UI run when
it passed and the failing tests named when one failed. On these runs the order
in a log is EmbedPDFUITests, then on iOS sometimes EmbedPDFBindingsSmokeTests
(2 tests, noted as an extra run), then EmbedPDFTests, EmbedPDFModelsTests.

    rows.py <label>=<log dir>...
"""
import pathlib
import re
import sys

run = re.compile(r'^([✔✘]) Test run with (\d+) tests? in \d+ suites? (passed|failed)')
fail = re.compile(r'^✘ Test (\S+?)\(.*\) failed')
names = {'ios': 'iOS simulator', 'macos-arm64': 'macOS arm64', 'macos-x86_64': 'macOS x86_64'}
columns = [arg.split('=', 1) for arg in sys.argv[1:]]


def cell(path):
    runs, failed = [], []
    for line in path.read_text(errors='replace').splitlines():
        if m := run.match(line):
            runs.append((int(m[2]), m[3]))
        elif m := fail.match(line):
            failed.append(m[1])
    if len(runs) < 3:
        return f'{len(runs)} runs found'
    (ui, ui_ok), extra, ((tests, tests_ok), (models, models_ok)) = runs[0], runs[1:-2], runs[-2:]
    text = f'{tests}, {models}, {ui} of {ui}' if ui_ok == 'passed' else f'{tests}, {models}, {ui}'
    text += ''.join(f' (extra run: {n} {ok})' for n, ok in extra)
    if failed or 'failed' in (ui_ok, tests_ok, models_ok):
        text += '; failing: ' + (', '.join(f'`{f}`' for f in failed) or 'see log')
    return text


print('| Destination | ' + ' | '.join(label for label, _ in columns) + ' |')
print('|---' * (len(columns) + 1) + '|')
for stem, name in names.items():
    print(f'| {name} | ' + ' | '.join(cell(pathlib.Path(d) / f'{stem}.log') for _, d in columns) + ' |')
