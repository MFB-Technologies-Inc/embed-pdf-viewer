/**
 * CU-C7 (2026-11-30): the files the five Rust-viewer UI checks open, written to <out>.
 * usage (from tooling/plugin-conformance, which has tsx):
 *   node --import=tsx --conditions=development <this file> <repo> <out>
 *
 * - placeholder.pdf: upstream's FIELD_PLACEHOLDER_PDF (#1173 conformance fixture).
 * - image-field.pdf: upstream's IMAGE_FIELD_PDF (#1177 conformance fixture).
 * - bands.png: upstream's BANDS_PNG, the picture and the mark the checks put in.
 * - required.pdf: made here, as the form plugin's validate-values test makes its own: two
 *   required text fields, `full_name` empty and `city` filled, and `amount`, whose keystroke
 *   script is Acrobat's whole-number format and whose stored value `12abc` breaks it.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const [repo, out] = process.argv.slice(2);
if (!repo || !out) throw new Error('usage: fixtures.mts <repo> <out-dir>');
// The conformance source itself: this file sits outside any package, so the package name
// would not resolve from here.
const { BANDS_PNG, FIELD_PLACEHOLDER_PDF, IMAGE_FIELD_PDF } = (await import(
  path.join(repo, 'packages/engine/core/src/conformance.ts')
)) as Record<string, Uint8Array>;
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

const text = (name: string, top: number, extra: string) =>
  `<< /Type /Annot /Subtype /Widget /FT /Tx /T (${name}) /Rect [100 ${top - 24} 400 ${top}] ` +
  `/F 4 /P 3 0 R /DA (/Helv 12 Tf 0 g) ${extra} >>`;

const REQUIRED_PDF = pdfOf([
  '<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] /DA (/Helv 10 Tf 0 g) ' +
    '/DR << /Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >> >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 7 0 R /Resources << >> ' +
    '/Annots [4 0 R 5 0 R 6 0 R] >>',
  text('full_name', 740, '/Ff 2'),
  text('city', 690, '/Ff 2 /V (Utrecht)'),
  text(
    'amount',
    640,
    '/V (12abc) /AA << /K << /S /JavaScript /JS (AFNumber_Keystroke\\(0, 0, 0, 0, "", true\\);) >> >>',
  ),
  '<< /Length 0 >>\nstream\n\nendstream',
]);

const files: Record<string, Uint8Array> = {
  'placeholder.pdf': FIELD_PLACEHOLDER_PDF,
  'image-field.pdf': IMAGE_FIELD_PDF,
  'bands.png': BANDS_PNG,
  'required.pdf': REQUIRED_PDF,
};
for (const [name, bytes] of Object.entries(files)) {
  writeFileSync(path.join(out, name), bytes);
  console.log(`${name} ${bytes.length}`);
}
