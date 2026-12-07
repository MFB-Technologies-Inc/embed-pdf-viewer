// CU-C4 (2026-12-07), ruling R11: the /ID the TS engine writes when it signs a file, through the
// runtime the TS engine loads (wasm), for a file with no /ID (unsigned_sigfield.pdf) and one with
// one (encrypted_hello_world_r3.pdf). Prints the newest trailer /ID of the input and of each signed
// file. Asserts nothing.
import { readFile } from "node:fs/promises";
import { createLocalEngine } from "/workspaces/wt/CU-C2/packages/engine/main/src/index";
const FIX = "/workspaces/wt/CU-C2/packages/engine/main/test/fixtures";
const FAKE_CMS = new Uint8Array([0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x02]);
function lastId(bytes: Uint8Array) {
  const text = new TextDecoder("latin1").decode(bytes);
  const m = [...text.matchAll(/\/ID\s*\[\s*<([0-9A-Fa-f\s]*)>\s*<([0-9A-Fa-f\s]*)>\s*\]/g)];
  const last = m[m.length - 1];
  return last ? { permanent: last[1].replace(/\s/g, "").toLowerCase(), changing: last[2].replace(/\s/g, "").toLowerCase(), count: m.length } : null;
}
const engine = createLocalEngine({ runtime: { prefer: "wasm" } });
async function signed(file: string, input: any, password?: string, n = 0) {
  const bytes = new Uint8Array(await readFile(FIX + "/" + file));
  const doc: any = await engine.open({ kind: "bytes", id: file + n, bytes }, { scope: ["*"], password } as any);
  try {
    const prepared = await doc.signatures.prepare(input);
    await doc.signatures.complete({ signingId: prepared.signingId, cms: FAKE_CMS, expectedVersion: prepared.expectedVersion });
    return await doc.download();
  } finally { await doc.close(); }
}
const sig = { field: { kind: "fqn", name: "sig" }, subFilter: "ETSI.CAdES.detached", digest: "sha256", signer: { reason: "conformance", signedAt: "2026-12-03T12:00:00Z" } };
const ts = { kind: "timestamp", digest: "sha256" };
for (const [file, input, pw] of [["unsigned_sigfield.pdf", sig, undefined], ["unsigned_sigfield.pdf", ts, undefined], ["encrypted_hello_world_r3.pdf", ts, "âge"]] as const) {
  console.log(file, (input as any).kind ?? "signature", "input", JSON.stringify(lastId(new Uint8Array(await readFile(FIX + "/" + file)))));
  for (let i = 0; i < 2; i++) console.log("  signed", i, JSON.stringify(lastId(await signed(file, input, pw, i))));
}
await engine.destroy();
