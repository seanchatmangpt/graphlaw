// cnsa2_allowlist.ts — strict fail-closed cryptographic algorithm allowlist for profile 0x0014 (cnsa2-nss).

const PROFILE_CNSA2_NSS = 0x0014;
const PROFILE_CNSA2_SLH = 0x0015;

/**
 * Strict algorithm allowlist for cryptographic profile 0x0014 (cnsa2-nss).
 */
export const CNSA2_ALLOWED_ALGS: ReadonlySet<string> = new Set([
  'sha-512',
  'aes-256-gcm',
  'aes-256-gmac',
  'hkdf-sha-512',
  'ml-kem-1024',
  'ml-dsa-87',
  'lms',
  'xmss',
]);

const PROFILE_0X0015_ALLOWED_ALGS: ReadonlySet<string> = new Set([
  ...CNSA2_ALLOWED_ALGS,
  'slh-dsa',
  'slh-dsa-sha2-256f',
]);

const PROFILE_ALLOWLISTS: ReadonlyMap<number, ReadonlySet<string>> = new Map([
  [PROFILE_CNSA2_NSS, CNSA2_ALLOWED_ALGS],
  [PROFILE_CNSA2_SLH, PROFILE_0X0015_ALLOWED_ALGS],
]);

function formatProfileId(profileId: number): string {
  return typeof profileId === 'number' && Number.isInteger(profileId) && profileId >= 0
    ? `0x${profileId.toString(16).padStart(4, '0')}`
    : String(profileId);
}

/**
 * Returns true iff `alg` is strictly in the 0x0014 (cnsa2-nss) allowlist.
 */
export function isCnsa2Allowed(alg: string): boolean {
  return typeof alg === 'string' && CNSA2_ALLOWED_ALGS.has(alg);
}

/**
 * Fail-closed assertion that `alg` is allowlisted under `profileId` (defaults to 0x0014).
 * Profile 0x0015 additionally allows `slh-dsa` and `slh-dsa-sha2-256f`.
 * Throws an Error naming 0xE820 on non-allowlisted algorithms or unknown profiles.
 */
export function assertCnsa2Allowed(alg: string, profileId: number = PROFILE_CNSA2_NSS): void {
  const allowlist = PROFILE_ALLOWLISTS.get(profileId);
  const profileLabel = formatProfileId(profileId);
  if (!allowlist) {
    throw new Error(`0xE820: unknown cryptographic profile ${profileLabel}`);
  }
  if (typeof alg !== 'string' || !allowlist.has(alg)) {
    throw new Error(
      `0xE820: algorithm "${String(alg)}" is not allowlisted for profile ${profileLabel}`,
    );
  }
}
