import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';

import GithubSlugger from 'github-slugger';
import { toHtml } from 'hast-util-to-html';
import { toHast } from 'mdast-util-to-hast';
import ts from 'typescript';
import { visit } from 'unist-util-visit';

import {
  renderDocsMarkdownWith,
  resolveDocsTreeWith,
  type AstNode,
  type DocsMarkdownSite,
} from '../src/docs-markdown';
import { listDocsPages, renderLlmsTxt } from '../src/llms';

const { values } = parseArgs({
  options: {
    content: { type: 'string' },
    out: { type: 'string' },
    url: { type: 'string' },
  },
});
if (!values.content || !values.out || !values.url) {
  throw new Error(
    'Provide --content <docs/content> --out <empty directory> --url <public base URL>',
  );
}
const content = path.resolve(values.content);
const out = path.resolve(values.out);
const origin = new URL(values.url).href.replace(/\/$/, '');
const repository = new URL('../', origin + '/').href;
const platforms = { apple: 'Apple', android: 'Android', dotnet: '.NET' };
const previous = { apple: 'swift', android: 'android', dotnet: 'dotnet' };
const site: DocsMarkdownSite = {
  siteOrigin: origin,
  engine: 'local',
  isFramework: () => false,
  resolveExampleFiles: () => null,
  readCodeFile: () => null,
};
const escape = (value: string) =>
  value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function write(file: string, source: string) {
  const destination = path.join(out, file);
  fs.mkdirSync(path.dirname(destination), { recursive: true });
  fs.writeFileSync(destination, source, { flag: 'wx' });
}

function textOf(node: AstNode): string {
  return typeof node.value === 'string' ? node.value : (node.children ?? []).map(textOf).join('');
}

type SearchEntry = {
  url: string;
  pageTitle: string;
  pageDescription: string;
  sectionTitle: string;
  symbolsText: string;
  prose: string;
  variantProseText: string;
};
const search: SearchEntry[] = [];
const targets = new Map<string, Set<string>>();
const internalLinks = new Map<string, string>();

function checkLinks() {
  const failed = [...internalLinks].flatMap(([href, source]) => {
    const url = new URL(href, source);
    if (!url.href.startsWith(origin + '/docs/native')) return [];
    const route = url.pathname.replace(/(?:\.md|\/)+$/, '');
    const ids = targets.get(route);
    if (ids && (!url.hash || ids.has(decodeURIComponent(url.hash.slice(1))))) return [];
    return [source + ' → ' + href];
  });
  if (failed.length) {
    throw new Error('Unresolved native documentation links:\n' + failed.join('\n'));
  }
}

function pageHtml(tree: AstNode, url: string, title: string, description: string) {
  const slugger = new GithubSlugger();
  const ids = new Set<string>();
  targets.set(new URL(url).pathname.replace(/\/$/, ''), ids);
  let section = { heading: '', anchor: '', code: [] as string[], prose: [] as string[] };
  let referenceAnchor = '';
  function finishSection() {
    search.push({
      url: url + (section.anchor ? '#' + section.anchor : ''),
      pageTitle: title,
      pageDescription: description,
      sectionTitle: section.heading,
      symbolsText: section.code.join(' ').slice(0, 360),
      prose: section.prose.join(' ').slice(0, 500),
      variantProseText: '',
    });
  }
  for (const node of tree.children ?? []) {
    if (node.type === 'html') {
      const anchor = String(node.value).match(/^<a id="(api-[a-f0-9]{24})"><\/a>$/)?.[1];
      if (!anchor) throw new Error('Unexpected raw HTML in ' + url);
      referenceAnchor = anchor;
      ids.add(anchor);
    }
    if (node.type === 'heading') {
      const label = textOf(node);
      const id = slugger.slug(label);
      node.data = { hProperties: { id } };
      ids.add(id);
      if (node.depth === 2 || (!section.heading && node.depth === 1)) {
        if (section.heading || section.prose.length) finishSection();
        section = { heading: label, anchor: referenceAnchor || id, code: [], prose: [] };
        referenceAnchor = '';
      }
    } else if (node.type === 'code') {
      section.code.push(textOf(node));
    } else if (node.type !== 'html') {
      section.prose.push(textOf(node));
    }
  }
  finishSection();
  const html = toHast(tree as never, { allowDangerousHtml: true });
  visit(html, 'element', (node) => {
    const href = node.properties.href;
    if (typeof href === 'string') {
      const address = new URL(href, url).href;
      internalLinks.set(address, url);
    }
  });
  return toHtml(html, { allowDangerousHtml: true });
}

