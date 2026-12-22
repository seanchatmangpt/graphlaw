import { describe, expect, it } from 'vitest';
import {
  CNSA2_ALLOWED_ALGS,
  assertCnsa2Allowed,
  isCnsa2Allowed,
} from '../src/cnsa2_allowlist.js';

const EXPECTED_0X0014_ALGS = [
  'sha-512',
  'aes-256-gcm',
  'aes-256-gmac',
  'hkdf-sha-512',
  'ml-kem-1024',
  'ml-dsa-87',
  'lms',
  'xmss',
] as const;

const RED_WITNESS_0X0014_REJECTED_ALGS = [
  'slh-dsa-sha2-256f',
  'rsa-2048',
  'ecdsa-p256',
  'sha-256',
  'ml-dsa-44',
  'ed25519',
  'blake2b',
  'ml-kem-768',
  'ml-dsa-65',
] as const;

describe('cnsa2_allowlist', () => {
  it('exports the exact 8 allowed 0x0014 algorithms', () => {
    expect(CNSA2_ALLOWED_ALGS.size).toBe(8);
    for (const alg of EXPECTED_0X0014_ALGS) {
      expect(CNSA2_ALLOWED_ALGS.has(alg)).toBe(true);
    }
  });

  it.each(EXPECTED_0X0014_ALGS)(
    'allows 0x0014 algorithm %s via isCnsa2Allowed and assertCnsa2Allowed',
    (alg) => {
      expect(isCnsa2Allowed(alg)).toBe(true);
      expect(() => assertCnsa2Allowed(alg)).not.toThrow();
      expect(() => assertCnsa2Allowed(alg, 0x0014)).not.toThrow();
    },
  );

  describe('Red Witnesses for 0x0014 rejections', () => {
    it.each(RED_WITNESS_0X0014_REJECTED_ALGS)(
      'rejects %s on 0x0014 with 0xE820 error',
      (alg) => {
        expect(isCnsa2Allowed(alg)).toBe(false);
        expect(() => assertCnsa2Allowed(alg)).toThrow(/0xE820/);
        expect(() => assertCnsa2Allowed(alg, 0x0014)).toThrow(/0xE820/);
      },
    );
  });

  it('accepts slh-dsa-sha2-256f on profile 0x0015', () => {
    expect(() => assertCnsa2Allowed('slh-dsa-sha2-256f', 0x0015)).not.toThrow();
    expect(isCnsa2Allowed('slh-dsa-sha2-256f')).toBe(false);
  });

  it('throws 0xE820 for unknown cryptographic profiles', () => {
    expect(() => assertCnsa2Allowed('sha-512', 0x0000)).toThrow(/0xE820/);
    expect(() => assertCnsa2Allowed('sha-512', 0x9999)).toThrow(/0xE820/);
    expect(() => assertCnsa2Allowed('sha-512', -1)).toThrow(/0xE820/);
  });
});
