// `@embedpdf/core-signature` with its two trust factories as descriptions the Rust
// signature plugin builds its own ports from (`crates/plugins/signature/src/harness.rs`,
// `described_trust`). `@embedpdf/plugin-signature`'s redirect re-exports these, so the two
// imports an app may use give the same thing.
import type {
  combineTrust as CombineTrust,
  trustedCertificates as TrustedCertificates,
} from '@embedpdf/core-signature';

export * from '@embedpdf/core-signature';

type TrustPort = ReturnType<typeof TrustedCertificates>;

/**
 * Upstream's `trustedCertificates`, as `{"$trust": {"kind": "certificates", "entries"}}`. The
 * Rust plugin makes the port, so the anchors keep their `uses`, `signers` and name, which a
 * crossing of upstream's port would leave behind its `trustAnchors`. An entry whose certificate
 * can't be read is refused where the plugin reads the setting (`updateSettings`, or the
 * registration), with upstream's `InvalidArg` message, not here: reading it here would need
 * Web Crypto. The result is for the Rust plugin's `trust` and `timestampTrust` and for
 * `combineTrust`; it has no members to call, and a spread of it into a port of your own keeps
 * the description and drops your members (decisions.md, CU-SC5-D2).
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
 * cross, and only the leaf ports an app wrote itself cross as functions, each with its own
 * `trustAnchors` and `qualification`. A port may be another description. The result has no
 * members to call, as {@link trustedCertificates}'s has none.
 */
export const combineTrust: typeof CombineTrust = (...ports) =>
  ({ $trust: { kind: 'combine', ports: [...ports] } }) as unknown as TrustPort;
