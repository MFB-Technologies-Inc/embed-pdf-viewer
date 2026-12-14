#!/usr/bin/env python3
"""CU-C5 RED evidence after the fact: break one rule of the sync module at a
time, run the sync tests, record which fail, and put the file back.

Run in the dev container from the worktree root, with the tree clean:
    python3 docs/research/upstream-catchup-2026-12-14/scripts/cu-c5/mutations.py
Writes results/CU-C5-mutations.tsv (mutation, tests that failed) and
results/CU-C5-red-green.tsv (each ported test, the mutations that made it
fail, and whether it passes on the unbroken tree). `--table-only` writes the
second again from the first, without breaking anything.
"""
import os, re, subprocess, sys

ROOT = os.getcwd()
SYNC = "crates/epdf-engine/src/sync/"
RESULTS = "docs/research/upstream-catchup-2026-12-14/results/"
ENV = dict(os.environ, CARGO_TARGET_DIR="/workspaces/target", CARGO_BUILD_JOBS="6",
           PDF_RUNTIME_LIB_DIR=f"{ROOT}/packages/engine/runtime/build/libpdfium")

# (label, file, old, new): each breaks one rule upstream's tests pin.
MUTATIONS = [
    ("revision: session tie broken the other way", "revision.rs",
     "if utf16_cmp(&left.session, &right.session) == Ordering::Less {",
     "if utf16_cmp(&left.session, &right.session) == Ordering::Greater {"),
    ("revision: a local write skips one n", "revision.rs",
     "(highest_seen + 1.0).min(MAX_SAFE_INTEGER)", "(highest_seen + 2.0).min(MAX_SAFE_INTEGER)"),
    ("revision: n of 0 is valid", "revision.rs", "&& n > 0.0 &&", "&& n >= 0.0 &&"),
    ("key: named keys encode another way", "key.rs",
     'format!("named:{}:{name}", page.object_number())', 'format!("named:{}:{name}x", page.object_number())'),
    ("owner: extra fields allowed", "owner.rs",
     "owner.len() == OWNER_FIELDS.len()", "owner.len() >= OWNER_FIELDS.len()"),
    ("plan: base keys the file lacks are kept", "plan.rs",
     "if matches!(key, SyncKey::Base { .. }) && !document.came_with_file(&key_text) {",
     "if false && matches!(key, SyncKey::Base { .. }) && !document.came_with_file(&key_text) {"),
    ("plan: data on another page is kept", "plan.rs",
     "&& !page_equals(data_page, page)", "&& false && !page_equals(data_page, page)"),
    ("plan: a popup needs no parent", "plan.rs",
     'if subtype == "popup" && !is_link(annotation.get("parent")) {',
     'if false && subtype == "popup" && !is_link(annotation.get("parent")) {'),
    ("plan: popup key order reversed", "plan.rs",
     "utf16_cmp(key, holder) == std::cmp::Ordering::Less",
     "utf16_cmp(key, holder) == std::cmp::Ordering::Greater"),
    ("plan: a file popup has no precedence", "plan.rs",
     "if from_file != self.document.came_with_file(holder) {",
     "if false && from_file != self.document.came_with_file(holder) {"),
    ("plan: an older record replaces a later one", "plan.rs",
     "Some(rev) if is_later_revision(rev, standing.as_ref()) =>",
     "Some(rev) if rev.n >= 0.0 || is_later_revision(rev, standing.as_ref()) =>"),
    ("ordering: nothing kept aside", "ordering.rs",
     "kept_aside.insert(key.clone(), std::rc::Rc::new((**row).clone()));", "let _ = row;"),
    ("answer: the earlier of two rows answers", "answer.rs",
     ".is_some_and(|rev| super::revision::is_later_revision(rev, row.rev())) =>",
     ".is_some_and(|rev| !super::revision::is_later_revision(rev, row.rev())) =>"),
    ("rights: a protected document is writable", "rights.rs",
     ".contains(&DocCapability::DocAnnotateModify)", ".contains(&DocCapability::DocAnnotateModify) && false"),
    ("rights: a delete keeps no owner", "rights.rs",
     'return Ok(SyncRightsVerdict::Allowed { record: rest.with("owner", target.to_value()) });',
     "let _ = target; return Ok(SyncRightsVerdict::Allowed { record: rest });"),
    ("rights: any create is confirmed", "rights.rs",
     "if owner.is_none() && !may_create(record, author) {",
     "if false && owner.is_none() && !may_create(record, author) {"),
    ("local: a removed key that is written again is waited", "local.rs",
     "        if written.contains(&key) {\n            continue;\n        }\n", ""),
    ("local: restored links are not reconciled", "local.rs",
     "            planner.reconcile(&key)?;\n", ""),
]


