// CU-C4: what upstream TS validateChain says for the cyclicIssuers fixture after #1209.
import { readFileSync } from "node:fs";
import { validateChain } from "/workspaces/wt/CU-C2/packages/core/signature/src/index";
const f = JSON.parse(readFileSync("/workspaces/wt/CU-C2/tooling/plugin-conformance/fixtures/signature/fixtures.json", "utf8"));
const b = (s: string) => new Uint8Array(Buffer.from(s, "base64"));
const v = await validateChain(b(f.cms.cyclicIssuers), { anchors: async () => [b(f.certs.root)] }, { kind: "timestamp", genTime: "2023-11-14T22:13:20.000Z", tokenVerified: true } as any);
console.log(JSON.stringify({ status: v.status, reason: v.reason, withoutIssuer: !!v.withoutIssuer }));
