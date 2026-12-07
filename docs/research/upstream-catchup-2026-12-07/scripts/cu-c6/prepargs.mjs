// CU-C6 (2026-12-07), new. prepargs.mjs <vector file> <case>...: for each named case, every
// signatures.prepare call's contentsSizeBytes (or "none") and every rejection message, by step.
import { readFileSync } from "node:fs";
import { zstdDecompressSync } from "node:zlib";
const [file, ...names] = process.argv.slice(2);
const buf = readFileSync(file);
const doc = JSON.parse((file.endsWith(".zst") ? zstdDecompressSync(buf) : buf).toString("utf8"));
for (const name of names) {
  const c = doc.cases.find((x) => x.name === name);
  console.log("== " + name);
  for (const [i, t] of c.trace.entries()) {
    for (const e of t.engine ?? []) if (e.path === "signatures.prepare") {
      const a = e.args?.[0] ?? {};
      console.log(i, "prepare", "contentsSizeBytes" in a ? a.contentsSizeBytes : "none");
    }
    for (const s of t.settled ?? []) if (s.rejected) console.log(i, "rejected", JSON.stringify(s.rejected).slice(0, 200));
    for (const s of t.settled ?? []) if (s.resolved && s.resolved.status) console.log(i, "resolved", JSON.stringify(s.resolved).slice(0, 120));
  }
}
