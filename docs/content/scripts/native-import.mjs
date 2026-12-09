import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { convertGuide } from './native-guide.mjs';
import { verifyGuide } from './native-fidelity.mjs';
import { nativeNavigation } from './native-navigation.mjs';
import { sampleFor } from './native-snippets.mjs';

export const SOURCE_REF = '25d51153dc16425769c4fafe8d947be5bb2e0a7c';
const repoRoot = fileURLToPath(new URL('../../../', import.meta.url));
const platformRoot = /^platforms\/(apple|android|dotnet)\//;
const nativeRoot = path.join(repoRoot, 'docs/content/native');

function git(...args) {
  return execFileSync('git', args, { cwd: repoRoot, encoding: 'utf8' });
}

function slug(name) {
  return name
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1-$2')
    .replace(/([a-z0-9])([A-Z])/g, '$1-$2')
    .toLowerCase();
}

function routeFor(source) {
  const platform = source.match(platformRoot)?.[1];
  if (!platform) return;
  // A platform README is generated from its package-readme.mdx page (readmes.mjs), so the page
  // is the source and the import leaves it alone.
  if (source === 'platforms/' + platform + '/README.md') return;

  const apple = source.match(
    /^platforms\/apple\/EmbedPDF\/Sources\/[^/]+\/([^/]+)\.docc\/([^/]+)\.md$/,
  );
  if (apple) {
    const [, module, name] = apple;
    const folders = {
      EmbedPDF: 'apple',
      EmbedPDFModels: 'apple/embed-pdf-models',
      EmbedPDFUI: 'apple/embed-pdf-ui',
    };
    const folder = folders[module];
    if (!folder) throw new Error('Unexpected Apple documentation module ' + module);
    return folder + '/' + (module === name ? 'index' : slug(name)) + '.mdx';
  }

  const androidGuide = source.match(/^platforms\/android\/docs\/([^/]+)\.md$/)?.[1];
  if (androidGuide)
    return 'android/' + (androidGuide === 'README' ? 'index' : androidGuide) + '.mdx';
  const androidModule = source.match(/^platforms\/android\/embedpdf\/([^/]+)\/Module\.md$/)?.[1];
  if (androidModule) return 'android/modules/' + androidModule + '.mdx';

  const dotnet = source.match(/^platforms\/dotnet\/docs\/(index|articles\/.+)\.md$/)?.[1];
  if (dotnet) return 'dotnet/' + dotnet + '.mdx';
}

function legacyGuideRoutes(file) {
  const docc = file.match(/\/([^/]+)\.docc\/([^/]+)\.md$/);
  if (docc) {
    const [, module, page] = docc;
    const root = '/swift/documentation/' + module.toLowerCase();
    if (module !== page) return [root + '/' + page.toLowerCase()];
    return module === 'EmbedPDF' ? [root, '/swift/documentation', '/swift'] : [root];
  }
  const android = file.match(/^platforms\/android\/docs\/([^/]+)\.md$/)?.[1];
  if (android)
    return android === 'README' ? ['/android/guides'] : ['/android/guides/' + android + '.html'];
  const dotnet = file.match(/^platforms\/dotnet\/docs\/(index|articles\/.+)\.md$/)?.[1];
  if (dotnet)
    return dotnet === 'index' ? ['/dotnet', '/dotnet/index.html'] : ['/dotnet/' + dotnet + '.html'];
  return [];
}

export function inventory(ref = SOURCE_REF) {
  const source = git('rev-parse', '--verify', '--end-of-options', ref + '^{commit}').trim();
  const pages = [];
  const destinations = new Map();
  const tree = git(
    'ls-tree',
    '-rz',
    source,
    '--',
    'platforms/apple',
    'platforms/android',
    'platforms/dotnet',
  );
  for (const entry of tree.split('\0').filter(Boolean)) {
    const tab = entry.indexOf('\t');
    const file = entry.slice(tab + 1);
    const destination = routeFor(file);
    if (!destination) continue;
    const prior = destinations.get(destination);
    if (prior) throw new Error(file + ' and ' + prior + ' both map to ' + destination);
    destinations.set(destination, file);
    const [, type, blob] = entry.slice(0, tab).split(' ');
    if (type !== 'blob') throw new Error('Expected a source file at ' + file);
    pages.push({
      platform: file.match(platformRoot)[1],
      source: file,
      blob,
      destination,
      legacyRoutes: legacyGuideRoutes(file),
    });
  }
  return { source, pages };
}

