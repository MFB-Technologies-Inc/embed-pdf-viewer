// CU-C6 (2026-12-07), new. eng.mjs <vector file> <case>: the fake engine's responses for each document, path and times.
import { readFileSync } from "node:fs";
import { zstdDecompressSync } from "node:zlib";
const [file, name] = process.argv.slice(2);
const buf = readFileSync(file);
const doc = JSON.parse((file.endsWith(".zst") ? zstdDecompressSync(buf) : buf).toString("utf8"));
const c = doc.cases.find((x) => x.name === name);
console.log(JSON.stringify(c.plugins).slice(0, 400));
for (const [id, d] of Object.entries(c.engine.documents ?? {})) {
  console.log("doc", id, Object.keys(d));
  for (const r of d.responses ?? []) console.log(" ", r.path, "times", r.times, JSON.stringify(r.value ?? r.error ?? null).slice(0, 160));
}
