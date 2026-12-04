import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { parseNativeYaml } from '../../kit/mdx/native-markdown.mjs';

function fields(source, keys) {
  return Object.fromEntries(
    keys.filter((key) => source[key] !== undefined).map((key) => [key, source[key]]),
  );
}

export function swiftReference(node, target) {
  const { metadata, identifier } = node;
  if (!identifier?.url || !metadata) return null;
  const id =
    metadata.externalID ??
    (metadata.role === 'collectionGroup' ? 'collection:' + identifier.url : null);
  if (!id) return null;
  const sections = node.primaryContentSections ?? [];
  const declaration = sections
    .filter(({ kind }) => kind === 'declarations')
    .flatMap(({ declarations }) =>
      declarations.map(({ tokens }) => tokens.map(({ text }) => text).join('')),
    );
  return {
    platform: 'apple',
    target,
    id,
    route: identifier.url,
    module: metadata.modules?.[0]?.name,
    title: metadata.title,
    kind: metadata.symbolKind,
    declaration,
    availability: metadata.platforms ?? [],
    documentation: {
      ...fields(node, [
        'abstract',
        'deprecationSummary',
        'topicSections',
        'relationshipsSections',
        'seeAlsoSections',
      ]),
      sections: sections.filter(({ kind }) => kind !== 'declarations'),
    },
    references: Object.fromEntries(
      Object.entries(node.references ?? {}).map(([id, reference]) => [
        id,
        fields(reference, ['title', 'url', 'kind', 'type']),
      ]),
    ),
  };
}

export const dotnetRelationships = {
  inheritance: 'Inheritance',
  derivedClasses: 'Derived',
  implements: 'Implements',
  inheritedMembers: 'Inherited Members',
  extensionMethods: 'Extension Methods',
};

export function dotnetReference(item, externalReferences = {}, names = new Map()) {
  if (!item?.uid || !item.name) return null;
  return {
    platform: 'dotnet',
    id: item.uid,
    commentId: item.commentId,
    module: item.assemblies?.[0] ?? item.namespace ?? item.uid,
    title: item.name,
    kind: item.type,
    owner: item.parent,
    overload: item.overload,
    declaration: item.syntax?.content ?? '',
    visualBasicDeclaration: item.syntax?.['content.vb'],
    relationships: Object.fromEntries(
      Object.keys(dotnetRelationships).flatMap((section) =>
        item[section]?.length
          ? [[section, item[section].map((uid) => ({ uid, label: names.get(uid) ?? uid }))]]
          : [],
      ),
    ),
    externalReferences,
    documentation: {
      ...fields(item, [
        'summary',
        'remarks',
        'example',
        'exceptions',
        'seealso',
        'seeAlso',
        'deprecated',
      ]),
      ...fields(item.syntax ?? {}, ['parameters', 'typeParameters', 'return']),
    },
  };
}

const lexical = (left, right) => (left < right ? -1 : left > right ? 1 : 0);

function canonical(value) {
  if (Array.isArray(value)) return value.map(canonical);
  if (value === null || typeof value !== 'object') return value;
  return Object.fromEntries(
    Object.keys(value)
      .sort()
      .map((key) => [key, canonical(value[key])]),
  );
}

function walk(directory) {
  return fs
    .readdirSync(directory, { withFileTypes: true })
    .sort((a, b) => lexical(a.name, b.name))
    .flatMap((child) => {
      const file = path.join(directory, child.name);
      return child.isDirectory() ? walk(file) : [file];
    });
}

function add(records, record, key, file) {
  if (!record) return;
  const previous = records.get(key);
  if (previous && JSON.stringify(canonical(previous)) !== JSON.stringify(canonical(record))) {
    throw new Error(file + ': conflicting reference for ' + record.id);
  }
  records.set(key, record);
}

export function snapshotSwift(archiveRoot) {
  const records = new Map();
  for (const target of ['ios', 'macos']) {
    const root = path.join(archiveRoot, target);
    const archives = fs
      .readdirSync(root)
      .filter((name) => name.endsWith('.doccarchive'))
      .sort();
    if (!archives.length) throw new Error('No DocC archives found for ' + target);
    for (const bundle of archives) {
      const directory = path.join(root, bundle, 'data', 'documentation');
      for (const file of walk(directory).filter((name) => name.endsWith('.json'))) {
        const record = swiftReference(JSON.parse(fs.readFileSync(file, 'utf8')), target);
        add(records, record, target + ':' + record?.route, file);
      }
    }
  }
  if (!records.size) throw new Error('DocC yielded no reference records');
  return [...records.values()].sort(
    (a, b) => lexical(a.route, b.route) || lexical(a.target, b.target),
  );
}

export function snapshotDotnet(metadataRoot) {
  const records = new Map();
  for (const file of walk(metadataRoot).filter((name) => name.endsWith('.yml'))) {
    const source = fs.readFileSync(file, 'utf8');
    if (!source.startsWith('### YamlMime:ManagedReference')) continue;
    const { items = [], references = [] } = parseNativeYaml(source);
    const names = new Map(
      references.map(({ uid, name, nameWithType }) => [uid, nameWithType ?? name]),
    );
    for (const item of items) {
      const urls = Object.fromEntries(
        references
          .filter(({ href }) => href && /^https?:/.test(href))
          .map(({ uid, name, href }) => [uid, { title: name, url: href }]),
      );
      add(records, dotnetReference(item, urls, names), item.uid, file);
    }
  }
  if (!records.size) throw new Error('DocFX yielded no reference records');
  return [...records.values()].sort((a, b) => lexical(a.id, b.id));
}

export function snapshotAndroid(modelRoot) {
  const records = new Map();
  const directories = [
    modelRoot,
    ...fs
      .readdirSync(modelRoot, { withFileTypes: true })
      .filter((entry) => entry.isDirectory())
      .map((entry) => path.join(modelRoot, entry.name))
      .sort(),
  ];
  for (const directory of directories) {
    const file = path.join(directory, 'reference-model.json');
    if (!fs.existsSync(file)) continue;
    const items = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (!Array.isArray(items) || !items.length) throw new Error(file + ': empty Dokka module');
    for (const item of items) {
      if (!item.id || !item.module) throw new Error(file + ': missing Dokka symbol identity');
      add(records, { platform: 'android', ...item }, item.module + ':' + item.id, file);
    }
  }
  if (!records.size) throw new Error('Dokka yielded no reference records');
  return [...records.values()].sort((a, b) => lexical(a.module, b.module) || lexical(a.id, b.id));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { values } = parseArgs({
    options: {
      docc: { type: 'string' },
      dokka: { type: 'string' },
      docfx: { type: 'string' },
      out: { type: 'string' },
    },
  });
  const sources = { docc: snapshotSwift, docfx: snapshotDotnet, dokka: snapshotAndroid };
  const selected = Object.keys(sources).filter((key) => values[key]);
  if (selected.length !== 1 || !values.out) {
    throw new Error('Provide one of --docc, --docfx or --dokka and an --out path');
  }
  const input = selected[0];
  const records = sources[input](values[input]);
  fs.writeFileSync(values.out, JSON.stringify(canonical(records), null, 2) + '\n');
  console.log('Exported ' + records.length + ' native reference records');
}
