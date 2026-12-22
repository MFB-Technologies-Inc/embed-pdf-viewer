// CU-C8 (2026-12-18): the snippet door on the Rust kernel as one `embedpdf.js`, so the upstream
// viewer tests that load `/embedpdf.js` (packages/viewer/main/test/signature-trust.test.ts,
// signature-unsaved-edits.test.ts) run against it. Copied into packages/rust-viewer-bundle/src
// by rust-tests.sh for the build, and removed after.
import { initKernel } from './index';

await initKernel();

export * from '../../viewer/main/src/doors/snippet';
export { default } from '../../viewer/main/src/doors/snippet';
export { combineTrust, trustedCertificates } from './index';
export { indexedDBSyncStorage } from '../../engine/main/src/index';
export { kernelCounts } from './index';

// A test seam for the failed-check UI (CU-C8 fix round 1, I2). Upstream's test breaks the
// validator from inside a trust port; on the Rust kernel a port's answer crosses as data before
// the validator reads it, and a port that throws is a gap there (`anchors_for` in
// crates/plugins/signature-core/src/anchors.rs), so nothing a port does can fail a check. While
// `window.cuC8BreakList` is set, every document's `signatures.list()` rejects instead, the
// first engine call a check makes, so the Rust plugin's check fails as upstream's does.
import { EmbedPdfViewerElement } from '../../viewer/main/src/kernel/element';

const breakable = (doc: any) => {
  const signatures = doc?.signatures;
  if (!signatures || typeof signatures.list !== 'function') return doc;
  const list = signatures.list.bind(signatures);
  signatures.list = (...args: unknown[]) =>
    (globalThis as any).cuC8BreakList
      ? Promise.reject(new Error('CU-C8: signatures.list() broken on purpose'))
      : list(...args);
  return doc;
};
const provider = EmbedPdfViewerElement.defaultEngineProvider;
if (provider) {
  EmbedPdfViewerElement.defaultEngineProvider = (option: unknown) => {
    const made = provider(option) as { engine: () => any };
    return {
      ...made,
      engine: () => {
        const engine = made.engine();
        const open = engine.open.bind(engine);
        engine.open = (...args: unknown[]) => {
          const opened = open(...args);
          const patched = Promise.resolve(opened).then(breakable);
          return Object.assign(patched, { abort: (opened as any)?.abort });
        };
        return engine;
      },
    };
  };
}
