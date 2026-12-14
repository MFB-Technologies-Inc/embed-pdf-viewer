// CU-C4 (2026-12-14), new.
// usage, from tooling/engine-conformance:
//   npx tsx --conditions=development ../../docs/research/upstream-catchup-2026-12-14/scripts/cu-c4/wire-create.mts [--check]
// Rewrites only the annotations.create line of vectors/wire/requests.json as generate-wire-vectors.ts
// writes it now (#1239: a required `authority` in place of the optional `actor`). The full
// regeneration is CU-C6's: the union also gained the four sync.* kinds, which the Rust host does
// not answer yet, and EXPECTED_KINDS still says 96. WriteJobFields' new `syncSendsNothing` (#1235)
// is left out of the line, as every other write kind's line still leaves it out until then.
import { readFile, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';

import { CONTROL_FRAMES, readWorkerRequestShapes } from '../../../../../tooling/engine-conformance/src/worker-kinds';

const KIND = 'annotations.create';
const path = join(resolve('.'), 'vectors', 'wire', 'requests.json');
const shape = readWorkerRequestShapes().find((s) => s.kind === KIND);
if (!shape) throw new Error(`${KIND} is not in the union`);
const fields = shape.fields.filter((field) => field.name !== 'syncSendsNothing');
const control = (CONTROL_FRAMES as readonly string[]).includes(KIND);
const line = `  ${JSON.stringify({ ...shape, fields, control })}`;
const text = await readFile(path, 'utf8');
const lines = text.split('\n');
const at = lines.findIndex((l) => l.startsWith(`  {"kind":"${KIND}",`));
if (at < 0) throw new Error(`no ${KIND} line in ${path}`);
const ending = lines[at]!.endsWith(',') ? ',' : '';
const next = line + ending;
if (lines[at] === next) {
  process.stdout.write(`  ok      ${KIND}\n`);
} else if (process.argv.includes('--check')) {
  process.stdout.write(`  DIFFERS ${KIND}\n  was ${lines[at]}\n  now ${next}\n`);
  process.exitCode = 1;
} else {
  lines[at] = next;
  await writeFile(path, lines.join('\n'));
  process.stdout.write(`  written ${KIND}\n`);
}