const SITE_PATH = '/docs/native/';
const legacyRoot = 'https://mfb-technologies-inc.github.io/embed-pdf-viewer';
const forkSource = 'https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/';

const publicRoute = (destination) => SITE_PATH + destination.replace(/(?:\/index)?\.mdx$/, '');

function fromGit(ref, file) {
  try {
    return git('show', ref + ':' + file).replace(/\r\n/g, '\n');
  } catch (error) {
    throw new Error('Missing input ' + file + ' at ' + ref, { cause: error });
  }
}

function pinnedGuideSources(manifest) {
  const paths = new Set(manifest.pages.map((page) => page.source));
  const sampleRoots = [
    'platforms/apple/EmbedPDF/Snippets',
    'platforms/android/embedpdf/samples/src',
    'platforms/dotnet/samples/EmbedPDF.Docs.Samples',
  ];
  for (const file of git(
    'ls-tree',
    '-rz',
    '--name-only',
    manifest.source,
    '--',
    ...sampleRoots,
  ).split('\0')) {
    if (/\.(?:swift|kt|cs)$/.test(file)) paths.add(file);
  }
  const names = [...paths];
  const result = execFileSync('git', ['cat-file', '--batch'], {
    cwd: repoRoot,
    input: names.map((file) => manifest.source + ':' + file + '\n').join(''),
    maxBuffer: 16 * 1024 * 1024,
  });
  const cache = new Map();
  let offset = 0;
  for (const file of names) {
    const end = result.indexOf(10, offset);
    const field = result.toString('utf8', offset, end).match(/^[0-9a-f]+ blob (\d+)$/);
    if (!field) throw new Error('Missing pinned file ' + file);
    const size = Number(field[1]);
    const start = end + 1;
    cache.set(file, result.toString('utf8', start, start + size).replace(/\r\n/g, '\n'));
    offset = start + size + 1;
  }
  return (file) => {
    if (!cache.has(file)) cache.set(file, fromGit(manifest.source, file));
    return cache.get(file);
  };
}

