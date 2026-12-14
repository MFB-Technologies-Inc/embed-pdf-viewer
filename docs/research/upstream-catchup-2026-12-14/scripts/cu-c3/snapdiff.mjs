// CU-C3 (2026-12-07), new, from diffpaths.mjs.
// CU-C3 (2026-12-14): copied from 2026-12-07 scripts/cu-c3/snapdiff.mjs.
// snapdiff.mjs <dirA> <dirB>: for every vector file (plain or .zst) under both directories whose
// bytes differ, the cases that differ and the JSON paths that differ across them, array indices
// folded to [], counted, with one example of each side. Compares two runs of a generator.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { zstdDecompressSync } from 'node:zlib';
const [A, B] = process.argv.slice(2);
const files = (d) => readdirSync(d).flatMap((n) => (statSync(join(d, n)).isDirectory() ? files(join(d, n)) : [join(d, n)]));
const parse = (f) => { const buf = readFileSync(f); const t = (f.endsWith('.zst') ? zstdDecompressSync(buf) : buf).toString('utf8'); try { return JSON.parse(t); } catch { return t; } };
const short = (v) => { const s = JSON.stringify(v); return s === undefined ? 'undefined' : s.length > 120 ? s.slice(0, 117) + '...' : s; };
function walk(a, b, path, out) {
  if (JSON.stringify(a) === JSON.stringify(b)) return;
  const obj = (x) => x && typeof x === 'object';
  if (obj(a) && obj(b) && Array.isArray(a) === Array.isArray(b)) {
    if (Array.isArray(a) && a.length !== b.length) out.push([path + '.length', a.length, b.length]);
    const keys = Array.isArray(a) ? [...Array(Math.min(a.length, b.length)).keys()] : [...new Set([...Object.keys(a), ...Object.keys(b)])];
    for (const k of keys) walk(a[k], b[k], Array.isArray(a) ? `${path}[]` : `${path}.${k}`, out);
    return;
  }
  out.push([path, a, b]);
}
let total = 0;
for (const fa of files(A).sort()) {
  const rel = relative(A, fa); const fb = join(B, rel);
  let bb; try { bb = readFileSync(fb); } catch { console.log(`== ${rel}: only in A`); continue; }
  if (Buffer.compare(readFileSync(fa), bb) === 0) continue;
  total++;
  const a = parse(fa), b = parse(fb);
  if (typeof a === 'string' || !Array.isArray(a.cases)) { const out = []; walk(a, b, '', out); console.log(`== ${rel}: differs (no cases list); ${out.length} paths`); for (const [p, x, y] of out.slice(0, 10)) console.log(`  ${p}: ${short(x)} -> ${short(y)}`); continue; }
  const o = new Map(a.cases.map((c) => [c.name, c]));
  const counts = new Map(); const names = [];
  for (const c of b.cases) {
    const x = o.get(c.name); if (!x) { names.push(`ADDED ${c.name}`); continue; }
    const out = []; walk(x, c, '', out); if (!out.length) continue;
    names.push(c.name);
    const seen = new Set();
    for (const [p, l, r] of out) { if (seen.has(p)) continue; seen.add(p); const e = counts.get(p) ?? { n: 0, l, r, c: c.name }; e.n++; counts.set(p, e); }
  }
  const top = Object.keys(b).filter((k) => k !== 'cases' && JSON.stringify(a[k]) !== JSON.stringify(b[k]));
  console.log(`== ${rel}: ${names.length} of ${b.cases.length} cases differ${top.length ? `; top-level ${top.join(',')}` : ''}`);
  for (const n of names) console.log(`  case ${n}`);
  for (const [p, e] of [...counts].sort((l, r) => r[1].n - l[1].n)) console.log(`  ${e.n}x ${p}: ${short(e.l)} -> ${short(e.r)} (e.g. ${e.c})`);
}
console.log(`# ${total} files differ`);
