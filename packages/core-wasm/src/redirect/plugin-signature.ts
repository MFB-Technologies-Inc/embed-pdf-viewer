// `@embedpdf/plugin-signature` with the Rust plugin's factory, and its two trust
// factories as descriptions the Rust plugin builds its own ports from
// (`crates/plugins/signature/src/harness.rs`, `described_trust`).
import type {
  combineTrust as CombineTrust,
  trustedCertificates as TrustedCertificates,
} from '@embedpdf/plugin-signature';

export * from '@embedpdf/plugin-signature';
export { signaturePlugin } from '../plugins';

type TrustPort = ReturnType<typeof TrustedCertificates>;

/**
 * Upstream's `trustedCertificates`, as `{"$trust": {"kind": "certificates", "entries"}}`. The
 * Rust plugin makes the port, so the anchors keep their `uses`, `signers` and name, which a
 * crossing of upstream's port would leave behind its `trustAnchors`. An entry whose certificate
 * can't be read is refused where the plugin reads the setting (`updateSettings`, or the
 * registration), with upstream's `InvalidArg` message, not here: reading it here would need
 * Web Crypto. The result is for the Rust plugin's `trust` and `timestampTrust` and for
 * `combineTrust`; it has no members to call.
 */
export const trustedCertificates: typeof TrustedCertificates = (entries) =>
  ({
    $trust: {
      kind: 'certificates',
      entries: entries.map(({ certificate, uses, signers, name }) => ({
        certificate,
        uses,
        signers,
        name,
      })),
    },
  }) as unknown as TrustPort;

/**
 * Upstream's `combineTrust`, as `{"$trust": {"kind": "combine", "ports"}}`: the Rust plugin
 * combines, so the answer that nothing is configured (a symbol, which JSON drops) never has to
 * cross, and only the leaf ports an app wrote itself cross as functions. A port may be another
 * description. The result has no members to call, as {@link trustedCertificates}'s has none.
 */
export const combineTrust: typeof CombineTrust = (...ports) =>
  ({ $trust: { kind: 'combine', ports: [...ports] } }) as unknown as TrustPort;
