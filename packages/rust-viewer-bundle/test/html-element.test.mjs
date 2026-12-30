/**
 * The built bundle (`dist/index.js`) in a browser: an `<embedpdf-viewer>` in the page's HTML
 * shows its document once the bundle has loaded, alone or beside a `createViewer()`, so does one
 * that got its properties before the element was defined, and a kernel that can't load says so in
 * the console. Build first (`pnpm run build:all`).
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { dirname, extname, join, normalize, resolve } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const dist = resolve(here, '../dist');
const samplePdf = resolve(here, '../../../examples/engine-runtime-demo/public/sample.pdf');
// The viewer's own browser tests have the Chromium driver.
const { chromium } = createRequire(resolve(here, '../../viewer/main/package.json'))(
  'playwright-core',
);

const TYPES = {
  '.js': 'text/javascript',
  '.wasm': 'application/wasm',
  '.pdf': 'application/pdf',
  '.html': 'text/html',
};
const page = (body, script) => `<!doctype html><html><head><meta charset="utf-8"><style>
  embedpdf-viewer { display: block; height: 400px; }
</style></head><body>${body}<script type="module">${script}</script></body></html>`;
const ELEMENT = '<embedpdf-viewer src="/sample.pdf"></embedpdf-viewer>';
const PAGES = {
  '/config.html': page(
    '',
    `import { initKernel } from '/index.js';
     await initKernel();
     window.defined = customElements.get('embedpdf-viewer') !== undefined;
     const element = document.createElement('embedpdf-viewer');
     element.config = { src: '/sample.pdf' };
     document.body.append(element);`,
  ),
  '/listener.html': page(
    ELEMENT,
    `import { initKernel } from '/index.js';
     await initKernel();
     const element = document.querySelector('embedpdf-viewer');
     window.early = element.viewer !== null;
     element.addEventListener('epdf:ready', () => (window.ready = true));`,
  ),
  '/property.html': page(
    '',
    `import '/index.js';
     const element = document.createElement('embedpdf-viewer');
     element.src = '/sample.pdf';
     document.body.append(element);`,
  ),
  '/theme.html': page(
    ELEMENT,
    `import '/index.js';
     document.querySelector('embedpdf-viewer').theme = 'dark';`,
  ),
  '/several.html': page(
    `${ELEMENT}${ELEMENT}`,
    `import '/index.js';
     document.querySelector('embedpdf-viewer').theme = 'dark';
     for (const properties of [{ src: '/sample.pdf' }, { config: { src: '/sample.pdf' } }]) {
       const element = Object.assign(document.createElement('embedpdf-viewer'), properties);
       document.body.append(element);
     }`,
  ),
  '/element.html': page(ELEMENT, `import '/index.js';`),
  '/later.html': page(
    '<div id="viewer"></div>',
    `import { createViewer } from '/index.js';
     window.start = async () => void (await createViewer({ target: '#viewer', src: '/sample.pdf' }));`,
  ),
  '/beside.html': page(
    `${ELEMENT}<div id="viewer"></div>`,
    `import { createViewer } from '/index.js';
     await createViewer({ target: '#viewer', src: '/sample.pdf' });`,
  ),
};

let origin;
let server;
let browser;

before(async () => {
  server = createServer(async (request, response) => {
    const path = new URL(request.url, 'http://localhost').pathname;
    const type = TYPES[extname(path)] ?? 'application/octet-stream';
    try {
      const file = path === '/sample.pdf' ? samplePdf : join(dist, normalize(path));
      const body = PAGES[path] ?? (await readFile(file));
      response.writeHead(200, { 'content-type': type }).end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  origin = `http://127.0.0.1:${server.address().port}`;
  browser = await chromium.launch();
});
after(async () => {
  await browser?.close();
  server?.closeAllConnections();
  server?.close();
});

/** Open `path` and gather what the console and the page report as errors. */
async function open(path, setUp = async () => {}) {
  const tab = await browser.newPage();
  const errors = [];
  tab.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
  tab.on('pageerror', (error) => errors.push(String(error)));
  await setUp(tab);
  await tab.goto(origin + path);
  return { tab, errors };
}

