#!/usr/bin/env bash
# CU-C8 (2026-12-18): regenerate vectors/coverage.json and vectors/rust-coverage.json, then coverage:check. Sources env.sh as /tmp/cu-c8-env.sh.
source /tmp/cu-c8-env.sh
export CI=true NPM_TOKEN="" TZ=UTC
P="pnpm --filter @embedpdf/tooling-plugin-conformance run"
$P coverage > /tmp/cu-c8/coverage-regen.log 2>&1; echo "coverage exit=$?" >> /tmp/cu-c8/cov.all
$P rust-coverage > /tmp/cu-c8/rust-coverage-regen.log 2>&1; echo "rust-coverage exit=$?" >> /tmp/cu-c8/cov.all
$P coverage:check > /tmp/cu-c8/coverage-check2.log 2>&1; echo "coverage:check exit=$?" >> /tmp/cu-c8/cov.all
echo COV DONE >> /tmp/cu-c8/cov.all
