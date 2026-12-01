#!/usr/bin/env python3
"""Build the final results table for decisions.md from the job reports.

Usage: final-table.py [reports-dir]

Every cell comes from a results table in reports/CU-C<n>.md: the row is found
by the text its first cell starts with, and the cell is copied, or cut to the
part a pattern names. Nothing is typed in by hand. Exits 1 if a row, a column
or a pattern is missing, so a report edit that moves a number breaks the table
loudly.
"""
import pathlib
import re
import sys

REPORTS = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else
                       pathlib.Path(__file__).resolve().parent.parent / "reports")


def split_row(line):
    cells, cur, i = [], "", 0
    body = line.strip()[1:-1]
    while i < len(body):
        if body[i] == "\\" and i + 1 < len(body) and body[i + 1] == "|":
            cur += "\\|"
            i += 2
            continue
        if body[i] == "|":
            cells.append(cur.strip())
            cur = ""
        else:
            cur += body[i]
        i += 1
    cells.append(cur.strip())
    return cells


def tables(report):
    """Yield (header, rows) for every table in a report."""
    lines = (REPORTS / f"{report}.md").read_text().splitlines()
    i = 0
    while i < len(lines):
        if lines[i].startswith("|") and i + 1 < len(lines) and lines[i + 1].startswith("|---"):
            header = split_row(lines[i])
            rows, j = [], i + 2
            while j < len(lines) and lines[j].startswith("|"):
                rows.append(split_row(lines[j]))
                j += 1
            yield header, rows
            i = j
        else:
            i += 1


def cell(report, key, column, pattern=None):
    """The cell in `column` (header starts with it) of the row whose first cell starts with `key`."""
    for header, rows in tables(report):
        cols = [n for n, h in enumerate(header) if h.startswith(column)]
        if not cols:
            continue
        for row in rows:
            if row[0].startswith(key):
                value = row[cols[0]]
                if pattern:
                    m = re.search(pattern, value)
                    if not m:
                        sys.exit(f"{report}: pattern {pattern!r} not in {value!r}")
                    value = "".join(m.groups()) if m.groups() else m.group(0)
                return value
    sys.exit(f"{report}: no row starting {key!r} with column {column!r}")


C7_BASE, C7_NOW = "Start", "Now"
C8_BASE, C8_NOW = "Base", "Now"
C9_BASE, C9_NOW = "Base", "Head"


def c7(key, base_pat=None, now_pat=None):
    return (cell("CU-C7", key, C7_BASE, base_pat), cell("CU-C7", key, C7_NOW, now_pat))


def c8(key, base_pat=None, now_pat=None):
    base = cell("CU-C8", key, C8_BASE, base_pat) if base_pat != "" else ""
    return (base, cell("CU-C8", key, C8_NOW, now_pat))


def c9(key):
    return (cell("CU-C9", key, C9_BASE), cell("CU-C9", key, C9_NOW))


