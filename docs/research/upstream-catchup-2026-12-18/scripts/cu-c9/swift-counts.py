#!/usr/bin/env python3
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/swift-counts.py, unchanged but for this line.
"""CU-C8 (2026-12-07), copied unchanged from ../../../upstream-catchup-2026-12-01/scripts/cu-c8/swift-counts.py. CU-C9 (2026-11-30): one line per xcodebuild log of swift-tests.sh: each
swift-testing run's test count and outcome, in the order they appear, then
the failing tests. On these runs the order is EmbedPDFUITests,
EmbedPDFBindingsSmokeTests (iOS only), EmbedPDFTests, EmbedPDFModelsTests;
the targets are told apart by count, so read the counts against a log.

    swift-counts.py <log dir>...
"""
import pathlib
import re
import sys

run = re.compile(r'^[✔✘] Test run with (\d+) tests? in \d+ suites? (passed|failed) after [\d.]+ seconds(?: with (\d+) issues?)?')
fail = re.compile(r'^✘ Test (\S+?)\(.*\) failed')
for directory in sys.argv[1:]:
    for log in sorted(pathlib.Path(directory).glob('*.log')):
        runs, failed = [], []
        for line in log.read_text(errors='replace').splitlines():
            if m := run.match(line):
                runs.append(f'{m[1]} {m[2]}' + (f' ({m[3]} issues)' if m[3] else ''))
            elif m := fail.match(line):
                failed.append(m[1])
        print(f'{directory}/{log.stem}: ' + '; '.join(runs) + (f'; failing: {", ".join(failed)}' if failed else ''))
