import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import zlib from 'node:zlib';

import { sameVector } from '../src/same-vector';
import { readVector, syncVector, writeVector } from '../src/vectors';

const same = (a: string, b: string) => {
  assert.equal(sameVector(a, b), true, `${a} and ${b}`);
  assert.equal(sameVector(b, a), true, `${b} and ${a}`);
};
const differs = (a: string, b: string) => {
  assert.equal(sameVector(a, b), false, `${a} and ${b}`);
  assert.equal(sameVector(b, a), false, `${b} and ${a}`);
};

test('a last float digit is no difference', () => {
  same('{"x":1}', '{"x":1}');
  same('{"x":0.5623790762907029}', '{"x":0.562379076290703}');
  same('[1.4400000288588634e+22,-0.1]', '[1.4400000288588636e+22,-0.10000000000000002]');
  // A result that rounds to an integer on one machine, and one near zero.
  same('[1]', '[1.0000000000000002]');
  same('[0]', '[3.552713678800501e-15]');
  // Just inside the tolerance, 1e-12.
  same('1', '1.0000000000005');
});

test('any other number is a difference', () => {
  differs('1', '2');
  differs('1765843200000', '1765843200001');
  differs('{"$date":1765843200000}', '{"$date":1765843200001}');
  differs('0.1', '0.1000001');
  differs('0.1', '-0.1');
  differs('1', '1.000000001');
  // Just outside the tolerance, 1e-12.
  differs('1', '1.000000000002');
});

test('members, their order and array lengths are compared', () => {
  differs('{"a":1,"b":2}', '{"b":2,"a":1}');
  differs('[1]', '[1,1]');
  differs('{"a":0.1}', '{"b":0.1}');
  differs('[0.1,true]', '[0.1,false]');
  differs('[0.1,null]', '[0.1,0]');
  differs('{"a":[0.1]}', '{"a":{"0":0.1}}');
});

test('what JSON.parse would hide is a difference', () => {
  // It sorts integer-like keys and keeps the last of two equal keys.
  differs('{"10":0.1,"2":0.1}', '{"2":0.1,"10":0.1}');
  differs('{"a":0.1,"a":0.2}', '{"a":0.2}');
  differs('{"a":1,"a":0.2}', '{"a":3,"a":0.2}');
  // Two spellings of one double: the generator writes only one of them.
  differs('[0]', '[-0]');
  differs('[1]', '[1.0]');
  differs('[9007199254740992]', '[9007199254740993]');
  // Out of a double's range.
  differs('[1e400]', '[1e401]');
  differs('[1e400]', '[5]');
  differs('[1e400]', '[-1e400]');
  differs('{"a": 0.1}', '{"a":0.1}');
});

test('a string is compared as text, numbers in it included', () => {
  differs('["0.5623790762907029 mm"]', '["0.562379076290703 mm"]');
  differs('{"0.5623790762907029":1}', '{"0.562379076290703":1}');
  differs('["a\\"0.5623790762907029"]', '["a\\"0.562379076290703"]');
  differs('{"$number":"NaN"}', '{"$number":"Infinity"}');
  differs('{"$bytes":"AAE="}', '{"$bytes":"AAI="}');
  same('["\\\\",0.5623790762907029,"\\""]', '["\\\\",0.562379076290703,"\\""]');
  same('{"1":0.5623790762907029}', '{"1":0.562379076290703}');
});

test('a string of many megabytes is read', () => {
  const bytes = 'A'.repeat(8 << 20);
  // Not `same`: its message would print both texts.
  assert.ok(sameVector(`["${bytes}",0.5623790762907029]`, `["${bytes}",0.562379076290703]`));
});

const suite = (x: string, n: number) => `{\n  "x": ${x},\n  "n": ${n}\n}\n`;
const arm64 = suite('0.5623790762907029', 1);
const amd64 = suite('0.562379076290703', 1);

async function withPath(body: (path: string) => Promise<void>): Promise<void> {
  const dir = await mkdtemp(join(tmpdir(), 'same-vector-test-'));
  try {
    await body(join(dir, 'x.json'));
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

test('a suite that differs by a rounding is current, and a write leaves its bytes alone', async () => {
  await withPath(async (path) => {
    await writeFile(`${path}.zst`, zlib.zstdCompressSync(arm64));
    const before = await readFile(`${path}.zst`);
    assert.equal(await syncVector(path, amd64, 'check'), 'current');
    assert.equal(await syncVector(path, amd64, 'write'), 'current');
    assert.deepEqual(await readFile(`${path}.zst`), before);
  });
  await withPath(async (path) => {
    await writeFile(path, arm64);
    assert.equal(await writeVector(path, amd64, { compress: false }), false);
    assert.equal(await readFile(path, 'utf8'), arm64);
  });
});

test('a suite with a real difference is written whole', async () => {
  await withPath(async (path) => {
    await writeFile(`${path}.zst`, zlib.zstdCompressSync(arm64));
    const next = suite('0.562379076290703', 2);
    assert.equal(await syncVector(path, next, 'check'), 'stale');
    assert.equal(await syncVector(path, next, 'write'), 'wrote');
    assert.equal(await readVector(path), next);
  });
});
