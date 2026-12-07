// CU-C5 (2026-12-07), new. casegrep.mjs <vector file> <needle>: the cases whose trace mentions
// <needle>, with how many times.
import { readFileSync } from "node:fs";
import { zstdDecompressSync } from "node:zlib";
const [file, needle] = process.argv.slice(2);
const buf = readFileSync(file);
const doc = JSON.parse((file.endsWith(".zst") ? zstdDecompressSync(buf) : buf).toString("utf8"));
for (const c of doc.cases) {
  const s = JSON.stringify(c.trace);
  const n = s.split(needle).length - 1;
  if (n) console.log(c.name, n);
}
