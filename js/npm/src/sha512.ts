/**
 * Zero-dependency SHA-512 utilities built on WebCrypto SubtleCrypto.
 * Enforces canonical 64-byte (128 lowercase hex) `sha512:` tagged digests.
 */

const SHA512_BYTE_LENGTH = 64;
const SHA512_HEX_LENGTH = 128;
const SHA512_PREFIX = "sha512:";
const LOWERCASE_HEX_RE = /^[0-9a-f]{128}$/;
const ALL_ZERO_SHA512_HEX = "0".repeat(SHA512_HEX_LENGTH);

const HEX_TABLE: readonly string[] = Array.from({ length: 256 }, (_, i) =>
  i.toString(16).padStart(2, "0")
);

/**
 * Convert raw bytes to a lowercase hexadecimal string.
 */
export function toHex(bytes: Uint8Array): string {
  let out = "";
  for (let i = 0; i < bytes.length; i++) {
    out += HEX_TABLE[bytes[i]];
  }
  return out;
}

/**
 * Compute the raw SHA-512 digest bytes via WebCrypto.
 * Asserts the output is exactly 64 bytes.
 */
export async function sha512Bytes(data: Uint8Array): Promise<Uint8Array> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) {
    throw new Error("WebCrypto SubtleCrypto is unavailable in this runtime");
  }
  // Copy into a dedicated ArrayBuffer-backed view for strict BufferSource compatibility.
  const input = new Uint8Array(data.byteLength);
  input.set(data);
  const digest = await subtle.digest("SHA-512", input);
  const out = new Uint8Array(digest);
  if (out.byteLength !== SHA512_BYTE_LENGTH) {
    throw new Error(
      `SHA-512 digest length mismatch: expected ${SHA512_BYTE_LENGTH} bytes, got ${out.byteLength}`
    );
  }
  return out;
}

/**
 * Compute the lowercase 128-character hexadecimal SHA-512 digest.
 */
export async function sha512Hex(data: Uint8Array): Promise<string> {
  const bytes = await sha512Bytes(data);
  const hex = toHex(bytes);
  if (hex.length !== SHA512_HEX_LENGTH || !LOWERCASE_HEX_RE.test(hex)) {
    throw new Error("SHA-512 hex digest failed canonical 128 lowercase hex check");
  }
  return hex;
}

/**
 * Compute a tagged SHA-512 digest of the form `sha512:<128 lowercase hex>`.
 */
export async function sha512Tag(data: Uint8Array): Promise<string> {
  const hex = await sha512Hex(data);
  return `${SHA512_PREFIX}${hex}`;
}

/**
 * Assert that `tag` is a canonical non-zero `sha512:<128 lowercase hex>` digest tag.
 * Throws Error on missing prefix, wrong length, non-lowercase hex characters, or all-zero digest.
 */
export function assertSha512Tag(tag: string): void {
  if (typeof tag !== "string") {
    throw new Error("Invalid digest tag: expected string");
  }
  if (!tag.startsWith(SHA512_PREFIX)) {
    throw new Error(`Invalid digest tag: missing "${SHA512_PREFIX}" prefix`);
  }
  const hex = tag.slice(SHA512_PREFIX.length);
  if (hex.length !== SHA512_HEX_LENGTH) {
    throw new Error(
      `Invalid digest tag: expected ${SHA512_HEX_LENGTH} hex chars after "${SHA512_PREFIX}", got ${hex.length}`
    );
  }
  if (!LOWERCASE_HEX_RE.test(hex)) {
    throw new Error("Invalid digest tag: digest must be lowercase hexadecimal");
  }
  if (hex === ALL_ZERO_SHA512_HEX) {
    throw new Error("Invalid digest tag: all-zero digest is forbidden");
  }
}
