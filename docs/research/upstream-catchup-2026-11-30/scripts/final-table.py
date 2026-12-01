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
C9B_NOW = "Final"
C9B = "CU-C9b (`b5f518b9b`)"


def c7(key, base_pat=None, now_pat=None):
    return (cell("CU-C7", key, C7_BASE, base_pat), cell("CU-C7", key, C7_NOW, now_pat))


def c8(key, base_pat=None, now_pat=None):
    base = cell("CU-C8", key, C8_BASE, base_pat) if base_pat != "" else ""
    return (base, cell("CU-C8", key, C8_NOW, now_pat))


def c9(key):
    return (cell("CU-C9", key, C9_BASE), cell("CU-C9", key, C9_NOW))


def c9b(key, base_report="CU-C7", base_column=C7_BASE):
    """A row CU-C9b reran: its base as `base_report` gives it, its final from CU-C9b."""
    return (cell(base_report, key, base_column), cell("CU-C9b", key, C9B_NOW))


X64 = "`dotnet test`, parity, packaging"
ROWS = [
    # (check, (base, final), job, receipts)
    ("`cargo test --workspace --no-fail-fast`", c9b("`cargo test --workspace"),
     C9B, "CU-C2, CU-C7, CU-C9b"),
    ("`cargo +1.100.0 clippy --workspace --all-targets`", c9b("`cargo +1.100.0 clippy"),
     C9B, "CU-C7, CU-C9b"),
    ("`cargo +1.100.0 fmt --all --check`",
     (cell("CU-C9b", "`cargo +1.100.0 fmt", C9B_NOW, r"\(at `[0-9a-f]+`: (exit \d+, \d+ hunks)\)$"),
      cell("CU-C9b", "`cargo +1.100.0 fmt", C9B_NOW, r"^(.*) \(at ")),
     C9B, "CU-C9b"),
    ("`fmt --check` and `clippy` on CU-C8's touched crates",
     c8("`cargo +1.100.0 fmt", base_pat=""), "CU-C8", "CU-C8"),
    ("engine `:check` scripts", c9b("engine `:check`"), C9B, "CU-C2, CU-C7, CU-C9b"),
    ("plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck`",
     c9b("plugin `vectors:check`"), C9B, "CU-C2, CU-C7, CU-C9b"),
    ("plugin `replay:check`", c9b("plugin `replay:check`"), C9B, "CU-C7, CU-C9b"),
    ("plugin evidence tests", c9b("plugin evidence"), C9B, "CU-C3, CU-C7, CU-C9b"),
    ("TS `turbo run test` over `packages/**`, `--force`",
     c7("TS `turbo run test`"), "CU-C7 (`3cad9f3a5`)", "CU-C2, CU-C7"),
    ("Rust-core `wasm32-eh` payload", c9b("Rust-core `wasm32-eh`"), C9B, "CU-C7, CU-C9b"),
    ("`verify-rust-core.mjs`", c9b("`verify-rust-core.mjs`"), C9B, "CU-C7, CU-C9b"),
    ("Rust-core plain `wasm32` payload", c9b("Rust-core plain `wasm32`"), C9B, "CU-C7, CU-C9b"),
    ("`core-wasm` vitest", c9b("`core-wasm` vitest"), C9B, "CU-C7, CU-C9b"),
    ("`core-wasm` `test:gc`", c9b("`core-wasm` `test:gc`"), C9B, "CU-C7, CU-C9b"),
    ("`core-wasm` `typecheck`", c9b("`core-wasm` `typecheck`"), C9B, "CU-C7, CU-C9b"),
    ("`epdf-web` wasm tests", c9b("`epdf-web` wasm tests"), C9B, "CU-C7, CU-C8, CU-C9b"),
    ("`epdf-node` addon", c9b("`epdf-node` addon"), C9B, "CU-C7, CU-C9b"),
    ("`rust-viewer-bundle` `build:all`", c9b("`rust-viewer-bundle` `build:all`"), C9B,
     "CU-C7, CU-C9b"),
    ("`rust-viewer-bundle` `typecheck`", c9b("`rust-viewer-bundle` `typecheck`"), C9B,
     "CU-C7, CU-C9b"),
    ("`rust-coverage:check`", c9b("`rust-coverage:check`"), "CU-C9b (`5783cbc9a`)",
     "CU-C7, CU-C9b"),
    ("Rust viewer UI checks", c9b("Rust viewer UI checks"), C9B, "CU-C7, CU-C9b"),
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
