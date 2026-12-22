// `@embedpdf/plugin-signature` with the Rust plugin's factory, and its two trust
// factories from `@embedpdf/core-signature`'s redirect: descriptions the Rust plugin builds
// its own ports from.
export * from '@embedpdf/plugin-signature';
export { signaturePlugin } from '../plugins';
export { combineTrust, trustedCertificates } from './core-signature';
