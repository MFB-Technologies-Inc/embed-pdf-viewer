#!/usr/bin/env python3
"""2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/coverage-rows.py.
usage: coverage-rows.py <checkout>
Adds the capability members CU-C6a ported (#1187, #1190) to the C#, Kotlin and Swift coverage
manifests, each after the last row of its source file. The form plugin's `repeat` and `can_repeat`
map to the members this job adds in C# and Kotlin; their Swift rows name the uniffi export and are
`pending` until CU-C8 maps them. The signature plugin's `finish` and `can_finish` (D-2: Swift and
the browser only) are pending CU-C8 in Swift, pending `phase-2-finish` in Kotlin (the Kotlin check
takes only a phase-shaped pending, and an exclusion there must match Swift's) and excluded
`no-export` in C#. The form plugin's host lens for the signing day (`commit_draft_texts`,
`set_signing_date`, `validate_confirmed`) is excluded in all three. Rows already present are left
alone, so it can run again."""
import json, sys
root = sys.argv[1]
CT = "System.Threading.CancellationToken"
REF = "EmbedPDF.FormFieldRef"
KOTLIN_FORM = "platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Form.kt"
FORM = [
    ("write/fields.rs", "repeat", "RepeatAsync", [REF, "EmbedPDF.FormRepeatOptions", CT], "repeat"),
    ("write/fields.rs", "can_repeat", "CanRepeatAsync", [REF, CT], "canRepeat"),
]
FINISH = [("write/finish.rs", "finish"), ("read/signatures.rs", "can_finish")]
LENS = ["write/typing.rs:commit_draft_texts", "write/prefill.rs:set_signing_date", "read/value_checks.rs:validate_confirmed"]
LENS_WHY = ("Host lens the signature plugin calls while it signs (#1187, host-contract.ts); "
            "not part of the form plugin's public contract.")

def rows(kind):
    for path, symbol, cs, params, kt in FORM:
        row = {"crate": "form", "path": f"crates/plugins/form/src/{path}", "owner": "Core", "symbol": symbol}
        if kind == "csharp":
            row["export"] = {"path": "crates/plugins/form/src/ffi.rs", "symbol": symbol}
            row["csharp"] = {"type": "EmbedPDF.FormCapability", "member": cs, "parameters": params}
        elif kind == "kotlin":
            row["kotlin"] = {"path": KOTLIN_FORM, "symbol": kt}
        else:
            row["export"] = {"path": "crates/plugins/form/src/ffi.rs", "symbol": symbol}
            row["pending"] = "CU-C8"
        yield row
    for path, symbol in FINISH:
        row = {"crate": "signature", "path": f"crates/plugins/signature/src/{path}", "owner": "SignatureCapability", "symbol": symbol}
        if kind == "csharp":
            row["exclusion"] = "D-2 of the 2026-12-01 catch-up: finish() goes to the browser and Swift only; .NET has no signing flow."
            row["classification"] = "no-export"
        elif kind == "kotlin":
            row["pending"] = "phase-2-finish"
        else:
            row["export"] = {"path": "crates/plugins/signature/src/ffi/mod.rs", "symbol": symbol}
            row["pending"] = "CU-C8"
        yield row
    for item in LENS:
        path, symbol = item.split(":")
        row = {"crate": "form", "path": f"crates/plugins/form/src/{path}", "owner": "Core", "symbol": symbol}
        if kind == "kotlin":
            row["exclusion"] = "Excluded in platforms/apple/swift-api-coverage.json, which gives the reason."
        else:
            row["exclusion"] = LENS_WHY
            row["classification"] = "host-integration"
        yield row

def add(path, kind):
    path = f"{root}/{path}"
    manifest = json.load(open(path))
    members = manifest["members"]
    have = {(m["path"], m["owner"], m["symbol"]) for m in members}
    added = 0
    for row in list(rows(kind)):
        if (row["path"], row["owner"], row["symbol"]) in have:
            continue
        same = [i for i, m in enumerate(members) if m["path"] == row["path"]]
        crate = [i for i, m in enumerate(members) if m["crate"] == row["crate"] and m["path"] < row["path"]]
        at = (same or crate or [len(members) - 1])[-1] + 1
        members.insert(at, row)
        added += 1
    open(path, "w").write(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    print(path, "added", added)

add("platforms/dotnet/csharp-api-coverage.json", "csharp")
add("platforms/android/kotlin-api-coverage.json", "kotlin")
add("platforms/apple/swift-api-coverage.json", "swift")
