// CU-C4: each room case's sign calls: the prepared contentsSizeBytes or the refusal.
const z = require('zlib'); const fs = require('fs');
const d = JSON.parse(z.zstdDecompressSync(fs.readFileSync(process.argv[2])).toString());
for (const c of d.cases) {
  if (!c.name.startsWith('room-')) continue;
  const out = [];
  for (const t of c.trace) {
    for (const e of t.engine || []) if (/prepare/.test(JSON.stringify(e))) out.push('prepare:' + JSON.stringify(e).match(/"contentsSizeBytes":[^,}]*/)?.[0]);
    for (const s of t.settled || []) if (s.rejected) out.push('rejected:' + JSON.stringify(s.rejected).slice(0, 230));
    for (const cb of t.callbacks || []) out.push('callback:' + cb.fn);
  }
  console.log(c.name + '\n  ' + out.join('\n  '));
}
