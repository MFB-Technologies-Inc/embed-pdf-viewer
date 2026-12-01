// CU-C6b (2026-11-30): the plugin vector cases added and removed since the catch-up's start.
// CU-C6a (2026-12-01): copied from 2026-11-30 scripts/cu-c6b/additions.mjs, upstream moved to 7b7201308.
// usage: node additions.mjs <checkout> <start-commit>  prints {start, removed, additions} as JSON:
// every case name in vectors/**/*.json(.zst) at HEAD that the start commit lacks, and the reverse.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { zstdDecompressSync } from 'node:zlib';
const [root, start] = process.argv.slice(2);
const dir = `${root}/tooling/plugin-conformance/vectors`;
const parse = (buf, zst) => JSON.parse((zst ? zstdDecompressSync(buf) : buf).toString('utf8'));
const atStart = (file) => {
  for (const [path, zst] of [[`${file}.zst`, true], [file, false]]) {
    try {
      return parse(execFileSync('git', ['-C', root, 'show', `${start}:tooling/plugin-conformance/vectors/${path}`], { maxBuffer: 1 << 30 }), zst);
    } catch {}
  }
  return null;
};
const removed = [];
const additions = [];
for (const name of readdirSync(dir, { recursive: true }).sort()) {
  if (!/\.json(\.zst)?$/.test(name) || !name.includes('/')) continue;
  const file = name.replace(/\.zst$/, '');
  const now = parse(readFileSync(`${dir}/${name}`), name.endsWith('.zst'));
  const then = atStart(file);
  if (!Array.isArray(now.cases)) continue;
  const before = new Set((then?.cases ?? []).map((c) => c.name));
  const after = new Set(now.cases.map((c) => c.name));
  for (const c of now.cases) if (!before.has(c.name)) additions.push({ file, name: c.name, newFile: then === null, covers: c.covers ?? '' });
  for (const c of then?.cases ?? []) if (!after.has(c.name)) removed.push({ file, name: c.name });
}
const head = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD']).toString().trim();
console.log(JSON.stringify({ start, upstream: '7b7201308398662b3f0b9fdb47aca99f653b01b5', head, removed, additions }, null, 2));
