import path from 'node:path';

import { parseNativeMdx, parseNativeYaml } from '../../kit/mdx/native-markdown.mjs';

const platforms = { apple: 'Apple', android: 'Android', dotnet: '.NET' };
const sections = {
  ...platforms,
  articles: 'Articles',
  modules: 'Modules',
  reference: 'API reference',
  'embed-pdf-models': 'EmbedPDFModels',
  'embed-pdf-ui': 'EmbedPDFUI',
};

function addOrder(order, keys) {
  for (const [position, key] of keys.entries()) {
    if (!order.has(key)) order.set(key, position);
  }
}

function childrenOf(node, type) {
  return (node.type === type ? [node] : []).concat(
    ...(node.children ?? []).map((child) => childrenOf(child, type)),
  );
}

function pathFromNativeUrl(url) {
  return url.startsWith('/docs/native/')
    ? url.slice('/docs/native/'.length).split(/[?#]/, 1)[0]
    : null;
}

function fromToc(entries) {
  return entries.flatMap((entry) => (entry.items ? fromToc(entry.items) : [entry.href]));
}

function tsString(value) {
  const doubleQuoted = JSON.stringify(value);
  const singleQuoted =
    "'" + doubleQuoted.slice(1, -1).replaceAll('\\"', '"').replaceAll("'", "\\'") + "'";
  return singleQuoted.length <= doubleQuoted.length ? singleQuoted : doubleQuoted;
}

export function nativeNavigation(guides, dotnetToc) {
  const weight = new Map();
  const files = new Map();
  const directories = new Map();
  const toc = parseNativeYaml(dotnetToc);
  addOrder(
    weight,
    fromToc(toc)
      .filter(Boolean)
      .map((href) => 'dotnet/' + href.replace(/\.md$/, '')),
  );

  for (const [file, source] of guides) {
    const tree = parseNativeMdx(source);
    const meta = tree.children.find((node) => node.type === 'yaml');
    const title = meta ? parseNativeYaml(meta.value).title : path.basename(file, '.mdx');
    const parts = file.replace(/\.mdx$/, '').split('/');
    const last = parts.length - 1;
    for (const [i, key] of parts.entries()) {
      const folder = parts.slice(0, i).join('/');
      const current = directories.get(folder) ?? new Map();
      const label = i < last ? sections[key] : title;
      if (!current.has(key) || label) current.set(key, label ?? key);
      directories.set(folder, current);
    }
    if (parts.at(-1) === 'index') {
      const links = childrenOf(tree, 'link')
        .map((node) => pathFromNativeUrl(node.url))
        .filter(Boolean);
      addOrder(weight, links);
    }
  }

  for (const [folder, entries] of directories) {
    const rank = (key) =>
      key === 'index' ? -1 : (weight.get([folder, key].filter(Boolean).join('/')) ?? Infinity);
    const ordered = [...entries].sort(
      ([a], [b]) => rank(a) - rank(b) || (a < b ? -1 : a > b ? 1 : 0),
    );
    const lines = ordered.map(([key, title]) => {
      const property = /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(key) ? key : tsString(key);
      return '  ' + property + ': ' + tsString(title) + ',';
    });
    if (!folder) lines.unshift("  index: 'Native SDKs',");
    files.set(
      path.posix.join(folder, '_meta.ts'),
      ['export default {', ...lines, '};', ''].join('\n'),
    );
  }

  const links = Object.entries(platforms).map(
    ([id, name]) => '- [' + name + '](/docs/native/' + id + ')',
  );
  files.set(
    'index.mdx',
    ['---', 'title: Native SDKs', '---', '', '# Native SDKs', '', ...links, ''].join('\n'),
  );
  return files;
}
