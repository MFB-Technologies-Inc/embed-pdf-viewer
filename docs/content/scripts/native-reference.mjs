import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { gunzipSync } from 'node:zlib';

import { parseNativeMarkdown, writeNativeMdx } from '../../kit/mdx/native-markdown.mjs';

import { inventory } from './native-import.mjs';
import { dotnetRelationships } from './native-reference-data.mjs';
import { swiftDocumentation } from './native-reference-swift.mjs';
import { kotlinDocumentation } from './native-reference-kotlin.mjs';

const language = { apple: 'swift', android: 'kotlin', dotnet: 'csharp' };
const text = (value) => ({ type: 'text', value });
const heading = (depth, value) => ({ type: 'heading', depth, children: [text(value)] });
const code = (lang, value) => ({ type: 'code', lang, value });
const lexical = (left, right) => (left < right ? -1 : left > right ? 1 : 0);

function moduleSlug(module) {
  return module
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

function anchor(id) {
  return 'api-' + createHash('sha256').update(id).digest('hex').slice(0, 24);
}

function anchorNode(id) {
  return {
    type: 'mdxJsxFlowElement',
    name: 'a',
    attributes: [{ type: 'mdxJsxAttribute', name: 'id', value: id }],
    children: [],
  };
}

function dotnetDocumentation({ documentation, externalReferences, relationships }, byId) {
  const body = [];
  const parse = (source) => {
    if (!source) return [];
    const normalized = source.replace(
      /<xref href="([^"]+)"[^>]*>(.*?)<\/xref>/g,
      (_, encodedUid, label) => {
        const uid = decodeURIComponent(encodedUid);
        const target = byId.get('dotnet:' + uid) ?? externalReferences?.[uid];
        if (!target) throw new Error('Unresolved DocFX xref ' + uid);
        const title = (label || target.title).replace(/[^\p{L}\p{N}\s]/gu, (char) => {
          return '&#' + char.codePointAt(0) + ';';
        });
        return '[' + title + '](' + target.url + ')';
      },
    );
    return parseNativeMarkdown(normalized).children;
  };
  const add = (title, source) => {
    if (!source) return;
    body.push(heading(4, title), ...parse(source));
  };
  body.push(...parse(documentation.summary));
  add('Remarks', documentation.remarks);
  for (const example of documentation.example ?? []) add('Example', example);
  for (const parameter of documentation.parameters ?? []) add(parameter.id, parameter.description);
  for (const parameter of documentation.typeParameters ?? [])
    add(parameter.id, parameter.description);
  add('Returns', documentation.return?.description);
  for (const exception of documentation.exceptions ?? [])
    add(exception.type, exception.description);
  for (const [section, title] of Object.entries(dotnetRelationships)) {
    const entries = relationships?.[section];
    if (!entries?.length) continue;
    body.push(heading(3, title), {
      type: 'list',
      ordered: false,
      children: entries.map(({ uid, label }) => {
        const target = byId.get('dotnet:' + uid) ?? externalReferences?.[uid];
        const children = [text(label)];
        const content = target?.url ? [{ type: 'link', url: target.url, children }] : children;
        return { type: 'listItem', children: [{ type: 'paragraph', children: content }] };
      }),
    });
  }
  return body;
}

function declarationNodes(record) {
  if (!record.declaration) return [];
  const declarations = Array.isArray(record.declaration)
    ? record.declaration
    : [record.declaration];
  const nodes = declarations.map((item) => code(language[record.platform], item));
  if (record.visualBasicDeclaration) nodes.push(code('vb', record.visualBasicDeclaration));
  return nodes;
}

