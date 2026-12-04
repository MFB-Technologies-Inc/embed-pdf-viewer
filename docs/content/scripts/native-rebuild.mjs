import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { gzipSync } from 'node:zlib';

import { SOURCE_REF } from './native-import.mjs';
import { snapshotAndroid, snapshotDotnet, snapshotSwift } from './native-reference-data.mjs';

const { values } = parseArgs({
  options: {
    docc: { type: 'string' },
    dokka: { type: 'string' },
    docfx: { type: 'string' },
    check: { type: 'boolean' },
  },
});
const root = fileURLToPath(new URL('../../../', import.meta.url));
const output = path.join(root, 'docs/content/native');
const snapshots = path.join(output, 'snapshots');
const linkIndex = path.join(output, 'migration-links.json');
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'native-docs-'));

function run(script, args, capture = false) {
  return execFileSync(
    process.execPath,
    [fileURLToPath(new URL(script, import.meta.url)), ...args],
    { cwd: root, stdio: capture ? ['ignore', 'pipe', 'inherit'] : 'inherit' },
  );
}

function stable(value) {
  if (Array.isArray(value)) return value.map(stable);
  if (!value || typeof value !== 'object') return value;
  return Object.fromEntries(
    Object.keys(value)
      .sort()
      .map((key) => [key, stable(value[key])]),
  );
}

function snapshot(name, records) {
  const dest = path.join(temp, name + '.json.gz');
  const bytes = gzipSync(JSON.stringify(stable(records)) + '\n');
  fs.writeFileSync(dest, bytes);
  return dest;
}

try {
  const names = ['apple', 'android', 'dotnet'];
  const extract = Boolean(values.docc || values.dokka || values.docfx);
  if (extract && ![values.docc, values.dokka, values.docfx].every(Boolean)) {
    throw new Error('Provide all three compiler output directories: --docc, --dokka, --docfx');
  }
  if (!extract && !values.check) {
    throw new Error('Provide compiler output directories for regeneration or use --check');
  }
  const current = names.map((name) => path.join(snapshots, name + '.json.gz'));
  const inputs = extract
    ? [
        snapshot('apple', snapshotSwift(values.docc)),
        snapshot('android', snapshotAndroid(values.dokka)),
        snapshot('dotnet', snapshotDotnet(path.join(values.docfx, 'api'))),
      ]
    : current;
  const referenceTree = path.join(temp, 'references');
  run('native-reference.mjs', [
    ...inputs.flatMap((input) => ['--snapshot', input]),
    '--out',
    referenceTree,
  ]);

  let index = linkIndex;
  if (extract) {
    index = path.join(temp, 'migration-links.json');
    const android = path.join(temp, 'android-routes.json');
    fs.writeFileSync(
      android,
      run(
        'native-dokka-links.mjs',
        ['--source-ref', SOURCE_REF, '--root', path.resolve(values.dokka)],
        true,
      ),
    );
    run('native-reference-index.mjs', [
      '--docc',
      path.join(path.resolve(values.docc), 'macos'),
      '--docfx',
      path.join(path.resolve(values.docfx), '_site/xrefmap.yml'),
      '--symbol-routes',
      path.join(referenceTree, 'reference-symbols.json'),
      '--android-routes',
      android,
      '--out',
      index,
    ]);
  }

  if (values.check && extract) {
    for (const [target, generated] of [
      ...current.map((file, i) => [file, inputs[i]]),
      [linkIndex, index],
    ]) {
      if (!fs.readFileSync(target).equals(fs.readFileSync(generated))) {
        throw new Error('Native reference metadata differs at ' + path.relative(root, target));
      }
    }
  }
  run('native-import.mjs', [
    '--out',
    output,
    '--inventory',
    path.join(output, 'migration.json'),
    '--reference-index',
    index,
    '--reference-tree',
    referenceTree,
    ...(values.check ? ['--check'] : []),
  ]);
  if (!values.check) {
    fs.mkdirSync(snapshots, { recursive: true });
    for (const [i, file] of current.entries()) fs.copyFileSync(inputs[i], file);
    fs.copyFileSync(index, linkIndex);
  }
} finally {
  fs.rmSync(temp, { recursive: true, force: true });
}
