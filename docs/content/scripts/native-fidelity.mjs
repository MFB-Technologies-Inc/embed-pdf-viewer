import assert from 'node:assert/strict';
import {
  parseNativeMarkdown,
  parseNativeMdx,
  parseNativeYaml,
} from '../../kit/mdx/native-markdown.mjs';
import { guideTree } from './native-guide.mjs';

function content(node) {
  if (Array.isArray(node)) return node.map(content);
  if (!node || typeof node !== 'object') return node;
  return Object.fromEntries(
    Object.keys(node)
      .sort()
      .flatMap((key) => {
        if (key === 'position' || key === 'data' || node[key] == null) return [];
        return [[key, content(node[key])]];
      }),
  );
}

export function verifyGuide(page, source, emitted, inputs) {
  const expected = guideTree(page, source, inputs);
  const restored = parseNativeMdx(emitted);
  if (expected.title) {
    const frontmatter = restored.children.shift();
    assert.deepEqual(
      [frontmatter?.type, parseNativeYaml(frontmatter?.value ?? '')],
      [
        'yaml',
        {
          title: expected.title,
          ...(Object.keys(expected.sampleSources).length
            ? { sampleSources: expected.sampleSources }
            : {}),
        },
      ],
      page.source + ': title content differs',
    );
  }
  assert.deepEqual(content(restored), content(expected.tree), page.source + ': content differs');
}

// The public Markdown formatter adds source metadata and writes docs links as absolute .md URLs.
// Compare it with the same source contract after removing only that documented wire formatting.
export function verifyPublicMarkdown(page, source, markdown, inputs, { origin, canonicalPath }) {
  const parsed = parseNativeMarkdown(markdown);
  const frontmatter = parsed.children.shift();
  assert.equal(frontmatter?.type, 'yaml', page.source + ': missing Markdown metadata');
  const metadata = parseNativeYaml(frontmatter.value);
  assert.equal(
    metadata.source,
    origin + canonicalPath,
    page.source + ': incorrect Markdown source',
  );
  const expected = guideTree(page, source, inputs);
  assert.equal(metadata.title, expected.title, page.source + ': title content differs');

  function normalizeLinks(node) {
    if (node.type === 'link' || node.type === 'image') {
      const url = new URL(node.url, origin + canonicalPath);
      if (
        node.type === 'link' &&
        url.origin === origin &&
        url.pathname.startsWith('/docs/') &&
        !url.pathname.split('/').at(-1).includes('.')
      ) {
        url.pathname = url.pathname.replace(/\/$/, '') + '.md';
      }
      node.url = url.href;
    }
    node.children?.forEach(normalizeLinks);
  }

  normalizeLinks(expected.tree);
  assert.deepEqual(
    content(parsed),
    content(expected.tree),
    page.source + ': public Markdown content differs',
  );
}
