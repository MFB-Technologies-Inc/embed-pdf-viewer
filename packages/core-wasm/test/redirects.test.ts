/**
 * What `@embedpdf/core` and `@embedpdf/plugin-*` answer where the Rust kernel takes their place
 * (`src/redirect/`, as `packages/rust-viewer-bundle/vite.config.ts` resolves them): everything the
 * framework packages and the viewers import, with the tokens the Rust kernel answers. An import no
 * redirect answers fails a bundle, and one that reaches a TypeScript factory runs a second kernel.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { describe, expect, test } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import * as upstreamCore from '@embedpdf/core';
import { commandsPlugin } from '@embedpdf/plugin-commands';

import * as rustCore from '../src/redirect/core';
import { bootKernel } from './support/both-kernels';

const here = dirname(fileURLToPath(import.meta.url));
const PACKAGES = resolve(here, '../..');
const REDIRECTS = resolve(here, '../src/redirect');
const SPECIFIER = /^@embedpdf\/(core|core-signature|plugin-[a-z0-9-]+)(\/.+)?$/;
/** What a package answers with its own implementation of, which must be the Rust kernel's. */
const OWN = /^(?!define)[a-z]\w*Plugin$|^createKernel$|^createAppFunctionsFollower$/;

const NOT_SHIPPED = new Set(['node_modules', 'dist', 'test', 'testing', 'scripts', 'build']);

interface Imported {
  specifier: string;
  name: string;
  from: string;
}

function* sourcesOf(folder: string): Generator<string> {
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (NOT_SHIPPED.has(entry.name)) continue;
    const path = resolve(folder, entry.name);
    if (entry.isDirectory()) yield* sourcesOf(path);
    else if (/\.(ts|tsx|vue|svelte)$/.test(entry.name) && !entry.name.endsWith('.d.ts')) yield path;
  }
}

/** The names a file imports or re-exports from the redirected packages, types left out where the
 *  file says so. */
function importsOf(path: string): Imported[] {
  let text = readFileSync(path, 'utf8');
  if (/\.(vue|svelte)$/.test(path)) {
    text = [...text.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].map((m) => m[1]).join('\n');
  }
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const from = path.slice(PACKAGES.length + 1);
  return source.statements.flatMap((statement): Imported[] => {
    const isImport = ts.isImportDeclaration(statement);
    if (!isImport && !ts.isExportDeclaration(statement)) return [];
    const module = statement.moduleSpecifier;
    if (!module || !ts.isStringLiteral(module) || !SPECIFIER.test(module.text)) return [];
    const specifier = module.text;
    if (isImport ? statement.importClause?.isTypeOnly : statement.isTypeOnly) return [];
    const names = isImport ? statement.importClause?.namedBindings : statement.exportClause;
    if (!names || !(ts.isNamedImports(names) || ts.isNamedExports(names))) {
      return [{ specifier, name: '*', from }];
    }
    return [...names.elements]
      .filter((element) => !element.isTypeOnly)
      .map((element) => ({ specifier, name: (element.propertyName ?? element.name).text, from }));
  });
}

const IMPORTED = ['framework', 'viewer']
  .flatMap((group) =>
    readdirSync(resolve(PACKAGES, group)).map((name) => resolve(PACKAGES, group, name)),
  )
  .flatMap((folder) => [...sourcesOf(folder)].flatMap(importsOf));

const bySpecifier = new Map<string, Imported[]>();
for (const each of IMPORTED) {
  bySpecifier.set(each.specifier, [...(bySpecifier.get(each.specifier) ?? []), each]);
}
const redirected = [...bySpecifier.keys()].filter((id) => !SPECIFIER.exec(id)![2]).sort();
const direct = [...bySpecifier.keys()].filter((id) => SPECIFIER.exec(id)![2]).sort();

/** The package's own module: where it is from, as this package depends on each. */
const upstreamOf = (specifier: string) =>
  import(/* @vite-ignore */ specifier) as Promise<Record<string, unknown>>;
const redirectOf = (specifier: string) =>
  import(/* @vite-ignore */ resolve(REDIRECTS, `${SPECIFIER.exec(specifier)![1]}.ts`)) as Promise<
    Record<string, unknown>
  >;

