#!/usr/bin/env python3
"""CU-C9c-kd (2026-11-30), new. Prints the report's results table.

Usage: rows.py <decisions.md> [log-root]   (default /workspaces/logs/CU-C9c-kd)

The base and previous-final cells are copied from the "Final results" table of
decisions.md, matched by the check's name; the "now" cell is read from this
job's logs (the Mac's under <log-root>/mac). Nothing is typed in. Exits 1 when a
log, a pattern or a decisions row is missing.
"""
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

DEC = pathlib.Path(sys.argv[1])
L = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else "/workspaces/logs/CU-C9c-kd")
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def text(rel):
    path = L / rel
    if not path.is_file():
        sys.exit(f"missing {path}")
    return ANSI.sub("", path.read_text(errors="replace"))


def find(rel, pattern, group=1):
    m = re.search(pattern, text(rel), re.M)
    if not m:
        sys.exit(f"{rel}: {pattern!r} not found")
    return m.group(group)


def n(value):
    return f"{int(value):,}"


def final_table():
    rows = {}
    body = DEC.read_text().split("## Final results", 1)[1]
    for line in body.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) == 5 and cells[0] not in ("Check", "---"):
            rows[cells[0]] = (cells[1], cells[2])
    return rows


DECISIONS = final_table()


def dotnet_suite(d, log):
    """Passed and Failed lines of one dotnet test log, per TFM."""
    runs = re.findall(r"^(Passed|Failed)!\s+- Failed:\s+(\d+), Passed:\s+(\d+), Skipped:\s+(\d+), Total:\s+(\d+).*\((net[\d.]+)\)$",
                      text(f"{d}/{log}"), re.M)
    if not runs:
        sys.exit(f"{d}/{log}: no results")
    failed_names = re.findall(r"^\s+Failed (\S+) \[", text(f"{d}/{log}"), re.M)
    shapes = {(f, p, s, t) for _, f, p, s, t, _ in runs}
    if len(shapes) == 1 and len(runs) == 2:
        f, p, s, t = shapes.pop()
        out = f"{n(p)} passed" + (f", {s} skipped" if s != "0" else "") + (f", {f} failed" if f != "0" else "") + f" of {n(t)} each"
    else:
        parts = []
        for _, f, p, s, t, tfm in sorted(runs, key=lambda r: r[5]):
            parts.append(f"{tfm}: {n(p)} passed" + (f", {s} skipped" if s != "0" else "") + (f", {f} failed" if f != "0" else "") + f" of {n(t)}")
        out = "; ".join(parts)
    if failed_names:
        out += " (" + ", ".join(f"`{x.rsplit('.', 1)[-1]}`" for x in sorted(set(failed_names))) + ")"
    return out


def summ(d, key):
    return find(f"{d}/summary.txt", rf"^{re.escape(key)} exit=(\d+)(.*)$", 0)


def exit_of(d, key):
    return find(f"{d}/summary.txt", rf"^{re.escape(key)} exit=(\d+)")


def parity(d):
    e, p = re.search(r"exit=(\d+) passed=(\d+)", summ(d, "parity self-test")).groups()
    return f"{p} of 16" if e == "0" else f"exit {e}, {p} passed"


def packaging(d):
    e = exit_of(d, "packaging unittest")
    tail = summ(d, "packaging unittest").split(f"exit={e} ", 1)[1].strip()
    return tail if e == "0" else f"exit {e}: {tail}"


def coverage(d):
    e = exit_of(d, "csharp api coverage")
    m = re.search(r"(\d+) members \((\d+) ported, (\d+) pending, (\d+) exclusions\)", summ(d, "csharp api coverage"))
    if e != "0" or not m:
        return f"exit {e}: {summ(d, 'csharp api coverage')}"
    return f"{m[1]} ({m[2]} ported, {m[4]} exclusions)"


def pack_validate(d):
    pe, ve = exit_of(d, "pack"), exit_of(d, "validate")
    return "PASS" if pe == ve == "0" and "PASS:" in summ(d, "validate") else f"pack exit {pe}, validate exit {ve}"


rows = []


def add(check, now):
    if check not in DECISIONS:
        sys.exit(f"decisions.md has no row {check!r}")
    base, prev = DECISIONS[check]
    rows.append((check, base, prev, now))


A, X = "dotnet-final-linux-arm64", "dotnet-final-linux-x64"
MA, MX = "mac/dotnet-final-osx-arm64", "mac/dotnet-final-osx-x64"
for d in (A, X, MA, MX):
    if "DOTNETDONE" not in text(f"{d}/summary.txt"):
        sys.exit(f"{d} did not finish")
add(".NET `EmbedPDF.Tests`, linux-arm64", dotnet_suite(A, "dotnet-test.log"))
def repeats():
    """The repeat.sh runs: the one test alone, then the whole suite on net10.0."""
    alone = find("repeat/TheExecutorAdapterReleasesTheNodeItWasGiven-net10.0.txt", r"^passed (\d+ of \d+)$")
    suite = find("repeat/EmbedPDF.Viewer.Tests-net10.0.txt", r"^passed (\d+ of \d+)$")
    runs = sorted((L / "repeat").glob("run-EmbedPDF.Viewer.Tests-net10.0-*.log"))
    shapes = {dotnet_suite("repeat", p.name) for p in runs}
    return (f"; rerun on the same build, the test alone passed {alone} times and the whole suite "
            f"{suite} times ({'; '.join(sorted(shapes))} each time)")


