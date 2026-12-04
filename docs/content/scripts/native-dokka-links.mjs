import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({
  options: {
    'source-ref': { type: 'string' },
    root: { type: 'string' },
  },
});
if (!values['source-ref'] || !values.root)
  throw new Error('Provide the pinned source ref and the Dokka publication root');

const origin = 'https://mfb-technologies-inc.github.io/embed-pdf-viewer/android';
const files = execFileSync(
  'git',
  ['ls-tree', '-r', '--name-only', values['source-ref'], '--', 'platforms/android'],
  { encoding: 'utf8' },
)
  .split('\n')
  .filter((file) =>
    /^platforms\/android\/(?:README\.md|docs\/[^/]+\.md|embedpdf\/[^/]+\/Module\.md)$/.test(file),
  );
const urls = new Set();
for (const file of files) {
  const source = execFileSync('git', ['show', values['source-ref'] + ':' + file], {
    encoding: 'utf8',
  });
  for (const match of source.matchAll(
    /https:\/\/mfb-technologies-inc\.github\.io\/embed-pdf-viewer\/android\/[^\s)\]]*/g,
  )) {
    urls.add(match[0]);
  }
}
const targets = Object.create(null);
for (const legacy of [...urls].sort()) {
  const relative = legacy.slice(origin.length + 1);
  if (relative === '' || relative.startsWith('guides/')) continue;
  const name = relative.endsWith('/') ? relative + 'index.html' : relative;
  const file = path.join(values.root, name);
  const [folder] = relative.split('/');
  const model = JSON.parse(
    fs.readFileSync(path.join(values.root, folder, 'reference-model.json'), 'utf8'),
  );
  const module = model[0]?.module;
  const html = fs.readFileSync(file, 'utf8');
  const content = html.match(/<div\b[^>]*\bid="content"[^>]*\bpageids="([^"]+)"/)?.[1];
  const first = content?.split(/\s/)[0];
  if (!module || !first?.includes('::'))
    throw new Error('Dokka did not identify the API declaration at ' + relative);
  const record = first.slice(first.indexOf('::') + 2, first.lastIndexOf('/'));
  targets[legacy] = 'android:' + module + ':' + record;
}
process.stdout.write(JSON.stringify(targets, null, 2) + '\n');
