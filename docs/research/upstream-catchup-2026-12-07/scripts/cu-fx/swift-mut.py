# CU-FX (2026-12-07): F20's mutation. SignatureSignInput::into_core drops the caller's room, so
# a Swift sign() asks for none. usage: python3 -I swift-mut.py <checkout>; undo with git checkout.
import sys
p = sys.argv[1] + "/crates/plugins/signature/src/ffi/records.rs"
s = open(p).read()
old = """            timestamp_authority,
            contents_size_bytes: self.contents_size_bytes.map(|n| json!(n)),
        }
    }
}

/// `prepare_signature`'s input"""
assert s.count(old) == 1
open(p, "w").write(s.replace(old, """            timestamp_authority,
            contents_size_bytes: None, // MUTATION: the room asked of sign() is dropped
        }
    }
}

/// `prepare_signature`'s input"""))