def tests_of(output):
    return sorted(set(re.findall(r"^test (sync::\S+) \.\.\. FAILED", output, re.M)))


def run():
    proc = subprocess.run(
        ["cargo", "test", "-p", "epdf-engine", "--lib", "--", "sync::", "--test-threads=8"],
        cwd=ROOT, env=ENV, capture_output=True, text=True)
    out = proc.stdout + proc.stderr
    if "could not compile" in out:
        return None
    return tests_of(out)


def write_table(killed):
    """results/CU-C5-red-green.tsv: each `// ts:` marker, the test after it."""
    rows = []
    for dirpath, _, files in os.walk(os.path.join(ROOT, SYNC, "tests")):
        for file in sorted(files):
            if not file.endswith(".rs"):
                continue
            module = "sync::tests::" + file[:-3]
            current = None
            for line in open(os.path.join(dirpath, file)):
                found = re.search(r"// ts: (\S+)", line)
                if found:
                    current = found.group(1)
                    continue
                fn = re.search(r"\bfn (\w+)\(", line)
                if current and fn:
                    name = f"{module}::{fn.group(1)}"
                    reds = killed.get(name, [])
                    rows.append((current, name, "; ".join(reds) if reds else "-"))
                    current = None
    with open(os.path.join(ROOT, RESULTS, "CU-C5-red-green.tsv"), "w") as out:
        out.write("ts\trust\tgreen\tred_by\n")
        for ts, name, reds in sorted(rows):
            out.write(f"{ts}\t{name}\tpass\t{reds}\n")


def killed_from_tsv():
    killed = {}
    with open(os.path.join(ROOT, RESULTS, "CU-C5-mutations.tsv")) as tsv:
        next(tsv)
        for line in tsv:
            label, _, tests = line.rstrip("\n").split("\t")
            for test in tests.split():
                killed.setdefault(test, []).append(label)
    return killed


def main():
    if sys.argv[1:] == ["--table-only"]:
        write_table(killed_from_tsv())
        return
    if subprocess.run(["git", "diff", "--quiet", "--", SYNC], cwd=ROOT).returncode != 0:
        sys.exit("the sync module has changes; commit them first")
    clean = run()
    if clean is None or clean:
        sys.exit(f"the unbroken tree fails: {clean}")
    killed = {}
    rows = []
    for label, file, old, new in MUTATIONS:
        path = os.path.join(ROOT, SYNC, file)
        text = open(path).read()
        if text.count(old) != 1:
            sys.exit(f"{label}: the text to break is not in {file} once")
        open(path, "w").write(text.replace(old, new))
        try:
            failed = run()
        finally:
            open(path, "w").write(text)
        if failed is None:
            sys.exit(f"{label}: does not compile")
        print(f"{label}\t{len(failed)} failed", flush=True)
        rows.append((label, failed))
        for test in failed:
            killed.setdefault(test, []).append(label)
    with open(os.path.join(ROOT, RESULTS, "CU-C5-mutations.tsv"), "w") as out:
        out.write("mutation\tfailed\ttests\n")
        for label, failed in rows:
            out.write(f"{label}\t{len(failed)}\t{' '.join(failed)}\n")
    write_table(killed)
    total = len(killed)
    print(f"tests failed by at least one mutation: {total}")


if __name__ == "__main__":
    main()
