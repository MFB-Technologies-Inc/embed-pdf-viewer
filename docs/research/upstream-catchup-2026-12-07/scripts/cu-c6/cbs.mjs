// CU-C6 (2026-12-07), new. cbs.mjs <vector file> <case>...: per step, the op and the callbacks and engine paths.
import { readFileSync } from "node:fs";
import { zstdDecompressSync } from "node:zlib";
const [file, ...names] = process.argv.slice(2);
const buf = readFileSync(file);
const doc = JSON.parse((file.endsWith(".zst") ? zstdDecompressSync(buf) : buf).toString("utf8"));
for (const name of names) {
  const c = doc.cases.find((x) => x.name === name);
  console.log("== " + name);
  for (const [i, t] of c.trace.entries()) {
    const step = c.steps[i];
    console.log(i, JSON.stringify(step).slice(0, 80), "| cb:", (t.callbacks ?? []).map((x) => x.fn).join(","), "| eng:", (t.engine ?? []).map((e) => e.path).join(","));
  }
}