export function nativeGuideInputs(manifest, symbols) {
  const bySource = new Map(manifest.pages.map((page) => [page.source, page]));
  const byDestination = new Map(manifest.pages.map((page) => [page.destination, page]));
  const legacy = new Map(
    manifest.pages.flatMap((page) =>
      (page.legacyRoutes ?? []).map((route) => [legacyRoot + route, publicRoute(page.destination)]),
    ),
  );
  const read = pinnedGuideSources(manifest);

  function reference(selector, page) {
    const candidates = symbols[page.platform] ?? {};
    const scoped = candidates[page.source + '#' + selector];
    const target = scoped ?? candidates[selector];
    if (target) return target;
    if (page.platform === 'apple') {
      const wildcard = selector.match(/^(.*)-\((.*)\)$/);
      if (wildcard) {
        const prefix = page.source + '#' + wildcard[1] + '-(';
        const signature = wildcard[2].split(',');
        const matches = Object.entries(candidates).flatMap(([key, candidate]) => {
          if (!candidate || !key.startsWith(prefix)) return [];
          const args = key.slice(prefix.length, -1).split(',');
          return args.length === signature.length &&
            signature.every((type, index) => type === '_' || type === args[index])
            ? [candidate]
            : [];
        });
        const urls = new Set(matches.map((candidate) => candidate.url));
        if (urls.size === 1) return matches[0];
        if (urls.size > 1) throw new Error('Ambiguous reference ' + selector);
      }
      const sibling = path.posix.join(path.posix.dirname(page.source), selector + '.md');
      const guide = bySource.get(sibling);
      if (guide) {
        const title = read(sibling).match(/^#\s+(.+)$/m)?.[1];
        return { url: publicRoute(guide.destination), label: title };
      }
    }
    throw new Error('Unresolved reference ' + selector);
  }

  function link(href, page) {
    if (href.startsWith(legacyRoot + '/')) {
      const url = new URL(href);
      const route = legacy.get(url.origin + url.pathname.replace(/\/$/, ''));
      if (route) return route + url.search + url.hash;
    }
    if (href.startsWith('#')) return publicRoute(page.destination) + href;
    if (/^(?:https?:|mailto:)/.test(href)) {
      const target = symbols[page.platform]?.[href];
      return target?.url ?? href;
    }
    if (/^[a-z][a-z0-9+.-]*:/i.test(href)) throw new Error('Unsupported link protocol ' + href);
    const match = href.match(/^([^?#]*)(.*)$/);
    const resource = path.posix.normalize(
      path.posix.join(path.posix.dirname(page.source), decodeURI(match[1])),
    );
    const moved = bySource.get(resource);
    if (moved) return publicRoute(moved.destination) + match[2];
    read(resource);
    return forkSource + manifest.source + '/' + resource + match[2];
  }

  return {
    read,
    link,
    reference,
    snippet: (selector, page) => sampleFor(selector, page, read),
    byDestination,
  };
}

export function importGuides(manifest, symbols, selected = [], references = new Map()) {
  const inputs = nativeGuideInputs(manifest, symbols);
  const pages = selected.length
    ? selected.map((destination) => {
        const page = inputs.byDestination.get(destination);
        if (!page) throw new Error('Unknown destination ' + destination);
        return page;
      })
    : manifest.pages;
  const failures = [];
  const files = new Map();
  for (const page of pages) {
    try {
      const source = inputs.read(page.source);
      const mdx = convertGuide(page, source, inputs);
      verifyGuide(page, source, mdx, inputs);
      files.set(page.destination, mdx);
    } catch (error) {
      failures.push(error.message);
    }
  }
  if (failures.length) throw new Error('Native docs import failed:\n' + failures.sort().join('\n'));
  if (!selected.length) {
    for (const [file, source] of references) {
      if (files.has(file)) throw new Error('API reference overlaps guide ' + file);
      files.set(file, source);
    }
    // The package pages aren't imported, but the navigation still lists them.
    const packagePages = ['apple', 'android', 'dotnet']
      .map((platform) => platform + '/package-readme.mdx')
      .filter((file) => fs.existsSync(path.join(nativeRoot, file)))
      .map((file) => [file, fs.readFileSync(path.join(nativeRoot, file), 'utf8')]);
    for (const [file, source] of nativeNavigation(
      new Map([...files, ...packagePages]),
      inputs.read('platforms/dotnet/docs/toc.yml'),
    )) {
      files.set(file, source);
    }
  }
  return files;
}

function readReferencePages(root) {
  const pages = new Map();
  if (!root) return pages;
  for (const platform of ['apple', 'android', 'dotnet']) {
    const directory = path.join(root, platform, 'reference');
    if (!fs.existsSync(directory)) continue;
    for (const name of fs.readdirSync(directory).sort()) {
      if (!/^[a-z0-9-]+\.mdx$/.test(name)) throw new Error('Unexpected API reference file ' + name);
      const file = platform + '/reference/' + name;
      pages.set(file, fs.readFileSync(path.join(directory, name), 'utf8'));
    }
  }
  if (!pages.size) throw new Error('Reference output contains no MDX pages');
  return pages;
}

function writeImportOutputs(root, files, check) {
  if (check) {
    const differing = [...files].flatMap(([name, contents]) => {
      const file = path.join(root, name);
      return fs.existsSync(file) && fs.readFileSync(file, 'utf8') === contents ? [] : [file];
    });
    if (differing.length) throw new Error('Native documentation differs:\n' + differing.join('\n'));
    console.log('Verified ' + files.size + ' deterministic native documentation files');
    return;
  }
  for (const [name, contents] of files) {
    const output = path.join(root, name);
    fs.mkdirSync(path.dirname(output), { recursive: true });
    fs.writeFileSync(output, contents);
  }
}

function main() {
  const { values } = parseArgs({
    options: {
      'source-ref': { type: 'string', default: SOURCE_REF },
      inventory: { type: 'string' },
      out: { type: 'string' },
      'reference-index': { type: 'string' },
      'reference-tree': { type: 'string' },
      page: { type: 'string', multiple: true },
      check: { type: 'boolean' },
    },
  });
  if (!values.inventory && !values.out) throw new Error('Provide --inventory or --out');
  const manifest = inventory(values['source-ref']);
  if (values.out) {
    const symbols = values['reference-index']
      ? JSON.parse(fs.readFileSync(values['reference-index'], 'utf8'))
      : {};
    const references = readReferencePages(values['reference-tree']);
    const files = importGuides(manifest, symbols, values.page, references);
    if (values.inventory) {
      files.set(
        path.relative(values.out, values.inventory),
        JSON.stringify(manifest, null, 2) + '\n',
      );
    }
    writeImportOutputs(values.out, files, values.check);
  } else {
    const root = path.dirname(values.inventory);
    const files = new Map([
      [path.basename(values.inventory), JSON.stringify(manifest, null, 2) + '\n'],
    ]);
    writeImportOutputs(root, files, values.check);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
