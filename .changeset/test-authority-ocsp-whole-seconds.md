---
'@embedpdf/core-signature': patch
---

The OCSP answers of `createTestCertificateAuthority()` give `producedAt`, `thisUpdate`, `nextUpdate` and the revocation time in whole seconds. OpenSSL 3.5.9 and 3.5.10 refuse fractions of a second in `thisUpdate` and `nextUpdate`.
