/**
 * CU-C6 (2026-12-07): four checks of the 2026-12-07 catch-up on the Rust kernel, in headless
 * Chromium, against the examples/rust-kernel-eval app served at <base>. The harness (openWith,
 * check, until, pageBoxOf) is 2026-12-01 cu-c6b/ui-checks.mjs's; `check` also hands the body the
 * page's errors. The fixtures are cu-c6b's (fixtures.mts, copied).
 *
 * 1. two-digests (#1212): the same field prepared twice gives two digests; then it signs.
 * 2. room-32768 (#1207): sign() with contentsSizeBytes 32768 reserves 65536 hex digits, and the
 *    file grows by 2 x (32768 - 8192) more than the same signing in the default 8192 room.
 * 3. close-while-validating (#1211): a document closed while its signature validates throws
 *    nothing, logs nothing, and fires no onValidated.
 * 4. ghost-hover-leave (#1204): with a stamp armed, the pointer over the page shows the ghost and
 *    over a square hovers it (the hover hides the ghost); one fast move off the page ends the
 *    hover, and from the bare page, the ghost.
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

/** In the page: sign `sig` with the room asked for, download the file and measure it. */
const signAndMeasure = (page, room) =>
  page.evaluate(
    async ([field, room]) => {
      const viewer = document.querySelector('embedpdf-viewer').viewer;
      const id = viewer.documents.list()[0].id;
      const before = (await viewer.documents.download(id)).byteLength;
      const signature = viewer.get('signature');
      const result = await signature.sign({
        field,
        signingKey: window.__signer,
        ...(room === null ? {} : { contentsSizeBytes: room }),
      });
      const bytes = await viewer.documents.download(id);
      const text = new TextDecoder('latin1').decode(bytes);
      // The signature's hex string: the longest `/Contents <...>` in the file.
      const holes = [...text.matchAll(/\/Contents\s*<([0-9A-Fa-f]*)>/g)].map((m) => m[1].length);
      return {
        status: result.signature?.signed ?? null,
        signs: window.__signs,
        before,
        after: bytes.byteLength,
        growth: bytes.byteLength - before,
        contentsHexDigits: holes.length ? Math.max(...holes) : null,
      };
    },
    [SIG, room],
  );

await check(1, 'two-digests', 'finish.pdf', async (page, details) => {
  await makeSigner(page);
  details.prepared = await page.evaluate(async (field) => {
    const signature = document.querySelector('embedpdf-viewer').viewer.get('signature');
    const hex = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
    const digests = [];
    for (let i = 0; i < 2; i++) {
      const prepared = await signature.prepareSignature({ field });
      digests.push(hex(prepared.digest));
      await signature.cancelPending();
    }
    return { digests, pending: signature.getPending() };
  }, SIG);
  const [one, two] = details.prepared.digests;
  expect(one && two && one !== two, `the two digests: ${one} and ${two}`);
  details.signed = await signAndMeasure(page, null);
  expect(details.signed.status === true && details.signed.signs === 1, `sign() gave ${JSON.stringify(details.signed)}`);
});

await check(2, 'room-32768', 'finish.pdf', async (page, details) => {
  await makeSigner(page);
  details.asked = await signAndMeasure(page, 32768);
  expect(details.asked.status === true, `sign() gave ${JSON.stringify(details.asked)}`);
  expect(details.asked.contentsHexDigits === 65536, `Contents holds ${details.asked.contentsHexDigits} hex digits`);
  // The same signing in the default room, on a fresh load of the same file.
  const other = await openWith('finish.pdf');
  try {
    await makeSigner(other.page);
    details.default = await signAndMeasure(other.page, null);
  } finally {
    await other.page.close();
  }
  expect(details.default.contentsHexDigits === 16384, `the default room holds ${details.default.contentsHexDigits} hex digits`);
  details.extraGrowth = details.asked.growth - details.default.growth;
  expect(details.extraGrowth === 2 * (32768 - 8192), `the 32768 room grew the file ${details.extraGrowth} bytes more`);
});

await check(3, 'close-while-validating', 'finish.pdf', async (page, details, errors) => {
  await makeSigner(page);
  details.signed = await signAndMeasure(page, null);
  expect(details.signed.status === true, `sign() gave ${JSON.stringify(details.signed)}`);
  details.closed = await page.evaluate(async () => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const id = viewer.documents.list()[0].id;
    const signature = viewer.get('signature');
    let validated = 0;
    signature.onValidated(() => (validated += 1));
    const asked = signature.validate().then(
      (verdicts) => ({ resolved: verdicts.length }),
      (error) => ({ rejected: error?.code ?? String(error) }),
    );
    // Close at once: the judgement (its own, after the seal, and the one asked for) is running.
    await viewer.documents.close(id);
    const outcome = await asked;
    await new Promise((done) => setTimeout(done, 1500));
    return { outcome, validatedAfterClose: validated, open: viewer.documents.list().length };
  });
  details.errors = [...errors];
  expect(details.closed.validatedAfterClose === 0, `onValidated fired ${details.closed.validatedAfterClose} times`);
  expect(errors.length === 0, `the page said: ${errors.join(' | ')}`);
});

