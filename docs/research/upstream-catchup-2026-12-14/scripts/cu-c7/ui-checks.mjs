/**
 * CU-C7 (2026-12-14): the #1227 checks on the Rust kernel, in headless Chromium, against the
 * examples/rust-kernel-eval app served at <base>. The harness (openWith, check, until) and the
 * in-page raw signer are 2026-12-07 cu-c6/ui-checks.mjs's; the fixtures are its fixtures.mts's.
 *
 * 1. finish-locked-by: `finish()` in finish mode, with `full_name` filled and a mark placed; on
 *    the line after the call resolves, the form lists `full_name` with a `lockedBy`.
 * 2. sign-locked-by: `sign()` with `lock: { action: 'all' }`; on the line after the call
 *    resolves, every field but the signature itself lists a `lockedBy`.
 *
 * The two-tab sync check is not here: ruling R-2 moves it to CU-C8 (decisions.md).
 *
 * usage: node ui-checks.mjs <repo> <fixtures-dir> <out-dir> [base]   (base: http://127.0.0.1:5251)
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

const [repo, fixtures, out, base = 'http://127.0.0.1:5251'] = process.argv.slice(2);
if (!repo || !fixtures || !out) throw new Error('usage: ui-checks.mjs <repo> <fixtures> <out> [base]');
mkdirSync(out, { recursive: true });
const { chromium } = createRequire(path.join(repo, 'tooling/viewer-e2e/package.json'))(
  '@playwright/test',
);

const fixture = (name) => readFileSync(path.join(fixtures, name));
const BANDS_PNG = [...fixture('bands.png')];
const SOLID_PNG = [...fixture('solid.png')];
const SIGNER = JSON.parse(fixture('signer.json').toString('utf8'));

const browser = await chromium.launch();
const results = [];

/** A fresh page on the app, with `file` as the document it opens, ready to use. */
async function openWith(file, init) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', (error) => errors.push(`pageerror: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(`console: ${message.text()}`);
  });
  if (init) await page.addInitScript(init);
  const bytes = fixture(file);
  await page.route('**/ebook.pdf', (route) =>
    route.fulfill({ status: 200, contentType: 'application/pdf', body: bytes }),
  );
  await page.goto(`${base}/`);
  await page.waitForFunction(
    () => {
      const viewer = document.querySelector('embedpdf-viewer')?.viewer;
      const [doc] = viewer?.documents.list() ?? [];
      return doc?.status === 'ready' || doc?.status === 'error';
    },
    null,
    { timeout: 60_000 },
  );
  const ready = page.evaluate(async () => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    await viewer.get('form').refresh();
    await viewer.get('annotation').whenSynced();
  });
  let timer;
  await Promise.race([
    ready,
    new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('the form did not read within 60 s')), 60_000);
    }),
  ]).finally(() => clearTimeout(timer));
  return { page, errors };
}

async function check(n, name, file, body, init) {
  const started = Date.now();
  const entry = { n, name, file, pass: false, details: {} };
  const { page, errors } = await openWith(file, init).catch((error) => {
    entry.error = `open: ${error?.message ?? error}`;
    return { page: null, errors: [] };
  });
  if (page) {
    let timer;
    try {
      await Promise.race([
        body(page, entry.details, errors),
        new Promise((_, reject) => {
          timer = setTimeout(() => reject(new Error('check timed out after 90 s')), 90_000);
        }),
      ]);
      entry.pass = true;
    } catch (error) {
      entry.error = String(error?.stack ?? error);
    } finally {
      clearTimeout(timer);
    }
  }
  entry.errors = errors;
  entry.ms = Date.now() - started;
  const shot = path.join(out, `${n}-${name}.png`);
  if (page) await page.screenshot({ path: shot }).catch(() => {});
  entry.screenshot = path.basename(shot);
  results.push(entry);
  writeFileSync(path.join(out, 'ui-checks.json'), `${JSON.stringify(results, null, 2)}\n`);
  console.log(`${entry.pass ? 'PASS' : 'FAIL'} ${n} ${name}${entry.error ? `: ${entry.error.split('\n')[0]}` : ''}`);
  await page?.close();
}