/** Wait until `count` viewers each show a document with pages. */
const shown = (tab, count) =>
  tab.waitForFunction(
    (wanted) => {
      const pages = [...document.querySelectorAll('embedpdf-viewer')].map((element) => {
        try {
          return element.viewer.get('stage').getPageCount();
        } catch {
          return 0; // Its document is still loading.
        }
      });
      return pages.length === wanted && pages.every((n) => n > 0);
    },
    count,
    { timeout: 20_000 },
  );

test('an element in the HTML shows its document', async () => {
  const { tab, errors } = await open('/element.html');
  await shown(tab, 1);
  assert.deepEqual(errors, []);
  await tab.close();
});

test('an element in the HTML and createViewer() work side by side', async () => {
  const { tab, errors } = await open('/beside.html');
  await shown(tab, 2);
  assert.deepEqual(errors, []);
  await tab.close();
});

test('an element made after initKernel() shows its config', async () => {
  const { tab, errors } = await open('/config.html');
  await shown(tab, 1);
  assert.equal(await tab.evaluate(() => window.defined), true);
  assert.deepEqual(errors, []);
  await tab.close();
});

test('initKernel() resolves before an element in the HTML is ready, in time to listen', async () => {
  const { tab, errors } = await open('/listener.html');
  await shown(tab, 1);
  assert.deepEqual(await tab.evaluate(() => [window.early, window.ready]), [false, true]);
  assert.deepEqual(errors, []);
  await tab.close();
});

test('an element made before the kernel is there shows its src property', async () => {
  const { tab, errors } = await open('/property.html');
  await shown(tab, 1);
  assert.deepEqual(errors, []);
  await tab.close();
});

test('an element in the HTML takes a property set before the kernel is there', async () => {
  const { tab, errors } = await open('/theme.html');
  await shown(tab, 1);
  const theme = () => document.querySelector('embedpdf-viewer').theme;
  assert.equal(await tab.evaluate(theme), 'dark');
  assert.deepEqual(errors, []);
  await tab.close();
});

test('several elements, with attributes and with properties, all show their document', async () => {
  const { tab, errors } = await open('/several.html');
  await shown(tab, 4);
  assert.deepEqual(errors, []);
  await tab.close();
});

test("a property set while the kernel's wasm is still loading counts", async () => {
  let answer;
  const held = new Promise((ok) => (answer = ok));
  const { tab, errors } = await open('/element.html', (tab) =>
    tab.route('**/epdf_web_bg.wasm', async (route) => {
      await held;
      await route.continue();
    }),
  );
  const defined = await tab.evaluate(() => {
    document.querySelector('embedpdf-viewer').config = { src: '/sample.pdf', theme: 'dark' };
    return customElements.get('embedpdf-viewer') !== undefined;
  });
  assert.equal(defined, false, 'the property was set too late to prove anything');
  answer();
  await shown(tab, 1);
  const theme = () => document.querySelector('embedpdf-viewer').theme;
  assert.equal(await tab.evaluate(theme), 'dark');
  assert.deepEqual(errors, []);
  await tab.close();
});

test('a kernel that fails to load is reported in the console, and tried again', async () => {
  const { tab, errors } = await open('/later.html', (tab) =>
    tab.route('**/epdf_web_bg.wasm', (route) => route.fulfill({ status: 500, body: 'no' })),
  );
  const deadline = Date.now() + 10_000;
  const told = () => errors.some((text) => text.includes('the Rust kernel failed to load'));
  while (!told() && Date.now() < deadline) await tab.waitForTimeout(50);
  assert.ok(told(), `the console says: ${JSON.stringify(errors)}`);
  await tab.unroute('**/epdf_web_bg.wasm');
  await tab.evaluate(() => window.start());
  await shown(tab, 1);
  await tab.close();
});
