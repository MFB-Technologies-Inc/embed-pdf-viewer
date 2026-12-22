import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';

import { parseNativeYaml } from '../../kit/mdx/native-markdown.mjs';
import { inventory } from './native-import.mjs';

const site = 'https://mfb-technologies-inc.github.io/embed-pdf-viewer';

function addAlias(aliases, name, target) {
  if (!Object.hasOwn(aliases, name)) aliases[name] = target;
  else if (aliases[name]?.url !== target.url) aliases[name] = null;
}

function swiftAliases(manifest, archives, symbols) {
  const guides = manifest.pages.filter(({ source }) => source.includes('.docc/'));
  const guideId = ({ source }) => {
    const [, module, article] = source.match(/\/([^/]+)\.docc\/([^/]+)\.md$/);
    return module === article ? module : module + '/' + article;
  };
  const routes = new Map(
    guides.map((page) => [
      guideId(page),
      '/docs/native/' + page.destination.replace(/(?:\/index)?\.mdx$/, ''),
    ]),
  );
  const aliases = Object.create(null);
  for (const page of guides) {
    const id = guideId(page);
    const module = id.split('/')[0];
    const file = path.join(
      archives,
      module + '.doccarchive/data/documentation',
      id.toLowerCase() + '.json',
    );
    if (!fs.existsSync(file)) continue;
    const article = JSON.parse(fs.readFileSync(file, 'utf8'));
    for (const ref of Object.values(article.references)) {
      if (!ref.identifier?.startsWith('doc://') || !ref.url?.startsWith('/documentation/'))
        continue;
      const targetId = ref.identifier.split('/documentation/')[1];
      const target = {
        label: ref.title,
        url:
          routes.get(targetId) ??
          symbols['apple:macos:' + ref.identifier] ??
          symbols['apple:ios:' + ref.identifier] ??
          site + '/swift' + ref.url,
      };
      const segments = targetId.split('/');
      const signature = ref.fragments?.map(({ text }) => text).join('') ?? '';
      const types = signature
        .match(/^[^(]+\(([^()]*)\)/)?.[1]
        .split(',')
        .map((parameter) => parameter.replace(/^.*?: /, '').trim());
      const parameters = types?.join(',').replaceAll(/\s/g, '');
      const protocolParameters = types
        ?.map((type) => type.replace(/^(?:some|any)\s+/, ''))
        .join(',')
        .replaceAll(/\s/g, '');
      const returnType = signature.match(/\s+->\s+(.+)$/)?.[1];
      const last = segments.length - 1;
      for (let i = 0; i < segments.length; i++) {
        const name = segments.slice(i).join('/');
        addAlias(aliases, page.source + '#' + name, target);
        const unqualified = name.replace(/-(?:swift|occ|c)\.[\w.]+(?=\/|$)/g, '');
        addAlias(aliases, page.source + '#' + unqualified, target);
        if (parameters !== undefined && ref.title) {
          // DocC names an opaque or existential parameter in a link by its protocol alone.
          for (const list of new Set([parameters, protocolParameters])) {
            const typed = [...segments.slice(i, last), ref.title + '-(' + list + ')'];
            addAlias(aliases, page.source + '#' + typed.join('/'), target);
          }
        }
        if (returnType && ref.title) {
          const typed = [
            ...segments.slice(i, last),
            ref.title + '->' + returnType.replaceAll(/\s/g, ''),
          ];
          addAlias(aliases, page.source + '#' + typed.join('/'), target);
        }
      }
    }
  }
  return aliases;
}

function dotnetAliases(xrefmap, routes) {
  const { references } = parseNativeYaml(fs.readFileSync(xrefmap, 'utf8'));
  const aliases = Object.create(null);
  for (const { uid, name, href } of references) {
    const legacy = site + '/dotnet/' + href;
    const target = { label: name, url: routes['dotnet:' + uid] ?? legacy };
    addAlias(aliases, uid, target);
    addAlias(aliases, legacy, target);
  }
  // DocFX resolves this framework UID through its external cross-reference catalog.
  aliases['System.Threading.CancellationToken'] = {
    label: 'CancellationToken',
    url: 'https://learn.microsoft.com/dotnet/api/system.threading.cancellationtoken',
  };
  return aliases;
}

// This index is for staging guide conversion against existing published symbol destinations.
const { values } = parseArgs({
  options: {
    docc: { type: 'string' },
    docfx: { type: 'string' },
    'symbol-routes': { type: 'string' },
    'android-routes': { type: 'string' },
    out: { type: 'string' },
  },
});
const routes = values['symbol-routes']
  ? JSON.parse(fs.readFileSync(values['symbol-routes'], 'utf8'))
  : {};
const index = {
  apple: swiftAliases(inventory(), values.docc, routes),
  dotnet: dotnetAliases(values.docfx, routes),
};
if (values['android-routes']) {
  const android = JSON.parse(fs.readFileSync(values['android-routes'], 'utf8'));
  index.android = Object.fromEntries(
    Object.entries(android).map(([legacy, key]) => {
      const url = routes[key];
      if (!url) throw new Error('Dokka guide link has no universal destination: ' + key);
      return [legacy, { url }];
    }),
  );
}
fs.writeFileSync(values.out, JSON.stringify(index, null, 2) + '\n');
