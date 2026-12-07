// CU-C6 (2026-12-07): copied from 2026-12-07 cu-c5/casedump.mjs, unchanged.
// CU-C5 (2026-12-07), new. casedump.mjs <vector file> <case>...: each named case trace, one step
// per line, long values cut.
import { readFileSync } from "node:fs";
import { zstdDecompressSync } from "node:zlib";
const [file, ...names] = process.argv.slice(2);
const buf = readFileSync(file);
const doc = JSON.parse((file.endsWith(".zst") ? zstdDecompressSync(buf) : buf).toString("utf8"));
for (const name of names) {
  const c = doc.cases.find((x) => x.name === name);
  console.log("== " + name);
  for (const [i, t] of c.trace.entries()) {
    const { snapshot, ...rest } = t;
    const s = JSON.stringify(rest);
    console.log(i, s.length > 900 ? s.slice(0, 900) + "..." : s);
    if (snapshot) console.log("   snapshot", JSON.stringify(snapshot).slice(0, 200));
  }
}
