import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const importer = path.join(root, 'docs/content/scripts/native-import.mjs');
const sourceRef = '057eecca13ffebef72209a33797fd3b7f472230f';

test('inventories every native guide independently and emits stable routes', (t) => {
  const workingDir = fs.mkdtempSync(path.join(os.tmpdir(), 'native-docs-test-'));
  t.after(() => fs.rmSync(workingDir, { force: true, recursive: true }));

  const readInventory = (file) => {
    execFileSync(process.execPath, [importer, '--source-ref', sourceRef, '--inventory', file], {
      cwd: root,
    });
    return fs.readFileSync(file, 'utf8');
  };

  const manifest = readInventory(path.join(workingDir, 'first.json'));
  assert.equal(manifest, readInventory(path.join(workingDir, 'second.json')));
  const { source, pages } = JSON.parse(manifest);
  assert.equal(source, sourceRef);
  assert.equal(pages.length, 47);
  assert.equal(new Set(pages.map((page) => page.source)).size, pages.length);
  assert.equal(new Set(pages.map((page) => page.destination)).size, pages.length);
  for (const [platform, destination] of [
    ['apple', 'apple/getting-started.mdx'],
    ['android', 'android/getting-started.mdx'],
    ['dotnet', 'dotnet/articles/getting-started.mdx'],
  ]) {
    const page = pages.find((entry) => entry.destination === destination);
    assert.equal(page.platform, platform);
    assert.match(page.blob, /^[0-9a-f]{40}$/);
    // The package page is the source of the platform README, so it isn't imported from it.
    assert.ok(!pages.some((entry) => entry.destination === platform + '/package-readme.mdx'));
  }
});

test('preserves guide wording and expands only explicitly mapped source includes', async () => {
  const { convertGuide } = await import('./native-guide.mjs');
  const { verifyGuide } = await import('./native-fidelity.mjs');
  const source =
    [
      '# Getting started',
      '',
      'Open **this** PDF and keep `<tag>`.',
      '',
      '## Example',
      '',
      '[Install the SDK](installing.md).',
      '',
      '[!code-csharp[](../../samples/Example.cs#open)]',
      '',
      '| Mode | Status |',
      '| ---- | ------ |',
      '| Local | Ready |',
    ].join('\n') + '\n';
  const page = { platform: 'dotnet', source: 'platforms/dotnet/docs/articles/getting-started.md' };
  const inputs = {
    link: (href) => {
      assert.equal(href, 'installing.md');
      return '/docs/native/dotnet/articles/installing';
    },
    snippet: (selector) => {
      assert.equal(selector, '../../samples/Example.cs#open');
      return { language: 'csharp', code: 'Open();' };
    },
  };
  const result = convertGuide(page, source, inputs);
  assert.match(result, /\/docs\/native\/dotnet\/articles\/installing/);
  assert.match(result, /```csharp\nOpen\(\);\n```/);
  assert.doesNotThrow(() => verifyGuide(page, source, result, inputs));
  for (const modified of [
    result.replace('Open **this** PDF', 'Open **that** PDF'),
    result.replace('## Example', '## Examples'),
    result.replace('Install the SDK', 'Install it'),
    result.replace('Open();', 'Close();'),
    result.replace('Local', 'Cloud'),
  ]) {
    assert.throws(() => verifyGuide(page, source, modified, inputs), /content differs/);
  }
});

