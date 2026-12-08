# CU-FX (2026-12-07): the background judgement reports an `instance-closed` rejection to
# console.error instead of letting it go. Undo with git checkout.
p = "/workspaces/wt/CU-C7/crates/plugins/signature/src/sync/validation.rs"
s = open(p).read()
old = """            if error.is_plugin_error(Some(code::OPERATION_CANCELLED))
                || error.is_plugin_error(Some(code::INSTANCE_CLOSED))
            {"""
assert s.count(old) == 1
open(p, "w").write(s.replace(old, """            if error.is_plugin_error(Some(code::OPERATION_CANCELLED)) {
                // MUTATION: instance-closed is reported"""))
