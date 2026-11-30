// usage: node vcase.mjs <vector.json.zst> <case-name> [maxChars]
import { readFileSync } from 'node:fs';
import { zstdDecompressSync } from 'node:zlib';
const [file, name, max = '6000'] = process.argv.slice(2);
const data = JSON.parse(zstdDecompressSync(readFileSync(file)).toString());
const cases = data.cases ?? [];
if (!name) {
  console.log(Object.keys(data), cases.map((c) => c.name).join('\n'));
} else {
  const c = cases.find((x) => x.name === name);
  console.log(JSON.stringify(c, null, 1).slice(0, Number(max)));
}
