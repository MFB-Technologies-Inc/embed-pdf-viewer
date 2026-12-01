/**
 * CU-C6b (2026-12-01): five checks of upstream #1186 to #1190's viewer UI on the Rust kernel, in
 * headless Chromium, against the examples/rust-kernel-eval app served at <base>. The harness
 * (openWith, check, until) is 2026-11-30 cu-c7/ui-checks.mjs's, with an init script per check.
 *
 * usage: node ui-checks.mjs <repo> <fixtures-dir> <out-dir> [base]   (base: http://127.0.0.1:5251)
 *
 * Each check loads the app afresh with its fixture served in place of the app's /ebook.pdf.
 * Clicks, drags and typing are Playwright's mouse and keyboard on the viewer's own DOM; the page
 * script reaches the plugins through the viewer's handle
 * (`document.querySelector('embedpdf-viewer').viewer`), as an app would, for what the chrome has
 * no button for (the signing key and mode, `finish()`, making and arming a stamp, a box to
 * resize) and to read results. Each check writes PNGs to <out>/<n>-<name>*.png and a line to
 * <out>/ui-checks.json; the exit status is the number of checks that failed.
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
        body(page, entry.details),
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

// 1. #1190: the form designer's sidebar repeats a field onto three pages, and one undo takes
// the three copies away.
await check(1, 'repeat-field', 'repeat.pdf', async (page, details) => {
  const ref = { kind: 'fqn', name: 'initials' };
  details.before = await page.evaluate(async (ref) => {
    // The eval app leaves form building off, as the viewer's default is: an app turns it on.
    const element = document.querySelector('embedpdf-viewer');
    element.features = { 'forms.building': true };
    const viewer = element.viewer;
    await new Promise((resolve) => setTimeout(resolve, 500));
    const run = await viewer.commands.execute('form:design');
    const form = viewer.get('form');
    const widgets = form.getWidgets(ref);
    return { run, widgets: widgets.length, designing: form.isDesigning() };
  }, ref);
  expect(details.before.widgets === 1, `initials has ${details.before.widgets} widgets`);
  // The sidebar lists the fields; a click on the row selects the field.
  const row = page.locator('button, [role="button"], li').filter({ hasText: 'initials' }).first();
  let selectedBy = 'sidebar row';
  try {
    await row.click({ timeout: 5_000 });
    await until(
      page,
      () => document.querySelector('embedpdf-viewer').viewer.get('annotation').selection.getSelected().length === 1,
      null,
      'the row to select the field',
      5_000,
    );
  } catch {
    selectedBy = 'annotation.selection.select (the row did not select)';
    await page.evaluate((ref) => {
      const viewer = document.querySelector('embedpdf-viewer').viewer;
      const [widget] = viewer.get('form').getWidgets(ref);
      viewer.get('annotation').selection.select([widget.ref]);
    }, ref);
  }
  details.selectedBy = selectedBy;
  const section = page.locator('[data-epdf-form-repeat]').first();
  await section.waitFor({ state: 'visible', timeout: 10_000 });
  const inputs = section.locator('input');
  await inputs.nth(0).fill('2');
  await inputs.nth(1).fill('4');
  await section.locator('button').first().click();
  details.status = await until(
    page,
    () => {
      let said = null;
      const walk = (root) => {
        for (const el of root.querySelectorAll('[data-epdf-form-repeat] [role="status"]')) said = el.textContent;
        for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
      };
      walk(document);
      return said && said.trim() ? said.trim() : null;
    },
    null,
    'the repeat to say what it did',
  );
  expect(details.status === 'Now on pages 2 to 4', `status "${details.status}"`);
  details.after = await until(
    page,
    (ref) => {
      const viewer = document.querySelector('embedpdf-viewer').viewer;
      const widgets = viewer.get('form').getWidgets(ref);
      return widgets.length === 4 ? widgets.map((w) => ({ page: w.page, rect: w.rect })) : null;
    },
    ref,
    'four widgets of initials',
  );
  await page.screenshot({ path: path.join(out, '1-repeat-field-done.png') });
  // Undo from the toolbar's button, else the command.
  const undo = page.locator('button[aria-label="Undo"]').first();
  if (await undo.isVisible().catch(() => false)) {
    await undo.click();
    details.undoneBy = 'toolbar Undo button';
  } else {
    await page.evaluate(() => document.querySelector('embedpdf-viewer').viewer.commands.execute('history:undo'));
    details.undoneBy = 'history:undo command';
  }
  details.undone = await until(
    page,
    (ref) => {
      const widgets = document.querySelector('embedpdf-viewer').viewer.get('form').getWidgets(ref);
      return widgets.length === 1 ? widgets.map((w) => ({ page: w.page, rect: w.rect })) : null;
    },
    ref,
    'one widget of initials after the undo',
  );
});

// 2. #1187: a signing finished in `finish` mode. The first finish() says what is missing; the
// name is typed, a mark is put in the signature field with a click, and finish() signs.
await check(2, 'finish-signing', 'finish.pdf', async (page, details) => {
  details.first = await page.evaluate(async (key) => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const bytes = (b64) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const privateKey = await crypto.subtle.importKey(
      'pkcs8',
      bytes(key.pkcs8),
      { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' },
      false,
      ['sign'],
    );
    const signer = {
      kind: 'raw',
      certificateChain: [bytes(key.certificate)],
      algorithm: key.algorithm,
      hash: key.hash,
      async sign(data) {
        const copy = new Uint8Array(data.byteLength);
        copy.set(data);
        return new Uint8Array(await crypto.subtle.sign({ name: 'RSASSA-PKCS1-v1_5' }, privateKey, copy));
      },
    };
    const signature = viewer.get('signature');
    // The Rust signature harness answers no `updateSettings` (a gap older than this run), so
    // the key goes with each finish() and the mode stays `visual`: a mark drawn, not sealed.
    window.__signer = signer;
    let settings = 'updated';
    try {
      await signature.updateSettings({ mode: 'finish' });
    } catch (error) {
      settings = `updateSettings threw: ${error?.message ?? error}`;
    }
    window.__signed = [];
    signature.onSigned((event) => window.__signed.push(event));
    const names = (list) => list.map((field) => field.name ?? field.ref?.name);
    const first = await signature.finish({ signingKey: signer });
    return {
      settings,
      mode: signature.getMode(),
      canFinish: signature.canFinish(),
      status: first.status,
      missing: first.status === 'incomplete' ? names(first.missing) : null,
    };
  }, SIGNER);
  expect(details.first.status === 'incomplete', `the first finish() said ${details.first.status}`);
  expect(
    details.first.missing.includes('full_name') && details.first.missing.includes('sig'),
    `missing ${details.first.missing}`,
  );
  await control(page, 'full_name').click();
  await page.keyboard.type('A. Signer');
  await page.keyboard.press('Tab');
  await until(
    page,
    () => document.querySelector('embedpdf-viewer').viewer.get('form').get({ kind: 'fqn', name: 'full_name' })?.value === 'A. Signer',
    null,
    'full_name to hold the typed name',
  );
  details.armed = await page.evaluate(async (png) => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const stamp = viewer.get('stamp');
    const { library } = await stamp.createLibrary('My marks', { kind: 'signatures' });
    const { asset } = await stamp.createAsset({ libraryId: library.id, name: 'signature', source: Uint8Array.from(png) });
    await stamp.armAsset(asset.id);
    window.__filled = [];
    viewer.get('signature').onFilled((event) => window.__filled.push(event.field));
    return { asset: asset.id, armed: stamp.getArmedAsset()?.id ?? null };
  }, BANDS_PNG);
  expect(details.armed.armed === details.armed.asset, 'the mark is not armed');
  const box = await screenBoxOf(page, 'sig');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.up();
  details.filled = await until(
    page,
    () => (window.__filled.length === 1 ? { filled: window.__filled } : null),
    null,
    'the mark to go into sig (onFilled)',
  );
  details.beforeFinish = await page.evaluate(() => {
    const signature = document.querySelector('embedpdf-viewer').viewer.get('signature');
    return { signatures: signature.listSignatures().length, canFinish: signature.canFinish() };
  });
  expect(details.beforeFinish.signatures === 0, 'the mark sealed the field before finish()');
  details.finished = await page.evaluate(async () => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const signature = viewer.get('signature');
    const result = await signature.finish({ signingKey: window.__signer, signer: { reason: 'CU-C6b check' } });
    const names = (list) => list.map((field) => field.name ?? field.ref?.name);
    return {
      status: result.status,
      field: result.field ?? null,
      missing: result.status === 'incomplete' ? names(result.missing) : null,
      invalid: result.status === 'incomplete' ? result.invalid : null,
      signatures: signature.listSignatures().map((s) => ({ field: s.field ?? s.fieldRef ?? null, name: s.name ?? null })),
      signedEvents: window.__signed.length,
      canFinish: signature.canFinish(),
      fullNameLocked: viewer.get('form').get({ kind: 'fqn', name: 'full_name' })?.readOnly ?? null,
    };
  });
  expect(details.finished.status === 'signed', `finish() said ${JSON.stringify(details.finished)}`);
  expect(details.finished.signatures.length === 1, `${details.finished.signatures.length} signatures after finish()`);
  details.verdicts = await page.evaluate(async () => {
    const signature = document.querySelector('embedpdf-viewer').viewer.get('signature');
    const verdicts = await signature.validate().catch((error) => [{ error: String(error?.message ?? error) }]);
    return verdicts.map((v) => v.error ?? v.status ?? v.verdict ?? v.kind ?? Object.keys(v));
  });
});

// 3. #1186: a small box's corner handle stands half outside it; a drag from the part outside
// resizes the box rather than missing it.
await check(3, 'small-box-resize', 'blank.pdf', async (page, details) => {
  details.created = await page.evaluate(async () => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const annotation = viewer.get('annotation');
    const { annotation: made } = await annotation.create(
      0,
      { subtype: 'square', box: { x: 200, y: 200, width: 12, height: 12 } },
      undefined,
      { select: true },
    );
    return { ref: made.ref, box: made.box ?? made.rect };
  });
  const handles = await until(
    page,
    () => {
      const rects = [];
      const walk = (root) => {
        for (const el of root.querySelectorAll('svg rect, svg circle')) {
          const r = el.getBoundingClientRect();
          if (r.width >= 4 && r.width <= 20 && Math.abs(r.width - r.height) < 0.5) rects.push({ x: r.x, y: r.y, width: r.width, height: r.height });
        }
        for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
      };
      walk(document);
      return rects.length >= 4 ? rects : null;
    },
    null,
    'the selected box to show its handles',
  );
  details.handles = handles;
  // The south-east handle: the one furthest right and down.
  const se = handles.reduce((a, b) => (b.x + b.y > a.x + a.y ? b : a));
  const nw = handles.reduce((a, b) => (b.x + b.y < a.x + a.y ? b : a));
  details.handleSpan = { width: se.x + se.width - nw.x, height: se.y + se.height - nw.y };
  // Press on the handle's outer quarter: outside the box.
  const from = { x: se.x + se.width * 0.8, y: se.y + se.height * 0.8 };
  details.press = from;
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let i = 1; i <= 8; i++) await page.mouse.move(from.x + i * 5, from.y + i * 5);
  await page.mouse.up();
  details.after = await until(
    page,
    (ref) => {
      const a = document.querySelector('embedpdf-viewer').viewer.get('annotation').get(ref);
      const box = a?.box ?? a?.rect;
      return box && box.width > 20 ? box : null;
    },
    details.created.ref,
    'the box to grow',
  );
  const b0 = details.created.box;
  const b1 = details.after;
  expect(Math.abs(b1.x - b0.x) < 0.5 && Math.abs(b1.y - b0.y) < 0.5, `the box moved: ${JSON.stringify({ b0, b1 })}`);
});

// 4. #1189: an armed raster stamp shows its ghost; moving the pointer moves the ghost without
// loading its picture again; arming another stamp of the same size shows the new picture.
const COUNT_LOADS = () => {
  window.__objectUrls = 0;
  window.__imgLoads = [];
  const create = URL.createObjectURL.bind(URL);
  URL.createObjectURL = (blob) => {
    window.__objectUrls += 1;
    return create(blob);
  };
  document.addEventListener(
    'load',
    (event) => {
      const el = event.target;
      if (el && el.tagName === 'IMG' && String(el.src).startsWith('blob:')) window.__imgLoads.push(el.src);
    },
    true,
  );
};
await check(
  4,
  'stamp-ghost',
  'blank.pdf',
  async (page, details) => {
    details.armed = await page.evaluate(
      async ([a, b]) => {
        const viewer = document.querySelector('embedpdf-viewer').viewer;
        const stamp = viewer.get('stamp');
        const { library } = await stamp.createLibrary('Stamps', { kind: 'stamps' });
        const one = (await stamp.createAsset({ libraryId: library.id, name: 'bands', source: Uint8Array.from(a) })).asset;
        const two = (await stamp.createAsset({ libraryId: library.id, name: 'solid', source: Uint8Array.from(b) })).asset;
        await stamp.armAsset(one.id, { targetWidth: 160 });
        window.__second = two.id;
        return { one: { id: one.id, size: one.size }, two: { id: two.id, size: two.size }, armed: stamp.getArmedAsset()?.id ?? null };
      },
      [BANDS_PNG, SOLID_PNG],
    );
    expect(details.armed.armed === details.armed.one.id, 'the stamp is not armed');
    const pageBox = await pageBoxOf(page, 0);
    details.page = pageBox;
    const at = pageBox ? { x: pageBox.x + pageBox.width / 2, y: pageBox.y + pageBox.height / 3 } : { x: 640, y: 300 };
    await page.mouse.move(at.x, at.y);
    const ghostOf = () => {
      let found = null;
      const walk = (root) => {
        for (const el of root.querySelectorAll('img')) {
          if (String(el.src).startsWith('blob:') && el.style.opacity !== '' && el.style.zIndex !== '' && el.style.pointerEvents === 'none' && el.complete && el.naturalWidth > 0) found = el;
        }
        for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
      };
      walk(document);
      if (!found) return null;
      const canvas = document.createElement('canvas');
      canvas.width = found.naturalWidth;
      canvas.height = found.naturalHeight;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(found, 0, 0);
      const [r, g, b, a] = ctx.getImageData(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1).data;
      return {
        src: found.src,
        left: found.style.left,
        top: found.style.top,
        width: found.style.width,
        natural: [found.naturalWidth, found.naturalHeight],
        center: [r, g, b, a],
        objectUrls: window.__objectUrls,
        imgLoads: window.__imgLoads.length,
      };
    };
    details.first = await until(page, ghostOf, null, 'the ghost of the first stamp');
    await page.screenshot({ path: path.join(out, '4-stamp-ghost-first.png') });
    // 20 moves over 2 seconds: the ghost follows, its picture stays the one loaded.
    for (let i = 1; i <= 20; i++) {
      await page.mouse.move(at.x + i * 6, at.y + i * 4);
      await page.waitForTimeout(100);
    }
    await page.waitForTimeout(500);
    details.moved = await page.evaluate(ghostOf);
    expect(details.moved, 'the ghost went away while the pointer moved');
    expect(
      details.moved.left !== details.first.left || details.moved.top !== details.first.top,
      'the ghost did not follow the pointer',
    );
    details.reloadsWhileMoving = {
      objectUrls: details.moved.objectUrls - details.first.objectUrls,
      imgLoads: details.moved.imgLoads - details.first.imgLoads,
      sameSrc: details.moved.src === details.first.src,
    };
    expect(
      details.reloadsWhileMoving.objectUrls === 0 && details.reloadsWhileMoving.imgLoads === 0 && details.reloadsWhileMoving.sameSrc,
      `the preview loaded again while the pointer moved: ${JSON.stringify(details.reloadsWhileMoving)}`,
    );
    // The second stamp, the same size: its own picture shows.
    await page.evaluate(() => document.querySelector('embedpdf-viewer').viewer.get('stamp').armAsset(window.__second, { targetWidth: 160 }));
    await page.mouse.move(at.x + 121, at.y + 81);
    details.second = await until(
      page,
      (first) => {
        let found = null;
        const walk = (root) => {
          for (const el of root.querySelectorAll('img')) {
            if (String(el.src).startsWith('blob:') && el.style.opacity !== '' && el.style.zIndex !== '' && el.style.pointerEvents === 'none' && el.complete && el.naturalWidth > 0) found = el;
          }
          for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
        };
        walk(document);
        if (!found || found.src === first) return null;
        const canvas = document.createElement('canvas');
        canvas.width = found.naturalWidth;
        canvas.height = found.naturalHeight;
        const ctx = canvas.getContext('2d');
        ctx.drawImage(found, 0, 0);
        const [r, g, b, a] = ctx.getImageData(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1).data;
        return { src: found.src, width: found.style.width, natural: [found.naturalWidth, found.naturalHeight], center: [r, g, b, a], armed: document.querySelector('embedpdf-viewer').viewer.get('stamp').getArmedAsset()?.id ?? null };
      },
      details.first.src,
      'the ghost to show the second stamp',
    );
    const [r, g, b] = details.second.center;
    expect(Math.abs(r - 200) < 30 && g < 80 && b < 80, `the second ghost's middle is ${details.second.center}, not the solid red`);
    expect(details.second.width === details.first.width, `the ghost changed size: ${details.first.width} -> ${details.second.width}`);
  },
  COUNT_LOADS,
);

// 5. #1188: Tab from a text field to a push button puts the cursor in the button, and the
// button shows the focus ring.
await check(5, 'push-button-focus', 'focus.pdf', async (page, details) => {
  await control(page, 'name').click();
  await page.keyboard.press('Tab');
  details.focus = await until(
    page,
    () => {
      let active = document.activeElement;
      while (active?.shadowRoot?.activeElement) active = active.shadowRoot.activeElement;
      if (!active) return null;
      // The field box around the focused control, and its ring.
      let box = active;
      let ring = null;
      for (let i = 0; i < 4 && box; i++) {
        ring = box.querySelector?.('[data-embedpdf-form-focus-ring]') ?? null;
        if (ring) break;
        box = box.parentElement;
      }
      if (!ring) return null;
      const r = ring.getBoundingClientRect();
      const style = getComputedStyle(ring);
      return {
        tag: active.tagName,
        label: active.getAttribute('aria-label'),
        type: active.getAttribute('type'),
        ring: { width: r.width, height: r.height, boxShadow: style.boxShadow, outline: style.outline, border: style.border },
      };
    },
    null,
    'the push button to hold the cursor with its focus ring',
  );
  expect(details.focus.tag === 'BUTTON', `the cursor is in a ${details.focus.tag}`);
  expect(details.focus.ring.width > 0 && details.focus.ring.height > 0, 'the ring is not drawn');
  details.field = await page.evaluate(() => {
    const form = document.querySelector('embedpdf-viewer').viewer.get('form');
    const f = form.get({ kind: 'fqn', name: 'submit' });
    return { kind: f?.kind ?? null };
  });
});

writeFileSync(path.join(out, 'ui-checks.json'), `${JSON.stringify(results, null, 2)}\n`);
await browser.close();
const failed = results.filter((entry) => !entry.pass).length;
console.log(`UI CHECKS ${results.length - failed} of ${results.length} passed`);
process.exit(failed);
