/**
 * CU-C8 (2026-12-18), Step 3 sync: the viewer on the Rust kernel (`dist-rust/embedpdf.js`, built
 * by rust-tests.sh) in headless Chromium, with a stub server in the page.
 *
 *   server: the viewer's `sync` is `serverSync(connect)`; `connect` keeps the document's
 *     `doc.sync`. An edit waits in `pending()` until the stub answers it; an answer settles it.
 *     An edit the stub refuses returns to the stub's row, and a refused create is gone.
 *   storage: a document opened with its own `serverSync(connect)` and `indexedDBSyncStorage`; an edit left
 *     unanswered, the page reloaded mid-edit, the document opened again: the checkpoint brings
 *     the annotation and its submission back, and the stub's answer then settles it.
 *
 * usage: node rust-sync.mjs <checkout> <out-dir>   (dist-rust must exist)
 */
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { extname, join } from 'node:path';

const [repo, out] = process.argv.slice(2);
const dist = join(repo, 'packages/viewer/main/dist-rust');
const { chromium } = createRequire(join(repo, 'packages/viewer/main/package.json'))('playwright-core');
const TYPES = { '.js': 'text/javascript', '.wasm': 'application/wasm', '.map': 'application/json', '.pdf': 'application/pdf', '.html': 'text/html', '.css': 'text/css' };

const page = `<!doctype html><html><head><meta charset="utf-8"><title>CU-C8 sync</title>
<style>body{margin:0}#viewer{position:absolute;inset:0;width:1280px;height:760px;display:block}</style>
</head><body><div id="viewer"></div>
<script type="module">
  import EmbedPDF, { serverSync, indexedDBSyncStorage } from '/embedpdf.js';
  const query = new URLSearchParams(location.search);
  const mode = query.get('mode');
  const bytes = new Uint8Array(await (await fetch('/base.pdf')).arrayBuffer());
  // The stub server: one row per key; a refused row answers with the row it has, or none.
  const rows = new Map();
  window.stub = {
    answer(submission, accept) {
      const { submissionId, change } = submission;
      const records = [];
      const none = [];
      for (const row of change.records) {
        const key = JSON.stringify(row.key);
        const previous = rows.get(key);
        if (accept) {
          const confirmed = { ...row, rev: { ...row.rev, n: (previous?.rev.n ?? 0) + 1 } };
          rows.set(key, confirmed);
          records.push(confirmed);
        } else if (previous) records.push(previous);
        else none.push(row.key);
      }
      return { format: 'embedpdf/sync-answer', version: 1, base: change.base, submissionId, records, none, resources: {} };
    },
  };
  window.connected = [];
  const connection = serverSync(({ id, sync }) => {
    window.connected.push(id);
    window.docSync = sync;
  });
  window.storage = () =>
    indexedDBSyncStorage({ workspaceId: 'cu-c8', documentId: 'stored', userId: 'ann' });
  window.element = EmbedPDF.init({
    target: '#viewer',
    theme: 'light',
    identity: { userId: 'ann', displayName: 'Ann' },
    ...(mode === 'server' ? { src: bytes, sync: connection } : {}),
  });
  window.openStored = async () => {
    const viewer = window.element.viewer;
    const opened = await viewer.documents.open(
      { kind: 'bytes', id: 'stored', bytes: bytes.slice() },
      { sync: connection, syncStorage: window.storage(), identity: { userId: 'ann' } },
    );
    return opened;
  };
</script></body></html>`;