test('the frameworks and the viewers were read', () => {
  expect(redirected).toContain('@embedpdf/core');
  expect(redirected.length).toBeGreaterThan(20);
  for (const group of [
    'framework/react',
    'framework/vue',
    'framework/svelte',
    'framework/angular',
  ]) {
    expect(
      IMPORTED.some(({ from }) => from.startsWith(group)),
      group,
    ).toBe(true);
  }
});

test.each(redirected)('%s answers every name they import', async (specifier) => {
  const [upstream, rust] = [await upstreamOf(specifier), await redirectOf(specifier)];
  const missing = bySpecifier
    .get(specifier)!
    // A name upstream has no value for is a type.
    .filter(({ name }) => name in upstream && !(name in rust));
  expect(missing).toEqual([]);
  // Also the ones nobody here imports: an app does.
  expect(Object.keys(upstream).filter((name) => !(name in rust))).toEqual([]);
  // A factory upstream has, and the Rust kernel no plugin for, would be a TypeScript plugin.
  const typescript = Object.keys(upstream).filter(
    (name) => OWN.test(name) && rust[name] === upstream[name],
  );
  expect(typescript).toEqual([]);
});

test.each(direct)('%s, which no redirect answers, makes no kernel and no plugin', (specifier) => {
  const names = bySpecifier.get(specifier)!.map(({ name }) => name);
  expect(names.filter((name) => name === '*' || OWN.test(name))).toEqual([]);
});

describe('the tokens', () => {
  test('are the ones the Rust kernel answers, for the workspace, a document and a command', async () => {
    expect(rustCore.PlatformToken).toBe(upstreamCore.PlatformToken);
    expect(rustCore.DocumentsToken).toBe(upstreamCore.DocumentsToken);
    const kernel = await bootKernel('rust', createLocalEngine({ runtime: { prefer: 'wasm' } }));
    try {
      const { PlatformToken, DocumentsToken } = rustCore;
      expect(kernel.capability(DocumentsToken)).toBe(kernel.documents);
      expect(kernel.capability(PlatformToken)).toBe(kernel.capability(PlatformToken));
      expect(kernel.tryCapability(PlatformToken)).toBe(kernel.capability(PlatformToken));
      expect(kernel.scopeOf(PlatformToken)).toBe('workspace');
      expect(kernel.scopeOf(DocumentsToken)).toBe('workspace');
      const bytes = new Uint8Array(
        await readFile(resolve(here, '../../engine/main/test/fixtures/hello_world.pdf')),
      );
      await kernel.documents.open({ kind: 'bytes', id: 'a', bytes }, { scope: ['*'] } as never);
      const ofDocument = kernel.capability(PlatformToken, 'a');
      expect(ofDocument).not.toBe(kernel.capability(PlatformToken));
      expect(kernel.capability(PlatformToken, 'a')).toBe(ofDocument);
      expect(kernel.capability(DocumentsToken, 'a').get()).toMatchObject({ id: 'a' });
    } finally {
      await kernel.destroy();
    }
  });

  test('in a command’s context are the document’s', async () => {
    const { createKernel } = rustCore;
    await bootKernel('rust', createLocalEngine({ runtime: { prefer: 'wasm' } })).then((k) =>
      k.destroy(),
    );
    const seen: unknown[] = [];
    const redirect = await redirectOf('@embedpdf/plugin-commands');
    const make = redirect.commandsPlugin as typeof commandsPlugin;
    const kernel = createKernel({
      engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
      plugins: [
        make({
          commands: [
            {
              id: 'look',
              label: 'Look',
              run: (context: { get(token: unknown): unknown }) => {
                seen.push(
                  context.get(rustCore.PlatformToken),
                  context.get(rustCore.DocumentsToken),
                );
              },
            },
          ],
        } as never) as never,
      ],
    });
    try {
      await kernel.start();
      const bytes = new Uint8Array(
        await readFile(resolve(here, '../../engine/main/test/fixtures/hello_world.pdf')),
      );
      await kernel.documents.open({ kind: 'bytes', id: 'a', bytes });
      const { CommandsToken } = await upstreamOf('@embedpdf/plugin-commands');
      const commands = kernel.capability(CommandsToken as never) as {
        execute(id: string): unknown;
      };
      await commands.execute('look');
      expect(seen).toEqual([
        kernel.capability(rustCore.PlatformToken, 'a'),
        kernel.capability(rustCore.DocumentsToken, 'a'),
      ]);
      expect(seen[0]).toBe(kernel.capability(rustCore.PlatformToken, 'a'));
    } finally {
      await kernel.destroy();
    }
  });
});
