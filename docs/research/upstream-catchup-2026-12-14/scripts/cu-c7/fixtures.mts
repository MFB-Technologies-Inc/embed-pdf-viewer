/**
 * CU-C7 (2026-12-14): copied from 2026-12-07 cu-c6/fixtures.mts, unchanged.
 * CU-C6 (2026-12-07): copied from 2026-12-01 cu-c6b/fixtures.mts, unchanged.
 * CU-C6b (2026-12-01): the files the five Rust-viewer UI checks open, written to <out>. The PDF
 * helper is 2026-11-30 cu-c7/fixtures.mts's.
 * usage (from tooling/plugin-conformance, which has tsx):
 *   node --import=tsx --conditions=development <this file> <repo> <out>
 *
 * - repeat.pdf: four pages, a text field `initials` on the first (check 1, #1190).
 * - finish.pdf: one page, a required text field `full_name` and a signature field `sig`
 *   (check 2, #1187).
 * - blank.pdf: one bare page, for the small box (check 3, #1186) and the stamp ghost (check 4,
 *   #1189).
 * - focus.pdf: a text field `name`, then a push button `submit` (check 5, #1188).
 * - bands.png: upstream's BANDS_PNG; solid.png: a PNG of the same size, one colour, made here,
 *   so a second stamp of the same size can be told apart from the first (check 4).
 * - signer.json: a throwaway key (PKCS #8) and its self-signed certificate from upstream's
 *   createTestSigner, for the page to build a raw signer from (check 2).
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { crc32, deflateSync } from 'node:zlib';

const [repo, out] = process.argv.slice(2);
if (!repo || !out) throw new Error('usage: fixtures.mts <repo> <out-dir>');
const { BANDS_PNG } = (await import(
  path.join(repo, 'packages/engine/core/src/conformance.ts')
)) as Record<string, Uint8Array>;
const { createTestSigner } = (await import(
  path.join(repo, 'packages/core/signature/src/signers/webcrypto.ts')
)) as {
  createTestSigner(options: { commonName?: string }): Promise<{
    privateKey: CryptoKey;
    certificate: Uint8Array;
    algorithm: string;
    hash: string;
  }>;
};
mkdirSync(out, { recursive: true });

/** A PDF of `objects`, numbered from 1, with its cross-reference table. */
function pdfOf(objects: readonly string[]): Uint8Array {
  let body = '%PDF-1.7\n';
  const offsets = objects.map((object, index) => {
    const offset = body.length;
    body += `${index + 1} 0 obj\n${object}\nendobj\n`;
    return offset;
  });
  const xref = body.length;
  body += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) body += `${String(offset).padStart(10, '0')} 00000 n \n`;
  body += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(body);
}

const DR = '/DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >>';
const page = (contents: number, annots: string) =>
  `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents ${contents} 0 R /Resources << >> /Annots [${annots}] >>`;
const EMPTY = '<< /Length 0 >>\nstream\n\nendstream';

// 1: catalog, 2: pages, 3-6: pages, 7: the field, 8: contents.
const REPEAT_PDF = pdfOf([
  `<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R] ${DR} >> >>`,
  '<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 >>',
  page(8, '7 0 R'),
  page(8, ''),
  page(8, ''),
  page(8, ''),
  '<< /Type /Annot /Subtype /Widget /FT /Tx /T (initials) /Rect [460 40 560 70] /F 4 /P 3 0 R /DA (/Helv 12 Tf 0 g) >>',
  EMPTY,
]);

const FINISH_PDF = pdfOf([
  `<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] ${DR} >> >>`,
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  page(6, '4 0 R 5 0 R'),
  '<< /Type /Annot /Subtype /Widget /FT /Tx /T (full_name) /Ff 2 /Rect [100 700 400 724] /F 4 /P 3 0 R /DA (/Helv 12 Tf 0 g) >>',
  '<< /Type /Annot /Subtype /Widget /FT /Sig /T (sig) /Rect [100 560 300 640] /F 4 /P 3 0 R >>',
  EMPTY,
]);

const BLANK_PDF = pdfOf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << >> >>',
  EMPTY,
]);

const FOCUS_PDF = pdfOf([
  `<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] ${DR} >> >>`,
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  page(6, '4 0 R 5 0 R'),
  '<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [100 700 400 724] /F 4 /P 3 0 R /DA (/Helv 12 Tf 0 g) >>',
  '<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (submit) /Rect [100 620 260 660] /F 4 /P 3 0 R ' +
    '/DA (/Helv 12 Tf 0 g) /MK << /BG [0.85 0.85 0.85] /CA (Submit) >> >>',
  EMPTY,
]);

/** A PNG of BANDS_PNG's size, every pixel (200, 30, 30). */
function solidPngLike(png: Uint8Array): Uint8Array {
  const view = new DataView(png.buffer, png.byteOffset, png.byteLength);
  const width = view.getUint32(16);
  const height = view.getUint32(20);
  const row = Buffer.alloc(1 + width * 3);
  for (let x = 0; x < width; x++) row.set([200, 30, 30], 1 + x * 3);
  const raw = Buffer.concat(Array.from({ length: height }, () => row));
  const chunk = (type: string, data: Buffer) => {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr.set([8, 2, 0, 0, 0], 8);
  return new Uint8Array(
    Buffer.concat([
      Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
      chunk('IHDR', ihdr),
      chunk('IDAT', deflateSync(raw)),
      chunk('IEND', Buffer.alloc(0)),
    ]),
  );
}

const signer = await createTestSigner({ commonName: 'CU-C6b test signer' });
const pkcs8 = new Uint8Array(await globalThis.crypto.subtle.exportKey('pkcs8', signer.privateKey));
const SIGNER_JSON = new TextEncoder().encode(
  JSON.stringify({
    pkcs8: Buffer.from(pkcs8).toString('base64'),
    certificate: Buffer.from(signer.certificate).toString('base64'),
    algorithm: signer.algorithm,
    hash: signer.hash,
  }),
);

const files: Record<string, Uint8Array> = {
  'repeat.pdf': REPEAT_PDF,
  'finish.pdf': FINISH_PDF,
  'blank.pdf': BLANK_PDF,
  'focus.pdf': FOCUS_PDF,
  'bands.png': BANDS_PNG,
  'solid.png': solidPngLike(BANDS_PNG),
  'signer.json': SIGNER_JSON,
};
for (const [name, bytes] of Object.entries(files)) {
  writeFileSync(path.join(out, name), bytes);
  console.log(`${name} ${bytes.length}`);
}
