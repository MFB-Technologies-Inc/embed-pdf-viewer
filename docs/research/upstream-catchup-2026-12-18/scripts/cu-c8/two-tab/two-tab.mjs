// CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/two-tab/two-tab.mjs, unchanged but for this line.
/**
 * CU-C8 (2026-12-14), ruling R-2: the two-tab `sync: true` check in headless Chromium, on the
 * page sync-check.ts makes, served at <base>/sync-check.html. Two tabs of one browser context
 * share a BroadcastChannel. Steps, each waited on with a 15 s limit:
 *   1. A draws a square; B shows it under the same key and rect.
 *   2. B moves the note 40 points right; A shows it moved.
 *   3. A undoes its create, after the peer moved the note. What each tab shows after, and
 *      whether they agree, is recorded. Upstream's rule (sync-undo.test.ts) is that the undo
 *      leaves what a peer changed, so both tabs must still show the peer's move.
 *   4. The control: A draws a second square, B shows it, A undoes; it is gone in both, so the
 *      undo of step 3 was a skipped step and not an undo that never ran.
 * usage: node two-tab.mjs <repo> <out-dir> [base]   (base: http://127.0.0.1:5252)
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

const [repo, out, base = 'http://127.0.0.1:5252'] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const { chromium } = createRequire(path.join(repo, 'tooling/viewer-e2e/package.json'))('@playwright/test');
const browser = await chromium.launch();
const context = await browser.newContext();
const errors = [];
async function tab(name) {
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(`${name} pageerror: ${e.message}`));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(`${name} console: ${m.text()}`);
  });
  await page.goto(`${base}/sync-check.html`);
  await page.waitForFunction(() => document.querySelector('#state')?.textContent?.includes('ready'), null, { timeout: 90_000 });
  return page;
}
const until = async (what, read, ok) => {
  const start = Date.now();
  let last;
  while (Date.now() - start < 15_000) {
    last = await read();
    if (ok(last)) return last;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`${what}: still ${JSON.stringify(last)}`);
};
const shown = (page) => page.evaluate(() => window.__tab.shown());
const steps = [];
let pass = true;
try {
  const a = await tab('A');
  const b = await tab('B');
  const key = await a.evaluate(() => window.__tab.create());
  const seen = await until('B shows the square', () => shown(b), (rows) => rows.length === 1 && rows[0].key === key);
  steps.push({ step: 'A creates; B shows it', key, a: await shown(a), b: seen });
  const rect = await b.evaluate(() => window.__tab.move(40));
  const moved = await until('A shows it moved', () => shown(a), (rows) => rows.length === 1 && rows[0].rect.x === rect.x);
  steps.push({ step: 'B moves it; A shows it moved', rect, a: moved, b: await shown(b) });
  const canUndo = await a.evaluate(() => window.__tab.canUndo());
  await a.evaluate(() => window.__tab.undo());
  await new Promise((r) => setTimeout(r, 1500));
  const after = await until(
    'both tabs agree after the undo',
    async () => ({ a: await shown(a), b: await shown(b) }),
    (s) => JSON.stringify(s.a) === JSON.stringify(s.b),
  );
  if (after.a.length !== 1 || after.a[0].rect.x !== rect.x) pass = false;
  steps.push({ step: 'A undoes its create after the peer moved it: the move stays', canUndo, ...after });
  const second = await a.evaluate(() => window.__tab.create());
  await until('B shows the second square', () => shown(b), (rows) => rows.some((r) => r.key === second));
  await a.evaluate(() => window.__tab.undo());
  const gone = await until(
    'the second square is gone in both tabs',
    async () => ({ a: await shown(a), b: await shown(b) }),
    (s) => [s.a, s.b].every((rows) => rows.length === 1 && rows[0].key === key),
  );
  const counts = { a: await a.evaluate(() => window.__tab.counts()), b: await b.evaluate(() => window.__tab.counts()) };
  steps.push({ step: 'control: A undoes a create no peer touched; it is gone in both', second, ...gone, counts });
  if (counts.a.failures.length || counts.b.failures.length) pass = false;
  await a.screenshot({ path: path.join(out, 'tab-a.png') });
  await b.screenshot({ path: path.join(out, 'tab-b.png') });
} catch (error) {
  pass = false;
  steps.push({ failed: String(error) });
}
const result = { pass: pass && errors.length === 0, steps, errors };
writeFileSync(path.join(out, 'two-tab.json'), JSON.stringify(result, null, 2));
console.log(JSON.stringify(result, null, 2));
await browser.close();
process.exit(result.pass ? 0 : 1);
