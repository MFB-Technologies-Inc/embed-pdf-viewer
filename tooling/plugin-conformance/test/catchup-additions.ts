/**
 * Cases the 2026-11-18 catch-up added to the vectors after the evidence archives were cut:
 * `historical/catchup-2026-11-18/additions.json`, written by
 * `docs/research/upstream-catchup-2026-11-18/scripts/cu-c7/additions.mjs` from the vectors at the
 * catch-up's start and end. The evidence tests count them as later additions, as their lists of
 * the 2026-11-12 catch-up's cases do.
 */
import { readFileSync } from 'node:fs';

const archive = JSON.parse(
  readFileSync(new URL('../historical/catchup-2026-11-18/additions.json', import.meta.url), 'utf8'),
) as { additions: { file: string; name: string }[] };

/**
 * The 2026-11-27 catch-up's changes to those cases: the ones upstream's `9af4d9ee7` removed or
 * renamed (`removed`), and the cases it added in their place (`additions`), in
 * `historical/catchup-2026-11-27/additions.json`.
 */
const later = JSON.parse(
  readFileSync(new URL('../historical/catchup-2026-11-27/additions.json', import.meta.url), 'utf8'),
) as { removed: { file: string; name: string }[]; additions: { file: string; name: string }[] };

/**
 * The 2026-11-30 catch-up's additions (`historical/catchup-2026-11-30/additions.json`): the
 * cases its plugin jobs (CU-C6a, CU-C6b) added for upstream `2011f746d`; it removed none.
 */
const latest = JSON.parse(
  readFileSync(new URL('../historical/catchup-2026-11-30/additions.json', import.meta.url), 'utf8'),
) as { removed: { file: string; name: string }[]; additions: { file: string; name: string }[] };

/**
 * The 2026-12-01 catch-up's additions (`historical/catchup-2026-12-01/additions.json`): the
 * cases its plugin job (CU-C6a) added for upstream `7b7201308`; it removed none.
 */
const newest = JSON.parse(
  readFileSync(new URL('../historical/catchup-2026-12-01/additions.json', import.meta.url), 'utf8'),
) as { removed: { file: string; name: string }[]; additions: { file: string; name: string }[] };

/**
 * What changed after that: the 2026-12-07 and 2026-12-18 catch-ups together
 * (`historical/catchup-2026-12-18/additions.json`), and the 2026-12-29 one
 * (`historical/catchup-2026-12-29/additions.json`), for upstream `401af2f8db` and `b220b1d59a`.
 */
const since = ['2026-12-18', '2026-12-29'].map(
  (date) =>
    JSON.parse(
      readFileSync(
        new URL(`../historical/catchup-${date}/additions.json`, import.meta.url),
        'utf8',
      ),
    ) as { removed: { file: string; name: string }[]; additions: { file: string; name: string }[] },
);

/**
 * The names the 2026-11-18 catch-up added to `file`, in vector order, less the ones later
 * catch-ups removed, then the ones each of those added.
 */
export function caughtUp20261118(file: string): string[] {
  const after = [later, latest, newest, ...since];
  const gone = new Set(
    after.flatMap((a) => a.removed.filter((r) => r.file === file).map((r) => r.name)),
  );
  return [archive, ...after].flatMap((a) =>
    a.additions.filter((r) => r.file === file && !gone.has(r.name)).map((r) => r.name),
  );
}

/** The same, over the distinct files of `suites`, as `[file, name]` pairs. */
export function caughtUp20261118In(suites: readonly { file: string }[]): [string, string][] {
  return [...new Set(suites.map((s) => s.file))].flatMap((file) =>
    caughtUp20261118(file).map((name): [string, string] => [file, name]),
  );
}

/** The names the 2026-11-30 catch-up added to `file`, in vector order. */
export function caughtUp20261130(file: string): string[] {
  return latest.additions.filter((a) => a.file === file).map((a) => a.name);
}
