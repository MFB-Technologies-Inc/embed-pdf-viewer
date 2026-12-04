import fs from 'node:fs';

import { expect, test } from 'vitest';

import { convertGuide } from '../../content/scripts/native-guide.mjs';
import { inventory, nativeGuideInputs } from '../../content/scripts/native-import.mjs';
import { verifyPublicMarkdown } from '../../content/scripts/native-fidelity.mjs';
import { renderDocsMarkdownWith } from '../src/docs-markdown';

test('the native guide keeps its original content in the standard public Markdown renderer', () => {
  const origin = 'https://www.embedpdf.com';
  const canonicalPath = '/docs/native/android/getting-started';
  const page = { platform: 'android', source: 'platforms/android/docs/getting-started.md' };
  const source =
    [
      '# Getting started',
      '',
      'Read the [existing guide][guide].',
      '',
      '[guide]: concepts.md',
      '',
      '```kotlin',
      'println("PDF")',
      '```',
    ].join('\n') + '\n';
  const inputs = { link: () => '/docs/native/android/concepts' };
  const mdx = convertGuide(page, source, inputs);
  const markdown = renderDocsMarkdownWith(
    {
      siteOrigin: origin,
      engine: 'local',
      resolveExampleFiles: () => null,
      readCodeFile: () => null,
      isFramework: () => false,
    },
    { sourceCode: mdx, canonicalPath, metadata: { title: 'Getting started' } },
  );
  expect(markdown).toContain('https://www.embedpdf.com/docs/native/android/concepts.md');
  expect(() =>
    verifyPublicMarkdown(page, source, markdown, inputs, { origin, canonicalPath }),
  ).not.toThrow();
});

test.skipIf(!process.env.NATIVE_DOCS_REFERENCE_INDEX)(
  'all pinned guides retain their content through the public Markdown renderer',
  () => {
    const index = process.env.NATIVE_DOCS_REFERENCE_INDEX!;
    const references = JSON.parse(fs.readFileSync(index, 'utf8'));
    const manifest = inventory();
    const inputs = nativeGuideInputs(manifest, references);
    const origin = 'https://www.embedpdf.com';
    const site = {
      siteOrigin: origin,
      engine: 'local' as const,
      resolveExampleFiles: () => null,
      readCodeFile: () => null,
      isFramework: () => false,
    };
    const content = new URL('../../content/native/', import.meta.url);
    for (const page of manifest.pages) {
      const mdx = fs.readFileSync(new URL(page.destination, content), 'utf8');
      const canonicalPath = '/docs/native/' + page.destination.replace(/(?:\/index)?\.mdx$/, '');
      const title = JSON.parse(mdx.match(/^title: (.+)$/m)?.[1] ?? 'null');
      const markdown = renderDocsMarkdownWith(site, {
        sourceCode: mdx,
        canonicalPath,
        metadata: { title },
      });
      verifyPublicMarkdown(page, inputs.read(page.source), markdown, inputs, {
        origin,
        canonicalPath,
      });
    }
  },
  60_000,
);

test.each(['apple', 'android', 'dotnet'])(
  'the %s symbol anchors survive the public Markdown renderer',
  (platform) => {
    const dir = new URL('../../content/native/' + platform + '/reference/', import.meta.url);
    let anchors = 0;
    let sourceAnchors = 0;
    for (const name of fs.readdirSync(dir).filter((file) => file.endsWith('.mdx'))) {
      const sourceCode = fs.readFileSync(new URL(name, dir), 'utf8');
      sourceAnchors += [...sourceCode.matchAll(/<a id="api-[a-f0-9]{24}"\s*\/>/g)].length;
      const markdown = renderDocsMarkdownWith(
        {
          siteOrigin: 'https://www.embedpdf.com',
          engine: 'local',
          resolveExampleFiles: () => null,
          readCodeFile: () => null,
          isFramework: () => false,
        },
        {
          sourceCode,
          canonicalPath: '/docs/native/' + platform + '/reference/' + name.replace(/\.mdx$/, ''),
        },
      );
      anchors += [...markdown.matchAll(/<a id="api-[a-f0-9]{24}"><\/a>/g)].length;
    }
    expect(sourceAnchors).toBeGreaterThan(0);
    expect(anchors).toBe(sourceAnchors);
  },
  120_000,
);
