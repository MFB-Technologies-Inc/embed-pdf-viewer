#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: mutate.sh <checkout> on|off
# The RED tree for the wrapper tests: `on` makes the native records drop the caller's room
# (`into_core` passes None) and the timestamp authority drop `max_cms_bytes`, as before D-1;
# `off` restores both files from HEAD.
set -euo pipefail
C=$1; cd "$C"
R=crates/plugins/signature/src/ffi/records.rs T=crates/plugins/signature/src/ffi/transport.rs
case $2 in
  on)
    sed -i 's/contents_size_bytes: self.contents_size_bytes.map(|n| json!(n)),/contents_size_bytes: None,/' $R
    sed -i 's/max_cms_bytes: self.max_cms_bytes.map(f64::from),/max_cms_bytes: None,/' $T
    echo "mutated: $(grep -c 'contents_size_bytes: None,' $R) room sites, $(grep -c 'max_cms_bytes: None,' $T) authority site" ;;
  off) git checkout -- $R $T; git diff --stat -- $R $T; echo restored ;;
esac