X64 = "`dotnet test`, parity, packaging"
ROWS = [
    # (check, (base, final), job, receipts)
    ("`cargo test --workspace --no-fail-fast`",
     (cell("CU-C7", "`cargo test --workspace", C7_BASE),
      cell("CU-C8", "`cargo test --workspace", C8_NOW)),
     "CU-C8 (`c7c9f500b`)", "CU-C2, CU-C7, CU-C8"),
    ("`cargo +1.100.0 clippy --workspace --all-targets`",
     c7("`cargo +1.100.0 clippy"), "CU-C7 (`81ce0a512`)", "CU-C7"),
    ("`fmt --check` and `clippy` on CU-C8's touched crates",
     c8("`cargo +1.100.0 fmt", base_pat=""), "CU-C8", "CU-C8"),
    ("engine `:check` scripts", c7("engine `:check`"), "CU-C7", "CU-C2, CU-C7"),
    ("plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck`",
     c7("plugin `vectors:check`"), "CU-C7", "CU-C2, CU-C7"),
    ("plugin `replay:check`", c7("plugin `replay:check`"), "CU-C7", "CU-C7"),
    ("plugin evidence tests", c7("plugin evidence"), "CU-C7", "CU-C3, CU-C7"),
    ("TS `turbo run test` over `packages/**`, `--force`",
     c7("TS `turbo run test`"), "CU-C7 (`3cad9f3a5`)", "CU-C2, CU-C7"),
    ("Rust-core `wasm32-eh` payload", c7("Rust-core `wasm32-eh`"), "CU-C7", "CU-C7"),
    ("`verify-rust-core.mjs`", c7("`verify-rust-core.mjs`"), "CU-C7", "CU-C7"),
    ("Rust-core plain `wasm32` payload", c7("Rust-core plain `wasm32`"), "CU-C7", "CU-C7"),
    ("`core-wasm` vitest", c7("`core-wasm` vitest"), "CU-C7", "CU-C7"),
    ("`core-wasm` `test:gc`", c7("`core-wasm` `test:gc`"), "CU-C7", "CU-C7"),
    ("`core-wasm` `typecheck`", c7("`core-wasm` `typecheck`"), "CU-C7", "CU-C7"),
    ("`epdf-web` wasm tests",
     (cell("CU-C7", "`epdf-web` wasm tests", C7_BASE),
      cell("CU-C8", "`epdf-web` wasm tests", C8_NOW)),
     "CU-C8", "CU-C7, CU-C8"),
    ("`epdf-node` addon", c7("`epdf-node` addon"), "CU-C7", "CU-C7"),
    ("`rust-viewer-bundle` `build:all`", c7("`rust-viewer-bundle` `build:all`"), "CU-C7", "CU-C7"),
    ("`rust-viewer-bundle` `typecheck`", c7("`rust-viewer-bundle` `typecheck`"), "CU-C7", "CU-C7"),
    ("`rust-coverage:check`", c7("`rust-coverage:check`"), "CU-C7 (`4f0ef3ad6`)", "CU-C7"),
    ("Rust viewer UI checks", c7("Rust viewer UI checks"), "CU-C7", "CU-C7"),
    (".NET `EmbedPDF.Tests`, linux-arm64", c8("`dotnet test` `EmbedPDF.Tests`"), "CU-C8", "CU-C8"),
    (".NET `EmbedPDF.Viewer.Tests`, linux-arm64", c8("`dotnet test` `EmbedPDF.Viewer.Tests`"),
     "CU-C8", "CU-C8"),
    (".NET `EmbedPDF.Models.Tests`, linux-arm64", c8("`dotnet test` `EmbedPDF.Models.Tests`"),
     "CU-C8", "CU-C8"),
    (".NET parity self-test, linux-arm64", c8("parity self-test"), "CU-C8", "CU-C8"),
    (".NET packaging unit tests, linux-arm64", c8("packaging unit tests"), "CU-C8", "CU-C8"),
    ("C# API coverage", c8("C# API coverage", now_pat=r"^[^;]*"), "CU-C8 (`d5a4e55b0`)", "CU-C8"),
    (".NET `pack.sh`, `validate.sh`, linux-arm64", c8("`pack.sh`, `validate.sh` linux-arm64"),
     "CU-C8", "CU-C8"),
    (".NET `EmbedPDF.Tests`, linux-x64",
     ("", cell("CU-C8", X64, C8_NOW, r"`EmbedPDF\.Tests` [^;]*")), "CU-C8", "CU-C8"),
    (".NET `EmbedPDF.Viewer.Tests`, linux-x64",
     (cell("CU-C8", X64, C8_BASE), cell("CU-C8", X64, C8_NOW, r"`Viewer\.Tests` [^;]*")),
     "CU-C8", "CU-C8"),
    (".NET `EmbedPDF.Models.Tests`, linux-x64",
     ("", cell("CU-C8", X64, C8_NOW, r"`Models\.Tests` [^;]*")), "CU-C8", "CU-C8"),
    (".NET parity, packaging, `pack.sh`, `validate.sh`, linux-x64",
     ("", cell("CU-C8", X64, C8_NOW, r"(parity 16 of 16).*?(; packaging.*)$")), "CU-C8", "CU-C8"),
    (".NET `pack.sh`, `validate.sh`, osx-arm64", c8("`pack.sh`, `validate.sh` osx-arm64", base_pat=""),
     "CU-C8", "CU-C8"),
    (".NET `pack.sh`, `validate.sh`, osx-x64", c8("`pack.sh`, `validate.sh` osx-x64", base_pat=""),
     "CU-C8", "CU-C8"),
    ("`check-dotnet-engine.sh`", c8("`check-dotnet-engine.sh`"), "CU-C8 (`d5a4e55b0`)", "CU-C8"),
    (".NET win-x64", c8("win-x64"), "", "CU-C8"),
    ("Kotlin JVM tests, six modules", c8("Gradle JVM tests"), "CU-C8", "CU-C8"),
    ("Kotlin `apiCheck`", c8("`apiCheck`"), "CU-C8", "CU-C8"),
    ("Kotlin API coverage", c8("Kotlin API coverage"), "CU-C8", "CU-C8"),
    ("Android Python unit tests", c8("Android Python unit tests"), "CU-C8", "CU-C8"),
    ("`test-command-context.sh`", c8("`test-command-context.sh`"), "CU-C8", "CU-C8"),
    ("`build-aar.sh`, 16 KB checks", c8("`build-aar.sh`"), "CU-C8", "CU-C8"),
    ("Android emulator, `Pixel_4` `ps16k`", c8("`connectedDebugAndroidTest`"), "CU-C8", "CU-C8"),
    ("`check-swift-api-coverage.py`", c9("`check-swift-api-coverage.py`"),
     "CU-C9 (`a47b03f3f`)", "CU-C9"),
    ("Swift, iOS simulator", c9("iOS simulator"), "CU-C9 (`a47b03f3f`)", "CU-C9"),
    ("Swift, macOS arm64", c9("macOS arm64"), "CU-C9 (`a47b03f3f`)", "CU-C9"),
    ("Swift, macOS x86_64", c9("macOS x86_64"), "CU-C9 (`a47b03f3f`)", "CU-C9"),
]


def link(reports):
    return ", ".join(f"[{r}](reports/{r}.md)" for r in reports.split(", "))


print("| Check | Base `4fd07c5f4` | Final | Measured by | Receipt |")
print("|---|---|---|---|---|")
for check, (base, final), job, receipts in ROWS:
    print(f"| {check} | {base or 'not run'} | {final} | {job or 'none'} | {link(receipts)} |")