test('reference records preserve symbol identity, text and target availability', async () => {
  const { dotnetReference, swiftReference } = await import('./native-reference-data.mjs');
  const swift = swiftReference(
    {
      identifier: { url: 'doc://EmbedPDFUI/documentation/EmbedPDFUI/Reader' },
      metadata: {
        externalID: 's:Reader',
        symbolKind: 'struct',
        title: 'Reader',
        modules: [{ name: 'EmbedPDFUI' }],
        platforms: [{ name: 'iOS', introducedAt: '17.0' }],
        sourceFileURI: 'file:///machine/checkout/Reader.swift',
      },
      abstract: [{ type: 'text', text: 'Show a PDF.' }],
      primaryContentSections: [
        {
          kind: 'declarations',
          declarations: [{ tokens: [{ text: 'struct Reader' }] }],
        },
      ],
    },
    'ios',
  );
  assert.equal(swift.id, 's:Reader');
  assert.equal(swift.target, 'ios');
  assert.deepEqual(swift.documentation.abstract, [{ type: 'text', text: 'Show a PDF.' }]);
  assert.deepEqual(swift.availability, [{ name: 'iOS', introducedAt: '17.0' }]);
  assert.ok(!JSON.stringify(swift).includes('file:///machine'));

  const dotnet = dotnetReference({
    uid: 'EmbedPDF.Viewer.Open(System.String)',
    commentId: 'M:EmbedPDF.Viewer.Open(System.String)',
    name: 'Open(string)',
    assemblies: ['EmbedPDF.Viewer'],
    type: 'Method',
    parent: 'EmbedPDF.Viewer',
    summary: 'Open a document.',
    syntax: {
      content: 'public void Open(string path)',
      parameters: [{ id: 'path', description: 'The path.' }],
    },
    source: { path: '/machine/checkout/Viewer.cs' },
  });
  assert.equal(dotnet.id, 'EmbedPDF.Viewer.Open(System.String)');
  assert.equal(dotnet.documentation.summary, 'Open a document.');
  assert.deepEqual(dotnet.documentation.parameters, [{ id: 'path', description: 'The path.' }]);
  assert.ok(!JSON.stringify(dotnet).includes('/machine/checkout'));
});

test('renders native reference signatures and prose with stable symbol routes', async () => {
  const { renderNativeReference } = await import('./native-reference.mjs');
  const records = [
    {
      platform: 'dotnet',
      module: 'EmbedPDF.Viewer',
      id: 'Viewer.Open(System.String)',
      overload: 'Viewer.Open*',
      relationships: {
        inheritedMembers: [{ uid: 'Viewer.Open(System.Uri)', label: 'Viewer.Open(Uri)' }],
      },
      visualBasicDeclaration: 'Public Sub Open(path As String)',
      title: 'Open(string)',
      declaration: 'public void Open(string path)',
      documentation: {
        summary: 'Open a document.',
        parameters: [{ id: 'path', description: 'The path.' }],
      },
    },
    {
      platform: 'dotnet',
      module: 'EmbedPDF.Viewer',
      id: 'Viewer.Open(System.Uri)',
      overload: 'Viewer.Open*',
      title: 'Open(Uri)',
      declaration: 'public void Open(Uri url)',
      documentation: { summary: 'Open an address.' },
    },
  ];
  const { pages, symbols } = renderNativeReference(records);
  const key = 'dotnet/reference/embedpdf-viewer.mdx';
  assert.equal(pages.size, 1);
  const mdx = pages.get(key);
  assert.match(mdx, /public void Open\(string path\)/);
  assert.match(mdx, /Open a document\./);
  assert.match(mdx, /The path\./);
  assert.match(mdx, /Open an address\./);
  const url = symbols.get('dotnet:Viewer.Open(System.String)');
  const second = symbols.get('dotnet:Viewer.Open(System.Uri)');
  assert.notEqual(url, second);
  const overload = symbols.get('dotnet:Viewer.Open*');
  assert.notEqual(url, overload);
  assert.equal(mdx.split(overload.split('#')[1]).length, 2);
  assert.ok(mdx.includes(second));
  assert.match(mdx, /Inherited Members/);
  assert.match(mdx, /Public Sub Open/);
  assert.deepEqual(renderNativeReference(records.toReversed()), { pages, symbols });
});

