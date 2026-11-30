#!/usr/bin/env python3
"""2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/coverage-rows.py.
usage: coverage-rows.py <checkout>
Adds the form plugin's ten capability members CU-C6b ported (#1166, #1171, #1178, #1181 and
`dedc7c971`) to the C#, Kotlin and Swift coverage manifests, each after the last row of its source
file. C# and Kotlin rows map to the members this job adds; the Swift rows name the uniffi export
and are `pending` until CU-C9 maps them (as CU-C8-D7 of 2026-11-27). Three plugin-to-plugin seams
CU-C6a and CU-C6b added (the actions plugin's scratch realm, the annotation plugin's
`hover_ghost_in`) and CU-C7's `page_items_with_scenes` are excluded in all three, with the reason
their siblings carry. Rows already present are left alone, so it can run again."""
import json, sys
root = sys.argv[1]
CT = "System.Threading.CancellationToken"
A = "EmbedPDF.FormFieldAssignment"
NEW = [
    ("crates/plugins/form/src/read/value_checks.rs", "validate_values", "validate_values", "ValidateValuesAsync", [CT], "validateValues"),
    ("crates/plugins/form/src/services/design.rs", "is_designing", "is_designing", "IsDesigningAsync", [CT], "isDesigning"),
    ("crates/plugins/form/src/services/design.rs", "get_layer_mode", "layer_mode", "GetLayerModeAsync", [CT], "layerMode"),
    ("crates/plugins/form/src/services/groups.rs", "can_assign", "can_assign", "CanAssignAsync", [A, CT], "canAssign"),
    ("crates/plugins/form/src/services/purposes.rs", "list_purposes", "purposes", "GetPurposesAsync", [CT], "purposes"),
    ("crates/plugins/form/src/write/fields.rs", "assign", "assign", "AssignAsync", ["System.Collections.Generic.IEnumerable<EmbedPDF.FormFieldRef>", A, CT], "assign"),
    ("crates/plugins/form/src/write/groups.rs", "get_design_assignment", "design_assignment", "GetDesignAssignmentAsync", [CT], "designAssignment"),
    ("crates/plugins/form/src/write/groups.rs", "set_design_assignment", "set_design_assignment", "SetDesignAssignmentAsync", [A, CT], "setDesignAssignment"),
    ("crates/plugins/form/src/write/images.rs", "set_button_image", "set_field_image", "SetFieldImageAsync", ["EmbedPDF.FormFieldRef", "System.Nullable<System.ReadOnlyMemory<System.Byte>>", CT], "setFieldImage"),
    ("crates/plugins/form/src/write/prefill.rs", "prefill", "prefill", "PrefillAsync", [CT], "prefill"),
]
KOTLIN = "platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Form.kt"
# (crate, path, owner, symbol, the sibling whose exclusion it shares)
SEAMS = [
    ("actions", "crates/plugins/actions/src/scripting/realm.rs", "ActionsCapability", "create_scratch_script_realm", "create_detached_script_realm"),
    ("actions", "crates/plugins/actions/src/scripting/realm.rs", "ActionsCapability", "can_create_scratch_script_realm", "create_detached_script_realm"),
    ("annotation", "crates/plugins/annotation/src/tools/ghost.rs", "Core", "hover_ghost_in", "get_image_ghost"),
    # CU-C7's `81ce0a512`: the page items with each lent item's scene, for a JavaScript host.
    ("annotation", "crates/plugins/annotation/src/read/render.rs", "Core", "page_items_with_scenes", "list_page_items"),
]

def rows(kind, members):
    for path, symbol, export, cs, params, kt in NEW:
        row = {"crate": "form", "path": path, "owner": "Core", "symbol": symbol}
        if kind == "csharp":
            row["export"] = {"path": "crates/plugins/form/src/ffi.rs", "symbol": export}
            row["csharp"] = {"type": "EmbedPDF.FormCapability", "member": cs, "parameters": params}
        elif kind == "kotlin":
            row["kotlin"] = {"path": KOTLIN, "symbol": kt}
        else:
            row["export"] = {"path": "crates/plugins/form/src/ffi.rs", "symbol": export}
            row["pending"] = "CU-C9"
        yield row
    for crate, path, owner, symbol, sibling in SEAMS:
        twin = next(m for m in members if m["path"] == path and m["symbol"] == sibling)
        row = {"crate": crate, "path": path, "owner": owner, "symbol": symbol, "exclusion": twin["exclusion"]}
        if "classification" in twin:
            row["classification"] = twin["classification"]
        yield row

def add(path, kind):
    path = f"{root}/{path}"
    manifest = json.load(open(path))
    members = manifest["members"]
    have = {(m["path"], m["owner"], m["symbol"]) for m in members}
    added = 0
    for row in list(rows(kind, members)):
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
