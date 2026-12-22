import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import {
  assertSha512Tag,
  sha512Bytes,
  sha512Hex,
  sha512Tag,
} from '../src/sha512.js';

const encoder = new TextEncoder();

function oracleSha512Bytes(input: Uint8Array): Uint8Array {
  return new Uint8Array(createHash('sha512').update(input).digest());
}

function oracleSha512Hex(input: Uint8Array): string {
  return createHash('sha512').update(input).digest('hex');
}

describe('sha512 helpers', () => {
  it('matches node:crypto bit-for-bit on empty bytes', async () => {
    const input = new Uint8Array(0);
    const expectedBytes = oracleSha512Bytes(input);
    const expectedHex = oracleSha512Hex(input);
    const expectedTag = `sha512:${expectedHex}`;

    const actualBytes = await sha512Bytes(input);
    expect(actualBytes).toBeInstanceOf(Uint8Array);
    expect(actualBytes.byteLength).toBe(64);
    expect(actualBytes).toEqual(expectedBytes);
    expect(await sha512Hex(input)).toBe(expectedHex);
    expect(await sha512Tag(input)).toBe(expectedTag);
    expect(() => assertSha512Tag(expectedTag)).not.toThrow();
  });

  it('matches node:crypto bit-for-bit on "abc"', async () => {
    const input = encoder.encode('abc');
    const expectedBytes = oracleSha512Bytes(input);
    const expectedHex = oracleSha512Hex(input);
    const expectedTag = `sha512:${expectedHex}`;

    expect(await sha512Bytes(input)).toEqual(expectedBytes);
    expect(await sha512Hex(input)).toBe(expectedHex);
    expect(await sha512Tag(input)).toBe(expectedTag);
    expect(() => assertSha512Tag(expectedTag)).not.toThrow();
  });

  it('produces a different digest on a 1-byte tamper difference', async () => {
    const original = encoder.encode('abc');
    const tampered = new Uint8Array(original);
    tampered[2] ^= 0x01;

    expect(await sha512Bytes(tampered)).not.toEqual(await sha512Bytes(original));
    expect(await sha512Hex(tampered)).not.toBe(await sha512Hex(original));
    expect(await sha512Tag(tampered)).not.toBe(await sha512Tag(original));

    expect(await sha512Bytes(tampered)).toEqual(oracleSha512Bytes(tampered));
    expect(await sha512Hex(tampered)).toBe(oracleSha512Hex(tampered));
  });

  describe('assertSha512Tag red witnesses', () => {
    const validHex = oracleSha512Hex(encoder.encode('abc'));

    it('rejects truncated 64-hex tag', () => {
      expect(() => assertSha512Tag(`sha512:${validHex.slice(0, 64)}`)).toThrow();
    });

    it('rejects uppercase hex tag', () => {
      expect(() => assertSha512Tag(`sha512:${validHex.toUpperCase()}`)).toThrow();
    });

    it('rejects tag with missing prefix', () => {
      expect(() => assertSha512Tag(validHex)).toThrow();
    });

    it('rejects tag with wrong prefix', () => {
      expect(() => assertSha512Tag(`sha256:${validHex}`)).toThrow();
    });
  });
});
