import { createHash } from 'node:crypto';

import { parseNativeMarkdown, writeNativeMdx } from '../../kit/mdx/native-markdown.mjs';

const swiftSnippet = /^@Snippet\(path: "([^"#]+)"(?:, slice: "([\w-]+)")?\)$/;
const csSnippet = /^\[!code-csharp\[\]\(([^)]+)\)\]$/;
const androidSnippet = /^<!-- sample: ([\w.-]+\.kt#[\w-]+) -->$/;
const ticks = String.fromCharCode(96);
const codeHash = (code) => createHash('sha256').update(code).digest('hex');

function textOf(node) {
  return node.value ?? node.children?.map(textOf).join('') ?? '';
}

function charsOf(node, source) {
  return source.slice(node.position.start.offset, node.position.end.offset);
}

function fencedCode(snippet) {
  return { type: 'code', lang: snippet.language, meta: null, value: snippet.code };
}

function resolve(node, resolveTarget, selector, context) {
  try {
    return resolveTarget(selector, context);
  } catch (error) {
    throw new Error('line ' + node.position.start.line + ': ' + error.message, { cause: error });
  }
}

export function guideTree(page, source, inputs) {
  const tree = parseNativeMarkdown(source);
  const definitions = new Map();
  const sampleSources = {};
  for (const node of tree.children) {
    if (node.type === 'definition' && !definitions.has(node.identifier)) {
      definitions.set(node.identifier, node);
    }
  }
  const firstHeading = tree.children.find((node) => node.type === 'heading' && node.depth === 1);

  function visit(children) {
    return children.flatMap((node, i) => {
      const literal = charsOf(node, source);
      const android = page.platform === 'android';
      const marker = android && node.type === 'html' && literal.match(androidSnippet);
      if (marker) {
        const next = children[i + 1];
        const snippet = resolve(node, inputs.snippet, marker[1], page);
        if (
          next?.type !== 'code' ||
          next.lang !== snippet.language ||
          next.value !== snippet.code
        ) {
          throw new Error(
            'line ' + node.position.start.line + ': Kotlin fence differs from ' + marker[1],
          );
        }
        if (page.source === 'platforms/android/README.md') {
          const hash = codeHash(snippet.code);
          if (sampleSources[hash] && sampleSources[hash] !== marker[1]) {
            throw new Error('Multiple Android sample selectors for the same README fence');
          }
          sampleSources[hash] = marker[1];
        }
        return [];
      }

      if (node.type === 'paragraph') {
        const directive =
          page.platform === 'apple'
            ? literal.match(swiftSnippet)
            : page.platform === 'dotnet'
              ? literal.match(csSnippet)
              : null;
        if (directive) {
          const selector = directive[2] ? directive[1] + '#' + directive[2] : directive[1];
          return [fencedCode(resolve(node, inputs.snippet, selector, page))];
        }
        if (/^@(?:Snippet|Tutorial|TabNavigator)\b|^\[!code-/.test(literal)) {
          throw new Error('line ' + node.position.start.line + ': unsupported include ' + literal);
        }
      }

      if (
        page.platform === 'apple' &&
        node.type === 'inlineCode' &&
        literal.startsWith(ticks.repeat(2))
      ) {
        const target = resolve(node, inputs.reference, node.value, page);
        return [{ type: 'link', url: target.url, title: null, children: [node] }];
      }
      if (node.type === 'definition') {
        resolve(node, inputs.link, node.url, page);
        return [];
      }
      if (node.type === 'linkReference' || node.type === 'imageReference') {
        const definition = definitions.get(node.identifier);
        const image = node.type === 'imageReference';
        const target = resolve(node, inputs.link, definition.url, { ...page, image });
        const description = image ? { alt: node.alt } : { children: visit(node.children) };
        return [
          { type: image ? 'image' : 'link', url: target, title: definition.title, ...description },
        ];
      }
      if (node.type === 'link' || node.type === 'image') {
        const special = node.url.match(/^(doc|xref):(.+)$/);
        if (special) {
          const target = resolve(node, inputs.reference, special[2], page);
          const autolink = node.type === 'link' && literal.startsWith('<');
          return [
            {
              ...node,
              url: target.url,
              ...(autolink ? { children: [{ type: 'text', value: target.label }] } : {}),
            },
          ];
        }
        return [
          {
            ...node,
            url: resolve(node, inputs.link, node.url, { ...page, image: node.type === 'image' }),
          },
        ];
      }
      if (node.type === 'html' && /^<!--[^]*-->$/.test(literal)) {
        return [];
      }
      if (node.type === 'html') {
        throw new Error('line ' + node.position.start.line + ': unsupported raw markup ' + literal);
      }
      if (node.children && node !== firstHeading)
        return [{ ...node, children: visit(node.children) }];
      return [node];
    });
  }

  try {
    const children = visit(tree.children);
    return {
      title: firstHeading ? textOf(firstHeading) : '',
      sampleSources,
      tree: { type: 'root', children },
    };
  } catch (error) {
    throw new Error(page.source + ':' + error.message, { cause: error });
  }
}

export function convertGuide(page, source, inputs) {
  const { tree, title, sampleSources } = guideTree(page, source, inputs);
  const metadata = ['title: ' + JSON.stringify(title)];
  if (Object.keys(sampleSources).length) {
    metadata.push('sampleSources: ' + JSON.stringify(sampleSources));
  }
  const frontmatter = title ? ['---', ...metadata, '---', '', ''].join('\n') : '';
  return frontmatter + writeNativeMdx(tree);
}

export function addAndroidReadmeSampleMarkers(source, sampleSources) {
  const chunks = [];
  let offset = 0;
  for (const node of parseNativeMarkdown(source).children) {
    if (node.type !== 'code' || node.lang !== 'kotlin') continue;
    const selector = sampleSources?.[codeHash(node.value)];
    const marker = '<!-- sample: ' + selector + ' -->';
    if (!androidSnippet.test(marker))
      throw new Error('Missing source marker for a Kotlin README fence');
    const start = node.position.start.offset;
    chunks.push(source.slice(offset, start), marker + '\n');
    offset = start;
  }
  chunks.push(source.slice(offset));
  return chunks.join('');
}