test('renders Kotlin and Swift source documentation and retains links to symbols', async () => {
  const { renderNativeReference } = await import('./native-reference.mjs');
  const swiftId = 'doc://EmbedPDF/documentation/EmbedPDF/Viewer';
  const records = [
    {
      platform: 'android',
      module: 'embedpdf',
      id: 'PdfViewer',
      title: 'PdfViewer',
      documentation: {
        main: [
          {
            type: 'Description',
            root: {
              type: 'P',
              children: [{ type: 'Text', text: 'Open and render documents.', children: [] }],
            },
          },
          { type: 'Sample', name: 'com.embedpdf.samples.openDocument' },
        ],
      },
    },
    {
      platform: 'apple',
      target: 'macos',
      module: 'EmbedPDF',
      id: 's:Viewer',
      route: swiftId,
      title: 'Viewer',
      declaration: ['public struct Viewer'],
      references: {},
      documentation: {
        abstract: [{ type: 'text', text: 'A Swift viewer.' }],
        sections: [
          {
            kind: 'content',
            content: [
              {
                type: 'paragraph',
                inlineContent: [
                  { type: 'reference', identifier: swiftId, overridingTitle: 'Viewer' },
                ],
              },
              { type: 'codeListing', syntax: 'swift', code: ['let viewer = Viewer()'] },
            ],
          },
        ],
      },
    },
  ];

  assert.throws(() => renderNativeReference(records), /Unresolved compiled Dokka sample/);
  const { pages, symbols } = renderNativeReference(records, {
    samples: new Map([['com.embedpdf.samples.openDocument', 'viewer.open(bytes)']]),
  });
  assert.match(pages.get('android/reference/embedpdf.mdx'), /Open and render documents\./);
  assert.match(pages.get('android/reference/embedpdf.mdx'), /viewer\.open\(bytes\)/);
  const swift = pages.get('apple/reference/embedpdf.mdx');
  assert.match(swift, /A Swift viewer\./);
  assert.match(swift, /let viewer = Viewer\(\)/);
  assert.ok(swift.includes(symbols.get('apple:macos:' + swiftId)));
});

test('expands a named slice of a Swift snippet, and leaves slice markers out of the whole one', async () => {
  const { convertGuide } = await import('./native-guide.mjs');
  const { sampleFor } = await import('./native-snippets.mjs');
  const code = [
    '// Create fields.',
    '',
    '// snippet.hide',
    'import EmbedPDF',
    '// snippet.show',
    '// snippet.open',
    'open()',
    '// snippet.end',
    'func body() {',
    '  // snippet.fill',
    '  // snippet.hide',
    '  secret()',
    '  // snippet.show',
    '  fill()',
    '  // snippet.end',
    '}',
  ].join('\n');
  const page = { platform: 'apple', source: 'platforms/apple/EmbedPDF/Sources/A/A.docc/Forms.md' };
  const read = (file) => {
    assert.equal(file, 'platforms/apple/EmbedPDF/Snippets/Forms/Fill.swift');
    return code;
  };
  const inputs = { snippet: (selector, from) => sampleFor(selector, from, read) };
  const directive = (slice) => '@Snippet(path: "EmbedPDF/Snippets/Forms/Fill"' + slice + ')\n';
  assert.equal(
    convertGuide(page, directive(', slice: "fill"'), inputs).trim(),
    '```swift\nfill()\n```',
  );
  assert.equal(
    convertGuide(page, directive(''), inputs).trim(),
    '```swift\nopen()\nfunc body() {\n  fill()\n}\n```',
  );
  assert.throws(
    () => convertGuide(page, directive(', slice: "gone"'), inputs),
    /Expected one Swift snippet slice gone, found 0/,
  );
  const first = '// Fill.\n\n// snippet.fill\n// Kept.\nfill()\n// snippet.end';
  const early = { snippet: (selector, from) => sampleFor(selector, from, () => first) };
  assert.equal(
    convertGuide(page, directive(', slice: "fill"'), early).trim(),
    '```swift\n// Kept.\nfill()\n```',
  );
});
