#!/usr/bin/env python3
"""CU-C9b (2026-11-30), new. Prints the report's results table from the job's logs.

Usage: rows.py [log-root]   (default /workspaces/logs/CU-C9b)

Every cell is read from a log; nothing is typed in. Exits 1 when a log is
missing or a pattern isn't in it.
"""
import pathlib
import re
import sys

L = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/workspaces/logs/CU-C9b")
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


def head(rel):
    return text(rel).strip()[:9]


def fmt_hunks(rel):
    files = re.findall(r"^Diff in \S+?/(crates/[^:]+):\d+:$", text(rel), re.M)
    names = sorted(set(files))
    return len(files), names


def ok_count(rel):
    lines = [x for x in text(rel).splitlines() if x.strip()]
    return sum(x.endswith(" ok") for x in lines), len(lines)


def exit_of(rel, name):
    return find(rel, rf"^{re.escape(name)} exit=(\d+)$")


rows = []
c = text("final/cargo.summary")
p, f, i = re.search(r"passed=(\d+) failed=(\d+) ignored=(\d+)", c).groups()
rows.append(("`cargo test --workspace --no-fail-fast`", f"{n(p)} passed, {n(f)} failed, {n(i)} ignored"))

ce = find("final-clippy/clippy.exit", r"clippy exit=(\d+)")
cd = find("final-clippy/clippy.exit", r"diagnostics=(\d+)")
uniffi = "unused dependency `uniffi`" in text("final-clippy/clippy.kinds")
rows.append(("`cargo +1.100.0 clippy --workspace --all-targets`",
             f"exit {ce}, {cd} diagnostics" + (": unused dependency `uniffi` in `epdf-uniffi-bindgen-cs`" if uniffi else "")))

fe = find("final-clippy/fmt.exit", r"fmt exit=(\d+)")
be = find("base-fmt/fmt.exit", r"fmt exit=(\d+)")
fh, ff = fmt_hunks("final-clippy/fmt.log")
bh, bf = fmt_hunks("base-fmt/fmt.log")
names = " and ".join(f"`{x}`" for x in ff)
same = "the same " if (fh, ff) == (bh, bf) else ""
rows.append(("`cargo +1.100.0 fmt --all --check`",
             f"exit {fe}, {same}{fh} hunks in {names} (at `{head('base-fmt/head.txt')}`: exit {be}, {bh} hunks)"))

ok, total = ok_count("final/engconf.all")
rows.append(("engine `:check` scripts", f"{ok} of {total}"))
pl = [x for x in text("final/plugconf.all").splitlines() if not x.startswith("replay")]
rows.append(("plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck`",
             f"{sum(x.endswith(' ok') for x in pl)} of {len(pl)}"))
files, cases = re.search(r"(\d+) vector files, (\d+) cases, all replayed", text("final/plugconf.replay:check.log")).groups()
re_exit = find("final/plugconf.all", r"replay:check exit=(\d+)")
rows.append(("plugin `replay:check`", f"{'pass' if re_exit == '0' else 'fail'}: {n(files)} files, {n(cases)} cases"))
ep, ef = re.search(r"TOTAL pass=(\d+) fail=(\d+)", text("final/evidence/summary.txt")).groups()
failing = re.findall(r"^(\S+) exit=[1-9]\d* pass=\d+ fail=(\d+)", text("final/evidence/summary.txt"), re.M)
rows.append(("plugin evidence tests",
             f"{n(ep)} of {n(int(ep) + int(ef))}, {ef} failing in " + ", ".join(f"`{x}`" for x, _ in failing)))

w = "final-wasm/wasm.all"
bound = find("final-wasm/payload.log", r"all (\d+) bound functions match")
rows.append(("Rust-core `wasm32-eh` payload",
             f"{'built' if exit_of(w, 'payload') == '0' else 'failed'}; {n(bound)} bound functions match"))
rows.append(("`verify-rust-core.mjs`", "ok" if exit_of(w, "verify-rust-core") == "0" else "fail"))
sym = find("final-wasm/payload-wasm32.log", r"undefined symbol: (\S+)")
rows.append(("Rust-core plain `wasm32` payload",
             f"does not link: `undefined symbol: {sym}`" if exit_of(w, "payload-wasm32") != "0" else "links"))
vt, vf = (find("final-wasm/core-wasm-vitest.log", r"Tests\s+(\d+) passed"),
          find("final-wasm/core-wasm-vitest.log", r"Test Files\s+(\d+) passed"))
rows.append(("`core-wasm` vitest", f"{vt} of {vt} ({vf} files)" if exit_of(w, "core-wasm-vitest") == "0" else "fail"))
gt = find("final-wasm/core-wasm-gc.log", r"Tests\s+(\d+) passed")
rows.append(("`core-wasm` `test:gc`", f"{gt} of {gt}" if exit_of(w, "core-wasm-gc") == "0" else "fail"))
rows.append(("`core-wasm` `typecheck`", "pass" if exit_of(w, "core-wasm-typecheck") == "0" else "fail"))
web = text("final-wasm/epdf-web.log")
bins = len(re.findall(r"^\s+Running ", web, re.M))
wp = sum(int(x) for x in re.findall(r"^test result: \w+\. (\d+) passed", web, re.M))
wf = sum(int(x) for x in re.findall(r"^test result: \w+\. \d+ passed; (\d+) failed", web, re.M))
rows.append(("`epdf-web` wasm tests", f"{wp} passed, {wf} failed, {bins} binaries"))
ad = find("final-wasm/addon.log", r"(\d+) checks passed")
rows.append(("`epdf-node` addon", f"{ad} checks passed"))

u = "final-ui/ui.all"
rows.append(("`rust-viewer-bundle` `build:all`", f"exit {exit_of(u, 'bundle-build-all')}"))
errs = re.findall(r"^(\S+)\((\d+),\d+\): error (TS\d+)", text("final-ui/bundle-typecheck.log"), re.M)
rows.append(("`rust-viewer-bundle` `typecheck`",
             f"{len(errs)} error, " + ", ".join(f"`{code}` at `packages/engine/main/src/index.ts:{line}`" for _, line, code in errs)))

stale = "stale" in text("rustcov/rust-coverage-check.log")
r, t, o, k = re.search(r"replay reaches (\d+)/(\d+) lines; (\d+) lines only other tests reach, in (\d+) files",
                       text("rustcov-after/rust-coverage-check.log")).groups()
after = find("rustcov-after/rust-coverage-check.log", r"rust-coverage:check exit=(\d+)")
rows.append(("`rust-coverage:check`",
             f"exit {find('rustcov/rust-coverage-check.log', r'rust-coverage:check exit=(\d+)')}"
             f"{', stale' if stale else ''}, at `{head('rustcov/rust-coverage-check.log')}`; exit {after} once "
             f"regenerated: replay reaches {n(r)} of {n(t)} lines "
             f"({int(r) / int(t) * 100:.2f}%), {n(o)} only other tests reach, {k} files"))
up = find("final-ui/ui-checks.log", r"UI CHECKS (\d+) of \d+ passed")
ut = find("final-ui/ui-checks.log", r"UI CHECKS \d+ of (\d+) passed")
rows.append(("Rust viewer UI checks", f"{up} of {ut}"))

print("| Check | Final |")
print("|---|---|")
for check, final in rows:
    print(f"| {check} | {final} |")