await check(4, 'ghost-hover-leave', 'blank.pdf', async (page, details) => {
  details.setup = await page.evaluate(async (png) => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const stage = viewer.get('stage');
    const pageRef = stage.listVisiblePages()[0].ref;
    window.__pageRef = pageRef;
    const annotation = viewer.get('annotation');
    window.__hovers = [];
    annotation.onHoverChanged((event) => window.__hovers.push(event.ref ?? null));
    await annotation.create(pageRef, {
      subtype: 'square',
      rect: { x: 50, y: 50, width: 300, height: 100 },
      interiorColor: '#ff0000',
    });
    const stamp = viewer.get('stamp');
    const { library } = await stamp.createLibrary('Stamps', { kind: 'stamps' });
    const { asset } = await stamp.createAsset({ libraryId: library.id, name: 'bands', source: Uint8Array.from(png) });
    await stamp.armAsset(asset.id, { targetWidth: 120 });
    return { armed: stamp.getArmedAsset()?.id === asset.id };
  }, BANDS_PNG);
  expect(details.setup.armed, 'the stamp is not armed');
  // The page on screen: the element the stage sized to the page's view box.
  const box = await page.evaluate(() => {
    const [first] = document.querySelector('embedpdf-viewer').viewer.get('stage').listVisiblePages();
    let found = null;
    const walk = (root) => {
      for (const el of root.querySelectorAll('*')) {
        const r = el.getBoundingClientRect();
        if (!found && Math.abs(r.width - first.width) < 1 && Math.abs(r.height - first.height) < 1) {
          found = { x: r.x, y: r.y, width: r.width, height: r.height };
        }
        if (el.shadowRoot) walk(el.shadowRoot);
      }
    };
    walk(document);
    return found;
  });
  details.page = box;
  expect(box, 'no page on screen');
  const scale = box.width / 612;
  const at = (x, y) => ({ x: box.x + x * scale, y: box.y + y * scale });
  const state = () =>
    page.evaluate(() => {
      const viewer = document.querySelector('embedpdf-viewer').viewer;
      const annotation = viewer.get('annotation');
      let img = 0;
      const walk = (root) => {
        for (const el of root.querySelectorAll('img')) {
          if (String(el.src).startsWith('blob:') && el.style.pointerEvents === 'none' && el.style.opacity !== '') img += 1;
        }
        for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
      };
      walk(document);
      return {
        ghost: annotation.getImageGhost(window.__pageRef) !== null,
        ghostImages: img,
        hovered: annotation.getHovered()?.ref ?? null,
        lastHover: window.__hovers.at(-1) ?? null,
      };
    });
  // Over the bare page, well below the square: the ghost follows.
  const bare = at(300, 500);
  await page.mouse.move(bare.x, bare.y, { steps: 4 });
  await page.waitForTimeout(300);
  details.overPage = await state();
  expect(details.overPage.ghost, 'no ghost over the page');
  // Over the square: it is hovered.
  const square = at(200, 100);
  await page.mouse.move(square.x, square.y, { steps: 4 });
  await page.waitForTimeout(300);
  details.overSquare = await state();
  expect(details.overSquare.hovered !== null, 'the square is not hovered');
  // One fast move off the page, to the left of it (the viewer's gutter) or the viewport's edge.
  const off = { x: Math.max(1, box.x - 20), y: Math.max(1, square.y) };
  details.off = off;
  await page.mouse.move(off.x, off.y, { steps: 1 });
  await page.waitForTimeout(300);
  details.afterLeave = await state();
  expect(details.afterLeave.hovered === null && details.afterLeave.lastHover === null, `the hover stayed: ${JSON.stringify(details.afterLeave)}`);
  expect(!details.afterLeave.ghost && details.afterLeave.ghostImages === 0, `the ghost stayed: ${JSON.stringify(details.afterLeave)}`);
  // Over the square the hover hides the ghost, so the ghost's own leave is a second pass: back
  // over the bare page, then one fast move off it.
  await page.mouse.move(bare.x, bare.y, { steps: 4 });
  await page.waitForTimeout(300);
  details.overPageAgain = await state();
  expect(details.overPageAgain.ghost, 'no ghost over the page the second time');
  await page.mouse.move(off.x, bare.y, { steps: 1 });
  await page.waitForTimeout(300);
  details.afterGhostLeave = await state();
  expect(!details.afterGhostLeave.ghost && details.afterGhostLeave.ghostImages === 0, `the ghost stayed: ${JSON.stringify(details.afterGhostLeave)}`);
});

writeFileSync(path.join(out, 'ui-checks.json'), `${JSON.stringify(results, null, 2)}\n`);
await browser.close();
const failed = results.filter((entry) => !entry.pass).length;
console.log(`UI CHECKS ${results.length - failed} of ${results.length} passed`);
process.exit(failed);
