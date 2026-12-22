#!/usr/bin/env bash
# CU-C8 (2026-12-18): the rust-kernel redirect of examples/rust-kernel-eval/vite.config.ts, proved on a
# build. The eval app imports nothing from @embedpdf/core-signature, so its own build cannot show the
# redirect; this builds a one-line probe through the eval config (lib mode) and greps the output:
# the redirect gives `kind: "combine"`, upstream's factory would carry "holds no certificate that can be read".
set -uo pipefail
E=/workspaces/embed-pdf-viewer/examples/rust-kernel-eval; P=/tmp/cu-c8/eval-probe; mkdir -p $P
echo 'export { combineTrust, trustedCertificates } from "@embedpdf/core-signature";' > $P/probe.ts
cat > $E/vite.probe.config.ts <<CFG
import { mergeConfig } from "vite";
import base from "./vite.config";
export default mergeConfig(base, { build: { lib: { entry: "$P/probe.ts", formats: ["es"], fileName: "probe" }, outDir: "$P/dist", emptyOutDir: true, minify: false } });
CFG
(cd $E && CI=true npx vite build -c vite.probe.config.ts > $P/build.log 2>&1); echo "build exit=$?"; rm -f $E/vite.probe.config.ts
echo "upstream text: $(grep -c "holds no certificate that can be read" $P/dist/probe.js)"
grep -n 'kind: "combine"\|kind: "certificates"' $P/dist/probe.js