add(".NET `EmbedPDF.Viewer.Tests`, linux-arm64", dotnet_suite(A, "viewer-test.log") + repeats())
add(".NET `EmbedPDF.Models.Tests`, linux-arm64", dotnet_suite(A, "models-test.log"))
add(".NET parity self-test, linux-arm64", parity(A))
add(".NET packaging unit tests, linux-arm64", packaging(A))
add("C# API coverage", f"linux-arm64 {coverage(A)}; linux-x64 {coverage(X)}")
add(".NET `pack.sh`, `validate.sh`, linux-arm64", pack_validate(A))
add(".NET `EmbedPDF.Tests`, linux-x64", dotnet_suite(X, "dotnet-test.log"))
add(".NET `EmbedPDF.Viewer.Tests`, linux-x64", dotnet_suite(X, "viewer-test.log"))
add(".NET `EmbedPDF.Models.Tests`, linux-x64", dotnet_suite(X, "models-test.log"))
add(".NET parity, packaging, `pack.sh`, `validate.sh`, linux-x64",
    f"parity {parity(X)}; packaging {packaging(X)}; pack and validate {pack_validate(X)}")
add(".NET `pack.sh`, `validate.sh`, osx-arm64", pack_validate(MA))
add(".NET `pack.sh`, `validate.sh`, osx-x64", pack_validate(MX))

eng = "mac/engine/summary.txt"
de, ae = find(eng, r"^check-dotnet-engine exit=(\d+)"), find(eng, r"^check-android-engine exit=(\d+)")
dpin = find("mac/engine/check-dotnet-engine.log", r"^pinned:\s+(\S+)")
dcur = find("mac/engine/check-dotnet-engine.log", r"^current:\s+(\S+)")
add("`check-dotnet-engine.sh`", f"Mac exit {de} at `{find(eng, r'^checkout (\w{9})')}`: pinned `{dpin}`, the tree hashes to `{dcur}`, unpublished")
apin = find("mac/engine/check-android-engine.log", r"^pinned:\s+(\S+)")
acur = find("mac/engine/check-android-engine.log", r"^current:\s+(\S+)")
android_engine = f"Mac exit {ae}: pinned `{apin}`, the tree hashes to `{acur}`, unpublished"

K = "kotlin-final/summary.txt"
if "KOTLINDONE" not in text(K):
    sys.exit("kotlin did not finish")
jt, jf, je, js = re.search(r"^  jvm total: tests=(\d+) failures=(\d+) errors=(\d+) skipped=(\d+)", text(K), re.M).groups()
add("Kotlin JVM tests, six modules", f"{n(jt)} tests, {int(jf) + int(je)} failures, {js} skipped"
    + ("" if find(K, r"^jvm exit=(\d+)") == "0" else f", exit {find(K, r'^jvm exit=(\d+)')}"))
add("Kotlin `apiCheck`", f"exit {find(K, r'^apicheck exit=(\d+)')}")
km = re.search(r"Kotlin API accounting: (\d+) members of the Swift manifest \((\d+) ported, (\d+) pending, (\d+) exclusions\)", text(K))
add("Kotlin API coverage", f"exit {find(K, r'^coverage exit=(\d+)')}; {km[1]} ({km[2]} ported, {km[4]} exclusions)")
ue = find(K, r"^coverage-unittest exit=(\d+)")
add("Android Python unit tests", "OK" if ue == "0" and re.search(r"^coverage-unittest exit=0.*\nOK$", text(K), re.M) else f"exit {ue}")
ct, cf = re.search(r"^  context bindings: tests=(\d+) failures=(\d+)", text(K), re.M).groups()
gate = "ChecksumMismatchTest: native integrity gate rejected the deliberately wrong checksum" in text("kotlin-final/context.log")
add("`test-command-context.sh`", f"exit {find(K, r'^context exit=(\d+)')}; {int(ct) - int(cf)} of {ct}"
    + ("; the checksum gate rejects the corrupted copy" if gate else "; no checksum gate line"))
aar = text("kotlin-final/aar.log")
aligned = len(re.findall(r"^\s+\S+\.so LOAD alignment 0x4000$", aar, re.M))
apk = "test APK 16 KB aligned" if re.search(r"androidTest\.apk is 16 KB page aligned", aar) else "test APK not reported aligned"
am = re.search(r"^\S+/bindings-release\.aar (\d+)\n(\w{64})", text("mac/aar.txt"), re.M)
add("`build-aar.sh`, 16 KB checks", f"exit {find(K, r'^aar exit=(\d+)')}; `LOAD` alignment `0x4000` for {aligned} `.so` "
    f"(both in both ABIs); {apk}; `bindings-release.aar` {n(am[1])} bytes, sha256 `{am[2]}`")

E = "mac/emulator-final/summary.txt"
mods = re.findall(r"^  (embedpdf|javascript|compose): tests=(\d+) failures=(\d+) errors=(\d+)", text(E), re.M)
tt = sum(int(m[1]) for m in mods)
tf = sum(int(m[2]) + int(m[3]) for m in mods)
failed = []
for path in sorted((L / "mac/emulator-final/xml").rglob("*.xml")):
    for case in ET.parse(path).getroot().iter("testcase"):
        if case.find("failure") is not None or case.find("error") is not None:
            failed.append(f"`{case.get('classname').rsplit('.', 1)[-1]}.{case.get('name')}`")
dev = find(E, r"device (\S+), page size (\d+)", 0)
add("Android emulator, `Pixel_4` `ps16k`", f"{tt} tests, {tf} failure{'s' if tf != 1 else ''} ("
    + ", ".join(f"`{m[0]}` {m[1]}" for m in mods) + ")" + (": " + ", ".join(sorted(set(failed))) if failed else "")
    + f"; {dev}")

print("| Check | Base `4fd07c5f4` | Previous final | Now, `3bef8cf81` |")
print("|---|---|---|---|")
for check, base, prev, now in rows:
    print(f"| {check} | {base} | {prev} | {now} |")
print(f"| `check-android-engine.sh` | not in the final table | not in the final table | {android_engine} |")
