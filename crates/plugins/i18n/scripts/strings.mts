// Writes src/strings/<code>.json: each language of
// packages/plugin/i18n/src/strings/<code>.ts printed with JSON.stringify, in
// the module's key order, as src/strings/mod.rs reads them. Run it whenever
// upstream changes those modules; `core.json`'s `embedpdfStringsFor` cases
// fail until it has.
//
//   cd tooling/plugin-conformance
//   node --import=tsx ../../crates/plugins/i18n/scripts/strings.mts
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const crate = join(dirname(fileURLToPath(import.meta.url)), '..');
const source = join(crate, '../../../packages/plugin/i18n/src/strings');
for (const code of ['en', 'nl', 'de', 'fr', 'es', 'zh-cn', 'sv', 'ja']) {
  const module = await import(join(source, `${code}.ts`));
  const strings = Object.values(module).find((v) => v !== null && typeof v === 'object');
  writeFileSync(join(crate, 'src/strings', `${code}.json`), `${JSON.stringify(strings, null, 2)}\n`);
}
