/**
 * CU-C7 (2026-11-30): five checks of upstream #1167 to #1183's viewer UI on the Rust kernel, in
 * headless Chromium, against the examples/rust-kernel-eval app served at <base>.
 *
 * usage: node ui-checks.mjs <repo> <fixtures-dir> <out-dir> [base]   (base: http://127.0.0.1:5251)
 *
 * Each check loads the app afresh with its fixture served in place of the app's /ebook.pdf, so
 * the viewer opens it as its first document. Clicks and typing are Playwright's mouse and
 * keyboard on the viewer's own DOM; the page script reaches the plugins through the viewer's
 * handle (`document.querySelector('embedpdf-viewer').viewer`), as an app would, for what the
 * chrome has no button for (arming a mark, picking a signer tool) and to read results. Each
 * check writes a PNG of the viewer to <out>/<n>-<name>.png and a line to <out>/ui-checks.json;
 * the exit status is the number of checks that failed.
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

const browser = await chromium.launch();
const results = [];

/** A fresh page on the app, with `file` as the document it opens, ready to use. */
async function openWith(file) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
  const errors = [];
  page.on('pageerror', (error) => errors.push(`pageerror: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(`console: ${message.text()}`);
  });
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
  // The form reads its fields, and the first page's boxes, before a check looks at them.
  const ready = page.evaluate(async () => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const form = viewer.get('form');
    await form.refresh();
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

async function check(n, name, file, body) {
  const started = Date.now();
  const entry = { n, name, file, pass: false, details: {} };
  const { page, errors } = await openWith(file).catch((error) => {
    entry.error = `open: ${error?.message ?? error}`;
    return { page: null, errors: [] };
  });
  if (page) {
    // A check that hangs (a promise in the page that never settles) fails after 60 s.
    let timer;
    try {
      await Promise.race([
        body(page, entry.details),
        new Promise((_, reject) => {
          timer = setTimeout(() => reject(new Error('check timed out after 60 s')), 60_000);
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

/** The DOM element of an on-screen form control by its aria-label. */
const control = (page, label) => page.locator(`[aria-label="${label}"]`).first();

/** Where a box is on screen: the bounding box of its control, found by aria-label. */
async function screenBoxOf(page, label) {
  const box = await control(page, label).boundingBox();
  if (!box) throw new Error(`no control on screen labelled ${label}`);
  return box;
}

// 1. A placeholder shows in an empty field, and goes once the field has text.
await check(1, 'placeholder', 'placeholder.pdf', async (page, details) => {
  const shown = await until(
    page,
    () => {
      const found = [];
      const walk = (root) => {
        for (const el of root.querySelectorAll('*')) {
          if (el.hasAttribute('data-epdf-placeholder')) found.push(el.textContent);
          if (el.shadowRoot) walk(el.shadowRoot);
        }
      };
      walk(document);
      return found.length >= 4 ? found : null;
    },
    null,
    'placeholders drawn',
  );
  details.placeholders = shown;
  for (const text of ['NL12 ABCD 0123 4567 89', 'name@example.com', 'Pick a day', 'Sign here']) {
    expect(shown.includes(text), `no placeholder "${text}" in ${JSON.stringify(shown)}`);
  }
  expect(!shown.includes(' padded '), 'a placeholder with space around it was drawn');
  details.fields = await page.evaluate(() => {
    const form = document.querySelector('embedpdf-viewer').viewer.get('form');
    return ['iban', 'email', 'plain', 'spaced', 'choice', 'sign_here'].map((name) => ({
      name,
      placeholder: form.get({ kind: 'fqn', name })?.placeholder ?? 'missing',
    }));
  });
  // Typing into `email` takes its placeholder away.
  const email = page.locator('input[aria-placeholder="name@example.com"]').first();
  await email.click();
  await page.keyboard.type('a@b.c');
  await until(
    page,
    () => {
      const found = [];
      const walk = (root) => {
        for (const el of root.querySelectorAll('*')) {
          if (el.hasAttribute('data-epdf-placeholder')) found.push(el.textContent);
          if (el.shadowRoot) walk(el.shadowRoot);
        }
      };
      walk(document);
      return !found.includes('name@example.com');
    },
    null,
    'the email placeholder to go while it has text',
  );
  details.afterTyping = 'email placeholder gone';
});

// 2. A picture goes into an image field: a press on the box makes it the signature plugin's
// target, and the picture goes in through form.setButtonImage().
await check(2, 'image-field-picture', 'image-field.pdf', async (page, details) => {
  const label = await page.evaluate(() => {
    const form = document.querySelector('embedpdf-viewer').viewer.get('form');
    return form.get({ kind: 'fqn', name: 'Image10_af_image' });
  });
  details.before = { hasImage: label?.hasImage, takesImage: label?.takesImage };
  expect(label?.takesImage === true && label?.hasImage === false, 'Image10_af_image is not an empty image field');
  details.labels = await page.evaluate(() => {
    const labels = [];
    const walk = (root) => {
      for (const el of root.querySelectorAll('button[aria-label]')) labels.push(el.getAttribute('aria-label'));
      for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
    };
    walk(document);
    return labels;
  });
  // The box as drawn before the picture goes in, to tell when the engine has drawn it.
  const clip = await screenBoxOf(page, 'Image10_af_image');
  const empty = await page.screenshot({ clip });
  await control(page, 'Image10_af_image').click();
  // The box's press makes the field the target, by the field's own ref (`item.fieldRef`).
  details.target = await page.evaluate(() => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const target = viewer.get('signature').getTarget();
    const own = viewer.get('form').get({ kind: 'fqn', name: 'Image10_af_image' })?.ref;
    return { target, own };
  });
  expect(
    JSON.stringify(details.target.target) === JSON.stringify(details.target.own),
    `target is ${JSON.stringify(details.target)}`,
  );
  await page.keyboard.press('Escape');
  const after = await page.evaluate(async (png) => {
    const form = document.querySelector('embedpdf-viewer').viewer.get('form');
    const ref = { kind: 'fqn', name: 'Image10_af_image' };
    const result = await form.setButtonImage(ref, { source: Uint8Array.from(png) });
    return { result: result?.field?.hasImage ?? result?.hasImage ?? null, now: form.get(ref).hasImage };
  }, BANDS_PNG);
  details.after = after;
  expect(after.now === true, 'the field holds no picture after setButtonImage');
  await until(
    page,
    () => {
      let found = false;
      const walk = (root) => {
        for (const el of root.querySelectorAll('[data-has-image]')) if (el.getAttribute('aria-label') === 'Image10_af_image') found = true;
        for (const el of root.querySelectorAll('*')) if (el.shadowRoot) walk(el.shadowRoot);
      };
      walk(document);
      return found;
    },
    null,
    'the box to say it has a picture',
  );
  // The engine draws the field's new look: the box's pixels change.
  const deadline = Date.now() + 15_000;
  let drawn = false;
  while (!drawn && Date.now() < deadline) {
    drawn = !(await page.screenshot({ clip })).equals(empty);
    if (!drawn) await page.waitForTimeout(250);
  }
  details.drawn = drawn;
  expect(drawn, 'the picture was not drawn in the box');
});

// 3. An armed mark goes into an image field: a signature-library asset armed, then a click on
// the field's box puts it in as the picture and disarms.
await check(3, 'armed-mark', 'image-field.pdf', async (page, details) => {
  details.armed = await page.evaluate(async (png) => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const stamp = viewer.get('stamp');
    const { library } = await stamp.createLibrary('My marks', { kind: 'signatures' });
    const { asset } = await stamp.createAsset({ libraryId: library.id, name: 'initials', source: Uint8Array.from(png) });
    await stamp.armAsset(asset.id);
    window.__filled = [];
    viewer.get('signature').onFilled((event) => window.__filled.push(event.field));
    return { asset: asset.id, armed: stamp.getArmedAsset()?.id ?? null };
  }, BANDS_PNG);
  expect(details.armed.armed === details.armed.asset, 'the mark is not armed');
  const box = await screenBoxOf(page, 'on_mouse_up');
  details.box = box;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.up();
  details.after = await until(
    page,
    () => {
      const viewer = document.querySelector('embedpdf-viewer').viewer;
      const field = viewer.get('form').get({ kind: 'fqn', name: 'on_mouse_up' });
      return field?.hasImage && window.__filled.length === 1
        ? { hasImage: true, filled: window.__filled, armed: viewer.get('stamp').getArmedAsset()?.id ?? null }
        : null;
    },
    null,
    'on_mouse_up to hold the mark, and onFilled to fire once',
  );
  expect(details.after.armed === null, 'the mark is still armed after it went in');
});

// 4. A signer tool places a field: `signer-name` picked, then a click on the page places a
// required text field whose purpose is `name`.
await check(4, 'signer-tool', 'image-field.pdf', async (page, details) => {
  // Where to click, read while the boxes are fill controls: under a design tool the annotation
  // layer draws them instead.
  const box = await screenBoxOf(page, 'Image10_af_image');
  details.before = await page.evaluate(() => {
    const viewer = document.querySelector('embedpdf-viewer').viewer;
    const form = viewer.get('form');
    viewer.get('interaction').activateTool('signer-name');
    return {
      fields: form.list().length,
      tool: viewer.get('interaction').getActiveToolId(),
      designing: form.isDesigning(),
    };
  });
  expect(details.before.tool === 'signer-name', `active tool is ${details.before.tool}`);
  // The fixture's right column is free: 4 box widths to the right of the first button.
  const x = box.x + box.width * 4;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.up();
  details.placed = await until(
    page,
    (count) => {
      const form = document.querySelector('embedpdf-viewer').viewer.get('form');
      const fields = form.list();
      if (fields.length <= count) return null;
      const field = fields[fields.length - 1];
      return { name: field.name, kind: field.kind, purpose: field.purpose, required: field.required, count: fields.length };
    },
    details.before.fields,
    'a field to be placed',
  );
  expect(details.placed.purpose === 'name' && details.placed.required === true, `placed ${JSON.stringify(details.placed)}`);
});

// 5. A form check runs on a required field: validate() names the empty required field and the
// box shows it, validateValues() runs the keystroke rule in its own realm, and typing a value
// takes the field off the missing list.
await check(5, 'form-check', 'required.pdf', async (page, details) => {
  details.first = await page.evaluate(async () => {
    const form = document.querySelector('embedpdf-viewer').viewer.get('form');
    const names = (list) => list.map((field) => field.name ?? field.field?.name ?? field.ref?.name);
    const checked = form.validate();
    const values = await form.validateValues();
    return {
      valid: checked.valid,
      required: names(checked.required),
      missing: names(checked.missing),
      values: { valid: values.valid, missing: names(values.missing), invalid: values.invalid },
    };
  });
  expect(details.first.missing.join() === 'full_name', `missing ${details.first.missing}`);
  expect(details.first.required.join() === 'full_name,city', `required ${details.first.required}`);
  expect(details.first.values.valid === false, 'validateValues() called the form valid');
  const name = control(page, 'full_name');
  await name.click();
  await page.keyboard.type('A. Signer');
  await page.keyboard.press('Tab');
  details.second = await until(
    page,
    () => {
      const form = document.querySelector('embedpdf-viewer').viewer.get('form');
      const checked = form.validate();
      return checked.missing.length === 0 ? { valid: checked.valid, value: form.get({ kind: 'fqn', name: 'full_name' })?.value ?? null } : null;
    },
    null,
    'full_name to leave the missing list',
  );
});

writeFileSync(path.join(out, 'ui-checks.json'), `${JSON.stringify(results, null, 2)}\n`);
await browser.close();
const failed = results.filter((entry) => !entry.pass).length;
console.log(`UI CHECKS ${results.length - failed} of ${results.length} passed`);
process.exit(failed);