const pages = listDocsPages(content, 'native').map((page) => ({
  ...page,
  route: 'docs/' + page.contentPath,
  platform: page.contentPath.split('/')[1] as keyof typeof platforms | undefined,
}));
if (!pages.length) throw new Error('No native documentation found in ' + content);

const navigation = Object.entries(platforms)
  .map(([platform, label]) => {
    const links = pages
      .filter((page) => page.platform === platform)
      .map(
        ({ title, route }) =>
          '<li><a href="' + origin + '/' + route + '/">' + escape(title) + '</a></li>',
      );
    return (
      '<details open><summary>' +
      escape(label) +
      '</summary><ul>' +
      links.join('') +
      '</ul></details>'
    );
  })
  .join('');

for (const page of pages) {
  const { route, title, platform } = page;
  const url = origin + '/' + route;
  const direct = path.join(content, page.contentPath + '.mdx');
  const file = fs.existsSync(direct) ? direct : path.join(content, page.contentPath, 'index.mdx');
  const sourceCode = fs.readFileSync(file, 'utf8');
  const options = { sourceCode, canonicalPath: '/' + route };
  const markdown = renderDocsMarkdownWith(site, {
    ...options,
    metadata: {
      title,
      description: page.description,
    },
  });
  const tree = resolveDocsTreeWith(site, options);
  const body = pageHtml(tree, url + '/', title, page.description ?? '');
  const hasTitle = tree.children?.some((node) => node.type === 'heading' && node.depth === 1);
  write(route + '.md', markdown);
  write(
    route + '/index.html',
    `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)} · EmbedPDF</title>
<link rel="canonical" href="${url}/">
<link rel="alternate" type="text/markdown" href="${url}.md">
<link rel="stylesheet" href="${origin}/docs.css">
<header><a href="${origin}/docs/native/">EmbedPDF SDK documentation</a>
<form role="search"><label>Search SDK documentation <input type="search" required></label>
<button>Search</button></form></header>
<section id="search-results" aria-live="polite" hidden></section>
<div class="layout"><nav aria-label="Native SDK guides">${navigation}</nav>
<main><div class="actions"><a href="${url}.md">View Markdown</a>
<button type="button" id="copy-page">Copy page</button>
${platform ? '<a href="' + repository + previous[platform] + '/">First-party documentation</a>' : ''}
<span role="status" id="copy-status"></span></div>
<article>${hasTitle ? '' : '<h1>' + escape(title) + '</h1>'}
${body}</article></main></div>
<script type="module" src="${origin}/docs.js"></script>
</html>
`,
  );
}

checkLinks();

const sections = Object.entries(platforms).map(([platform, label]) => ({
  platform,
  label,
  pages: pages
    .filter((page) => page.platform === platform)
    .map((page) => ({
      title: page.title,
      description: page.description,
      url: origin + '/' + page.route + '.md',
    })),
}));
for (const section of sections) {
  write(
    'llms/' + section.platform + '.txt',
    renderLlmsTxt({
      title: 'EmbedPDF for ' + section.label,
      summary: 'Native SDK documentation in Markdown.',
      sections: [section],
    }),
  );
}
write(
  'llms.txt',
  renderLlmsTxt({
    title: 'EmbedPDF Native SDKs',
    summary: 'Apple, Android, and .NET documentation in Markdown.',
    sections: [
      {
        label: 'SDK indexes',
        pages: sections.map(({ platform, label }) => ({
          title: label,
          url: origin + '/llms/' + platform + '.txt',
        })),
      },
      ...sections,
    ],
  }),
);
write(
  'sitemap.xml',
  '<?xml version="1.0" encoding="UTF-8"?>\n' +
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' +
    pages
      .map((page) => '  <url><loc>' + escape(origin + '/' + page.route + '/') + '</loc></url>')
      .join('\n') +
    '\n</urlset>\n',
);
write(
  'index.html',
  '<!doctype html><html lang="en"><meta charset="utf-8">' +
    '<title>EmbedPDF Native SDKs</title><meta http-equiv="refresh" content="0; url=docs/native/">' +
    '<a href="docs/native/">Native SDK documentation</a></html>\n',
);
write('search.json', JSON.stringify(search) + '\n');
write(
  'lexical.js',
  ts.transpileModule(
    fs.readFileSync(new URL('../src/search/lexical.ts', import.meta.url), 'utf8'),
    { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } },
  ).outputText,
);
for (const file of ['docs.css', 'docs.js']) {
  write(file, fs.readFileSync(new URL('./native-pages/' + file, import.meta.url), 'utf8'));
}

console.log(
  'Exported ' + pages.length + ' native pages and ' + search.length + ' searchable sections',
);
