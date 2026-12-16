/**
 * Whether two vector files' texts are the same vector. `Math.sin` and its
 * like may round the last bit differently on another platform, so the same
 * cases can print another last digit there.
 *
 * Only numbers get that tolerance, by the rule replay compares them with
 * (`numbers_equal` in `crates/plugin-conformance/src/canonical.rs`). The rest
 * is compared as text, not as parsed JSON: `JSON.parse` reorders integer-like
 * keys and drops a repeated one.
 */
import { numbersEqual } from './canonical';

/** A JSON string, matched so that digits inside one are never a number, or a
 *  JSON number. */
const STRING_OR_NUMBER = /"[^"\\]*(?:\\.[^"\\]*)*"|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/g;

/** `text` with a `#` for each number, which no JSON has outside a string,
 *  and the numbers as written. */
function split(text: string): { rest: string; numbers: string[] } {
  const numbers: string[] = [];
  const rest = text.replace(STRING_OR_NUMBER, (token) => {
    if (token.startsWith('"')) return token;
    numbers.push(token);
    return '#';
  });
  return { rest, numbers };
}

/** Two spellings of one double (`0` and `-0`, or integers past 2^53) are no
 *  rounding: the generator writes a double one way only. A number past a
 *  double's range reads as `Infinity`, which is within the tolerance of
 *  everything, so it equals only its own text. */
function sameNumber(a: string, b: string): boolean {
  if (a === b) return true;
  const [x, y] = [Number(a), Number(b)];
  return x !== y && Number.isFinite(x) && Number.isFinite(y) && numbersEqual(x, y);
}

/** True when the JSON texts `a` and `b` are equal but for numbers that
 *  replay takes as equal. */
export function sameVector(a: string, b: string): boolean {
  // Nearly every file is identical.
  if (a === b) return true;
  const [left, right] = [split(a), split(b)];
  return (
    left.rest === right.rest &&
    left.numbers.every((number, i) => sameNumber(number, right.numbers[i]))
  );
}
