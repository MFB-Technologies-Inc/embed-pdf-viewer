#!/usr/bin/env bash
# CU-C8 (2026-12-18), Step 3 signatures: upstream's viewer tests
# packages/viewer/main/test/signature-trust.test.ts and signature-unsaved-edits.test.ts, run
# unchanged but for the artifact they load, against the snippet door on the Rust kernel.
# usage: rust-tests.sh <checkout> <out-dir>   in the dev container.
#   1. builds entry.ts with config.ts (the bundle's Vite config) into packages/viewer/main/dist-rust;
#   2. copies the two tests and helpers/viewer-host.ts into packages/viewer/main/test, the copies
#      reading dist-rust, and adds three cases to the trust test: combineTrust() of nothing,
#      combineTrust(combineTrust()), and Validation failed / Try again in the inspector, the panel and the bar through entry.ts's seam;
#   3. runs them with the package's vitest; 4. removes every copy and dist-rust.
set -uo pipefail
W=$1; OUT=$2; S=$(cd "$(dirname "$0")" && pwd); mkdir -p "$OUT"
B=$W/packages/rust-viewer-bundle; V=$W/packages/viewer/main; T=$V/test
export CI=true NPM_TOKEN="" TZ=UTC
cleanup() {
  rm -f "$B/src/cu-c8-entry.ts" "$B/cu-c8.config.ts" "$T/helpers/viewer-host-rust.ts" \
    "$T/rust-signature-trust.test.ts" "$T/rust-signature-unsaved-edits.test.ts"
  rm -rf "$V/dist-rust"
}
# KEEP=1 leaves dist-rust and the copies in place, for a rerun of one case.
[[ -z ${KEEP:-} ]] && trap cleanup EXIT
cp "$S/entry.ts" "$B/src/cu-c8-entry.ts"; cp "$S/config.ts" "$B/cu-c8.config.ts"
(cd "$B" && npx vite build -c cu-c8.config.ts) > "$OUT/rust-snippet-build.log" 2>&1
echo "rust-snippet build exit=$?" | tee "$OUT/rust-tests.all"
sed "s#resolve(here, '..', '..', 'dist')#resolve(here, '..', '..', 'dist-rust')#" "$T/helpers/viewer-host.ts" > "$T/helpers/viewer-host-rust.ts"
grep -q "dist-rust" "$T/helpers/viewer-host-rust.ts" || { echo "dist not patched"; exit 3; }
for f in signature-trust signature-unsaved-edits; do
  sed "s#from './helpers/viewer-host';#from './helpers/viewer-host-rust';#" "$T/$f.test.ts" > "$T/rust-$f.test.ts"
done
python3 - "$T/rust-signature-trust.test.ts" <<'PY'
import sys
p = sys.argv[1]; s = open(p).read()
old = "    none: null,\n"
assert s.count(old) == 1
s = s.replace(old, old + "    empty: combineTrust(),\n    nested: combineTrust(combineTrust()),\n")
init = "    theme: 'light',\n"
assert s.count(init) == 1
s = s.replace(init, init + "    ...(query.has('bar') ? { features: { 'signatures.statusBar': true } } : {}),\n")
case = '''
    it('CU-C8: combineTrust(combineTrust()), nothing configured twice over: not checked', async () => {
      const tab = await open('?trust=nested');
      expect(await inspect(tab)).toMatchObject({
        headline: 'valid-unchecked',
        headlineText: 'Valid, signer not checked',
        rows: { Signer: 'Not checked' },
        source: null,
        gaps: [],
        certificates: false,
      });
      await tab.close();
    });

    it('CU-C8: a check that fails shows Validation failed, and Try again checks again', async () => {
      const tab = await open('?trust=named&bar');
      // Two frames: the Rust kernel's viewer shows a change a frame after it (CU-C8-D1).
      const frames = () =>
        tab.evaluate(
          () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
        );
      try {
        expect(await inspect(tab)).toMatchObject({ headline: 'valid', source: 'Acme seal' });
        await panelRow(tab);
        await tab.evaluate(() => {
          (window as any).cuC8BreakList = true;
          window.element.viewer.get('signature').updateSettings({ trust: window.trusts.other });
        });
        await tab.waitForFunction(() =>
          window.element.viewer.get('signature').hasValidationFailed(),
        );
        await frames();
        expect(await inspect(tab)).toMatchObject({
          headline: null,
          headlineText: 'Validation failed',
          source: null,
          rows: { Signer: '\u2014' },
        });
        expect(await panelRow(tab)).toEqual({ kind: null, text: 'Validation failed' });
        // The line above the page says so too, and offers Try again.
        expect(
          await tab.evaluate(() => {
            const line = window.element.shadowRoot!.querySelector('[data-epdf-document-verdict]');
            return {
              failed: !!line?.textContent?.includes('Validation failed'),
              retry: [...(line?.querySelectorAll('button') ?? [])].some(
                (button) => button.textContent === 'Try again',
              ),
            };
          }),
        ).toEqual({ failed: true, retry: true });
        await tab.evaluate(() => {
          (window as any).cuC8BreakList = false;
          const root = window.element.shadowRoot!;
          const card = root.querySelector('[data-signature-trust]')!.parentElement!.parentElement!;
          [...card.querySelectorAll('button')]
            .find((button) => button.textContent === 'Try again')!
            .click();
        });
        await tab.waitForFunction(
          () => !window.element.viewer.get('signature').hasPendingVerdicts(),
        );
        await frames();
        expect(await tab.evaluate(() =>
          window.element.viewer.get('signature').hasValidationFailed(),
        )).toBe(false);
        expect((await inspect(tab)).headline).toBe('valid-untrusted');
      } finally {
        await tab.close();
      }
    });

    it('CU-C8: combineTrust() with nothing configured: not checked', async () => {
      const tab = await open('?trust=empty');
      expect(await inspect(tab)).toMatchObject({
        headline: 'valid-unchecked',
        headlineText: 'Valid, signer not checked',
        rows: { Signer: 'Not checked' },
        source: null,
        gaps: [],
        certificates: false,
      });
      await tab.close();
    });
'''
anchor = "    it('a signer the sources answered for, and none vouches for: not trusted'"
assert s.count(anchor) == 1
s = s.replace(anchor, case.lstrip('\n') + '\n' + anchor)
open(p, 'w').write(s)
PY
(cd "$V" && timeout 2400 npx vitest run test/rust-signature-trust.test.ts test/rust-signature-unsaved-edits.test.ts) > "$OUT/rust-tests.log" 2>&1
echo "rust-tests exit=$?" | tee -a "$OUT/rust-tests.all"
sed 's/\x1b\[[0-9;]*m//g' "$OUT/rust-tests.log" | grep -E "✓|×|↓|Test Files|Tests  " | tee -a "$OUT/rust-tests.all"
node "$S/rust-sync.mjs" "$W" "$OUT" > "$OUT/rust-sync.log" 2>&1
echo "rust-sync exit=$?" | tee -a "$OUT/rust-tests.all"
cat "$OUT/rust-sync.log" | tee -a "$OUT/rust-tests.all"