export function renderNativeReference(records, { samples, guides = new Map() } = {}) {
  const byId = new Map(guides);
  const symbols = new Map();
  const swiftAliases = new Map();
  const modules = new Map();
  const sorted = [...records].sort(
    (a, b) =>
      lexical(a.platform, b.platform) ||
      lexical(a.module, b.module) ||
      lexical(a.id, b.id) ||
      lexical(a.target ?? '', b.target ?? '') ||
      lexical(a.route ?? '', b.route ?? ''),
  );
  for (const record of sorted) {
    const key =
      record.platform === 'android'
        ? 'android:' + record.module + ':' + record.id
        : record.platform === 'apple'
          ? 'apple:' + record.target + ':' + record.route
          : record.platform + ':' + record.id;
    const slug = moduleSlug(record.module);
    const route = record.platform + '/reference/' + slug;
    const id = anchor(key);
    if (!slug || byId.has(key)) throw new Error('Invalid or duplicate reference ' + key);
    const url = '/docs/native/' + route + '#' + id;
    const target = { title: record.title, url };
    byId.set(key, target);
    if (record.platform === 'apple') {
      byId.set('apple:' + record.route, target);
      const referencePath = record.route.split('/documentation/')[1];
      if (referencePath) byId.set('apple:path:' + referencePath, target);
      for (const declaration of record.declaration ?? []) {
        const alias = declaration.match(/^typealias [^=]+ = (EmbedPDFBindings\.[\w]+)$/)?.[1];
        if (!alias) continue;
        const previous = swiftAliases.get(alias);
        if (previous && previous.path !== referencePath) {
          throw new Error('Ambiguous Swift binding alias ' + alias);
        }
        swiftAliases.set(alias, { path: referencePath, target });
      }
    }
    if (record.platform === 'android') {
      const alias = 'android:' + record.id;
      byId.set(alias, byId.has(alias) ? null : target);
      const callable = record.id.match(/^([^/]+\/[^/]+\/[^/]+)\//)?.[1];
      if (callable) {
        const name = 'android:' + record.module + ':callable:' + callable;
        byId.set(name, byId.has(name) ? null : target);
      }
    }
    symbols.set(key, url);
    const module = modules.get(route) ?? { title: record.module, records: [] };
    if (module.title !== record.module) throw new Error('Conflicting module slug ' + route);
    let overloadAnchor;
    if (record.platform === 'dotnet' && record.overload) {
      const overload = 'dotnet:' + record.overload;
      if (!byId.has(overload)) {
        overloadAnchor = anchor(overload);
        const overloadUrl = '/docs/native/' + route + '#' + overloadAnchor;
        byId.set(overload, { title: record.overload.slice(0, -1), url: overloadUrl });
        symbols.set(overload, overloadUrl);
      }
    }
    module.records.push({ record, id, overloadAnchor });
    modules.set(route, module);
  }
  for (const [alias, { target }] of swiftAliases) byId.set('apple:binding:' + alias, target);
  const pages = new Map();
  for (const [route, module] of modules) {
    const children = [heading(1, module.title)];
    for (const { record, id, overloadAnchor } of module.records) {
      const adapter = {
        apple: () => swiftDocumentation(record, { byId }),
        dotnet: () => dotnetDocumentation(record, byId),
        android: () => kotlinDocumentation(record, { byId, samples }),
      }[record.platform];
      if (!adapter) throw new Error('No reference markup adapter for ' + record.platform);
      if (overloadAnchor) children.push(anchorNode(overloadAnchor));
      children.push(
        anchorNode(id),
        heading(2, record.title),
        ...declarationNodes(record),
        ...adapter(),
      );
    }
    const source =
      '---\ntitle: ' +
      JSON.stringify(module.title) +
      '\n---\n\n' +
      writeNativeMdx({ type: 'root', children });
    pages.set(route + '.mdx', source);
  }
  return { pages, symbols };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { values } = parseArgs({
    options: {
      snapshot: { type: 'string', multiple: true },
      out: { type: 'string' },
      'sample-index': { type: 'string' },
    },
  });
  if (!values.snapshot?.length || !values.out) {
    throw new Error('Provide --snapshot <export.json> and --out <directory>');
  }
  const read = (file) => {
    const source = fs.readFileSync(file);
    return JSON.parse(
      file.endsWith('.gz') ? gunzipSync(source).toString('utf8') : source.toString('utf8'),
    );
  };
  const samples = values['sample-index']
    ? new Map(Object.entries(read(values['sample-index'])))
    : undefined;
  const records = values.snapshot.flatMap(read);
  const guides = new Map();
  if (records.some((record) => record.platform === 'apple')) {
    for (const page of inventory().pages) {
      const component = page.source.match(/\/([^/]+)\.docc\/([^/]+)\.md$/);
      if (!component) continue;
      const [, module, article] = component;
      const id = module === article ? module : module + '/' + article;
      const url = '/docs/native/' + page.destination.replace(/(?:\/index)?\.mdx$/, '');
      guides.set('apple:path:' + id, { url, title: article });
    }
  }
  const { pages, symbols } = renderNativeReference(records, { samples, guides });
  for (const [file, source] of pages) {
    const target = path.join(values.out, file);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, source);
  }
  fs.writeFileSync(
    path.join(values.out, 'reference-symbols.json'),
    JSON.stringify(Object.fromEntries(symbols), null, 2) + '\n',
  );
  console.log('Rendered ' + pages.size + ' reference pages with ' + symbols.size + ' symbols');
}