const expect = (ok, message) => {
  if (!ok) throw new Error(message);
};

/** Wait until `read` (run in the page) returns truthy, or fail with `what`. */
async function until(page, read, arg, what, timeout = 15_000) {
  try {
    const handle = await page.waitForFunction(read, arg, { timeout });
    return await handle.jsonValue();
  } catch {
    throw new Error(`timed out: ${what}`);
  }
}

const control = (page, label) => page.locator(`[aria-label="${label}"]`).first();

async function screenBoxOf(page, label) {
  const box = await control(page, label).boundingBox();
  if (!box) throw new Error(`no control on screen labelled ${label}`);
  return box;
}

/** Where page `index` is on screen: the bounding box of its page element. */
async function pageBoxOf(page, index = 0) {
  return page.evaluate((index) => {
    const found = [];
    const walk = (root) => {
      for (const el of root.querySelectorAll('[data-page-index], [data-epdf-page]')) found.push(el);
      for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
    };
    walk(document);
    const el =
      found.find((el) => Number(el.getAttribute('data-page-index') ?? el.getAttribute('data-epdf-page')) === index) ??
      found[index];
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  }, index);
}


const SIG = { kind: 'fqn', name: 'sig' };

/** In the page: a raw signer over the fixture key, kept as window.__signer. */
async function makeSigner(page) {
  await page.evaluate(async (key) => {
    const bytes = (b64) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const privateKey = await crypto.subtle.importKey(
      'pkcs8',
      bytes(key.pkcs8),
      { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
      false,
      ['sign'],
    );
    window.__signs = 0;
    window.__signer = {
      kind: 'raw',
      certificateChain: [bytes(key.certificate)],
      algorithm: key.algorithm,
      hash: key.hash,
      async sign(data) {
        window.__signs += 1;
        const copy = new Uint8Array(data.byteLength);
        copy.set(data);
        return new Uint8Array(await crypto.subtle.sign({ name: 'RSASSA-PKCS1-v1_5' }, privateKey, copy));
      },
    };
  }, SIGNER);
}

await check(1, 'finish-locked-by', 'finish.pdf', async (page, details) => {
  await makeSigner(page);
  details.finished = await page.evaluate(
    async ([field, bands]) => {
      const viewer = document.querySelector('embedpdf-viewer').viewer;
      const form = viewer.get('form');
      const signature = viewer.get('signature');
      signature.updateSettings({ mode: 'finish', signingKey: window.__signer });
      await form.setValue({ kind: 'fqn', name: 'full_name' }, { value: 'Dana Smith' });
      await signature.placeMark({ source: new Uint8Array(bands) }, { field });
      const finished = await signature.finish();
      // The line after the call resolves: nothing has waited for anything since.
      const locks = Object.fromEntries(form.list().map((f) => [f.name, f.lockedBy !== null]));
      return { status: finished.status, signs: window.__signs, locks };
    },
    [SIG, BANDS_PNG],
  );
  expect(details.finished.status === 'signed', `finish() gave ${JSON.stringify(details.finished)}`);
  expect(details.finished.locks.full_name === true, `locks right after finish(): ${JSON.stringify(details.finished.locks)}`);
});

await check(2, 'sign-locked-by', 'finish.pdf', async (page, details) => {
  await makeSigner(page);
  details.signed = await page.evaluate(async (field) => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const form = viewer.get('form');
    const result = await viewer.get('signature').sign({
      field,
      signingKey: window.__signer,
      lock: { action: 'all', fields: [] },
    });
    // The line after the call resolves.
    const locks = Object.fromEntries(form.list().map((f) => [f.name, f.lockedBy !== null]));
    return { signed: result.signature?.signed ?? null, signs: window.__signs, locks };
  }, SIG);
  expect(details.signed.signed === true, `sign() gave ${JSON.stringify(details.signed)}`);
  expect(details.signed.locks.full_name === true, `locks right after sign(): ${JSON.stringify(details.signed.locks)}`);
});

await browser.close();
const failed = results.filter((r) => !r.pass).length;
console.log(`${results.length - failed} of ${results.length} checks pass`);
process.exit(failed ? 1 : 0);
