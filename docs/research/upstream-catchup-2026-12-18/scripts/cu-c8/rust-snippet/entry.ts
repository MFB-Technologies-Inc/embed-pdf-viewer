// CU-C8 (2026-12-18): the snippet door on the Rust kernel as one `embedpdf.js`, so the upstream
// viewer tests that load `/embedpdf.js` (packages/viewer/main/test/signature-trust.test.ts,
// signature-unsaved-edits.test.ts) run against it. Copied into packages/rust-viewer-bundle/src
// by rust-snippet.sh for the build, and removed after.
import { initKernel } from './index';

await initKernel();

export * from '../../viewer/main/src/doors/snippet';
export { default } from '../../viewer/main/src/doors/snippet';
export { combineTrust, trustedCertificates } from './index';
export { indexedDBSyncStorage } from '../../engine/main/src/index';
export { kernelCounts } from './index';