const assets = new Map();
const walk = (dir, prefix) => {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const file = join(dir, entry.name);
    if (entry.isDirectory()) walk(file, `${prefix}/${entry.name}`);
    else assets.set(`${prefix}/${entry.name}`, { body: readFileSync(file), type: TYPES[extname(file)] ?? 'application/octet-stream' });
  }
};
walk(dist, '');
assets.set('/base.pdf', { body: readFileSync(join(repo, 'packages/engine/main/test/fixtures/hello_world.pdf')), type: TYPES['.pdf'] });
assets.set('/sync.html', { body: page, type: TYPES['.html'] });
const server = createServer((req, res) => {
  const asset = assets.get((req.url ?? '/').split('?')[0]);
  if (!asset) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': asset.type });
  res.end(asset.body);
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
const origin = `http://127.0.0.1:${server.address().port}`;

const results = [];
let pass = true;
const check = (step, ok, detail) => {
  results.push({ step, ok, detail });
  if (!ok) pass = false;
  console.log(`${ok ? 'PASS' : 'FAIL'} ${step} ${JSON.stringify(detail)}`);
};
const browser = await chromium.launch();
const context = await browser.newContext({ viewport: { width: 1280, height: 760 } });
const errors = [];
async function tab(mode) {
  const p = await context.newPage();
  p.on('pageerror', (e) => errors.push(`${mode} pageerror: ${e.message}`));
  p.on('console', (m) => { if (m.type() === 'error') errors.push(`${mode} console: ${m.text()}`); });
  await p.goto(`${origin}/sync.html?mode=${mode}`);
  await p.waitForFunction(() => !!window.element?.viewer, null, { timeout: 90_000 });
  return p;
}
const waitDocument = (p) =>
  p.waitForFunction(() => { try { return window.element.viewer.get('stage').getPageCount() > 0; } catch { return false; } }, null, { timeout: 60_000 });
// What the document shows: each annotation's subtype and contents, by sync key.
const shown = (p) => p.evaluate(async () => {
  const viewer = window.element.viewer;
  const rows = [];
  for (const item of viewer.get('annotation').list()) {
    rows.push({ key: JSON.stringify(await window.docSync.keyOf(item.ref)), subtype: item.subtype, contents: item.contents ?? null });
  }
  return rows.sort((a, b) => a.key.localeCompare(b.key));
});

try {
  // --- server order, through the viewer's connection
  const a = await tab('server');
  await waitDocument(a);
  await a.waitForFunction(() => !!window.docSync, null, { timeout: 20_000 });
  check('serverSync connects the document', true, await a.evaluate(() => ({ connected: window.connected, order: window.docSync.order })));
  const made = await a.evaluate(async () => {
    const viewer = window.element.viewer;
    const page = viewer.documents.getPage(0).ref;
    const { annotation } = await viewer.get('annotation').create(page, { subtype: 'square', rect: { x: 40, y: 40, width: 60, height: 60 }, contents: 'first' });
    return JSON.stringify(await window.docSync.keyOf(annotation.ref));
  });
  const held = await a.evaluate(async () => (await window.docSync.pending()).map((s) => s.change.records.length));
  check('pending() holds the edit', held.length === 1, { held });
  const settled = await a.evaluate(async () => {
    const [submission] = await window.docSync.pending();
    const status = await window.docSync.answer(window.stub.answer(submission, true));
    return { status, left: (await window.docSync.pending()).length };
  });
  check('answering it settles it', settled.status === 'settled' && settled.left === 0, settled);
  await a.evaluate(async () => {
    const viewer = window.element.viewer;
    const [item] = viewer.get('annotation').list();
    await viewer.get('annotation').update(item.ref, { contents: 'edited' });
  });
  const editedBefore = await shown(a);
  const refused = await a.evaluate(async () => {
    const [submission] = await window.docSync.pending();
    const status = await window.docSync.answer(window.stub.answer(submission, false));
    return { status, left: (await window.docSync.pending()).length };
  });
  const afterRefusal = await shown(a);
  check('a refused edit returns to the server row', refused.left === 0 && editedBefore[0]?.contents === 'edited' && afterRefusal.length === 1 && afterRefusal[0].contents === 'first' && afterRefusal[0].key === made, { refused, editedBefore, afterRefusal });
  await a.evaluate(async () => {
    const viewer = window.element.viewer;
    const page = viewer.documents.getPage(0).ref;
    await viewer.get('annotation').create(page, { subtype: 'circle', rect: { x: 140, y: 40, width: 60, height: 60 } });
  });
  const withCircle = (await shown(a)).length;
  const refusedCreate = await a.evaluate(async () => {
    const [submission] = await window.docSync.pending();
    return window.docSync.answer(window.stub.answer(submission, false));
  });
  const afterCreateRefusal = await shown(a);
  check('a refused create is gone', withCircle === 2 && afterCreateRefusal.length === 1, { refusedCreate, withCircle, after: afterCreateRefusal });
  await a.screenshot({ path: join(out, 'sync-server.png') });
  await a.close();

  // --- IndexedDB storage, reloaded mid-edit
  const b = await tab('storage');
  await b.evaluate(() => window.openStored());
  await waitDocument(b);
  const offline = await b.evaluate(async () => {
    const viewer = window.element.viewer;
    const page = viewer.documents.getPage(0).ref;
    const { annotation } = await viewer.get('annotation').create(page, { subtype: 'square', rect: { x: 60, y: 200, width: 50, height: 50 }, contents: 'offline' });
    return { listed: viewer.get('annotation').list().length, ref: annotation.ref };
  });
  // Give the checkpoint writer its turn, then reload with the edit unanswered.
  await b.waitForTimeout(1500);
  await b.reload();
  await b.waitForFunction(() => !!window.element?.viewer, null, { timeout: 90_000 });
  await b.evaluate(() => window.openStored());
  await waitDocument(b);
  await b.waitForFunction(() => !!window.docSync, null, { timeout: 20_000 });
  const restored = await b.evaluate(async () => {
    const viewer = window.element.viewer;
    const listed = viewer.get('annotation').list().map((item) => ({ subtype: item.subtype, contents: item.contents ?? null }));
    return { listed, pending: (await window.docSync.pending()).length };
  });
  check('the checkpoint restores the unanswered edit after a reload', restored.listed.length === 1 && restored.listed[0].contents === 'offline' && restored.pending === 1, { offline: offline.listed, restored });
  const storedAnswer = await b.evaluate(async () => {
    const [submission] = await window.docSync.pending();
    const status = await window.docSync.answer(window.stub.answer(submission, true));
    return { status, left: (await window.docSync.pending()).length };
  });
  check('the restored submission settles when answered', storedAnswer.status === 'settled' && storedAnswer.left === 0, storedAnswer);
  await b.screenshot({ path: join(out, 'sync-storage.png') });
  await b.close();
} catch (error) {
  check('run', false, String(error?.stack ?? error));
} finally {
  await browser.close();
  server.close();
}
if (errors.length) console.log('page errors:', JSON.stringify(errors, null, 1));
writeFileSync(join(out, 'rust-sync.json'), JSON.stringify({ pass, results, errors }, null, 2));
process.exit(pass ? 0 : 1);
