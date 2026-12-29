//! Offline-verifiable `SHA-512` (`HMAC-SHA-512` / `SHA-512-CHAIN-PHASE0`)
//! attestations over receipts and leases.
//!
//! A plain [`Receipt`] is only a record: anyone able to write triples can write
//! one. An [`Attestation`] binds a canonical payload (sorted-key, no-whitespace
//! JSON) to a deterministic `SHA-512` HMAC seal key. Classical Ed25519
//! (`alg: "ed25519"`) is removed and fails closed with `0xE401`
//! (`ERR_CRYPTO_DOWNGRADE_0xE401`). Verification needs only the payload, the
//! attestation, and a caller-supplied [`TrustedKeys`] set: no network, no clock.
//!
//! Attestation fields: `payload_sha512` is `"sha512:<128 lowercase hex>"` of
//! the canonical payload, `key_id` is `"sha512:<128 lowercase hex>"` of the
//! 32-byte verifying key, `signature` is the 64-byte (128 lowercase hex)
//! `HMAC-SHA-512` seal over the domain-separated payload bytes.

use std::collections::BTreeMap;
use std::fmt;

use sha2::{Digest, Sha512};

use crate::canon::{sha512_hex, sha512_hex32};
use crate::law::{Lease, Receipt, SignedLease};

/// Canonical refusal code for classical Ed25519 / algorithm downgrade (`0xE401`).
pub const ERR_CRYPTO_DOWNGRADE_0XE401: &str = "0xE401";

/// Why an attestation was refused.
///
/// This enum is `#[non_exhaustive]`: variants may be added in a minor release, so
/// downstream `match` expressions need a wildcard arm.
///
/// ```
/// use graphlaw::attest::AttestError;
///
/// let e = AttestError::UnknownKey;
/// let trusted_later = match e {
///     AttestError::UnknownKey => true,
///     _ => false, // required: new variants may be added
/// };
/// assert!(trusted_later);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AttestError {
    /// The signature does not verify, or the payload no longer matches the
    /// digest the attestation was issued over.
    BadSignature,
    /// The attestation's `key_id` is not in the trusted key set.
    UnknownKey,
    /// A key, signature or attestation document is not well-formed.
    Malformed(String),
    /// Classical algorithm (such as Ed25519) or non-compliant profile refused (`0xE401`).
    ProfileRefused0xE401(String),
}

impl fmt::Display for AttestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttestError::BadSignature => write!(f, "bad signature"),
            AttestError::UnknownKey => write!(f, "attestation key is not trusted"),
            AttestError::Malformed(m) => write!(f, "malformed attestation: {m}"),
            AttestError::ProfileRefused0xE401(m) => {
                write!(f, "ERR_CRYPTO_DOWNGRADE_0xE401: {m}")
            }
        }
    }
}

impl std::error::Error for AttestError {}

/// Validate an attestation algorithm label against the `0x0014` (`CNSA2-NSS`) profile.
///
/// Classical `"ed25519"` and other non-compliant algorithms fail closed with
/// [`AttestError::ProfileRefused0xE401`].
pub fn check_attest_algorithm(alg: &str) -> Result<(), AttestError> {
    if alg.trim().is_empty() {
        return Err(AttestError::ProfileRefused0xE401(
            "empty attestation algorithm label under 0x0014".to_string(),
        ));
    }
    match crate::crypto_profile::check_attest_algorithm(alg) {
        Ok(()) => Ok(()),
        Err(r) => Err(AttestError::ProfileRefused0xE401(r.to_string())),
    }
}

/// Lowercase hex encoding.
///
/// ```
/// use graphlaw::attest::{hex_decode, hex_encode};
///
/// assert_eq!(hex_encode(&[0x0f, 0xa0]), "0fa0");
/// assert_eq!(hex_decode(&hex_encode(&[0xde, 0xad])), Some(vec![0xde, 0xad]));
/// ```
pub fn hex_encode(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

/// The `SHA-512[..32]` (first 256 bits, lowercase hex) digest a proof lease is computed over (WP P01): the
/// content identity of the exact source bytes a caller leases against.
/// [`crate::proof_lease::verify_leased_proof`] binds `check_proof` to this
/// digest, so a proof is only ever checked against the bytes the lease
/// covers.
///
/// ```
/// use graphlaw::attest::lease_digest;
///
/// let digest = lease_digest(b"law bytes");
/// assert_eq!(digest.len(), 64);
/// assert_eq!(digest, lease_digest(b"law bytes"));
/// assert_ne!(digest, lease_digest(b"other bytes"));
/// ```
pub fn lease_digest(payload: &[u8]) -> String {
    sha512_hex32(payload)
}

/// The full 512-bit (128 lowercase hex characters) SHA-512 digest a proof
/// lease is computed over.
pub fn lease_digest_sha512(payload: &[u8]) -> String {
    crate::canon::sha512_hex(payload)
}

/// Hex decoding (either case); `None` on odd length or a non-hex digit.
///
/// ```
/// use graphlaw::attest::hex_decode;
///
/// assert_eq!(hex_decode("0Fa0"), Some(vec![0x0f, 0xa0]));
/// assert_eq!(hex_decode("abc"), None); // odd length
/// assert_eq!(hex_decode("zz"), None); // not hex
/// ```
pub fn hex_decode(s: &str) -> Option<Vec<u8>> {
    hex::decode(s).ok()
}

fn malformed(m: impl Into<String>) -> AttestError {
    AttestError::Malformed(m.into())
}

fn lower_hexlen(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

const PHASE0_KEY_DOMAIN: &[u8] = b"GLAW_PHASE0_ATTEST_MAC_KEY_V1\0";
const PHASE0_MAC_DOMAIN: &[u8] = b"GLAW_ATTEST_SHA512_V1\0";

fn derive_mac_key(seed: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha512::new();
    h.update(PHASE0_KEY_DOMAIN);
    h.update(seed);
    let digest = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest[..32]);
    out
}

fn hmac_sha512(key: &[u8; 32], domain: &[u8], payload: &[u8]) -> [u8; 64] {
    const BLOCK: usize = 128;
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..32 {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Sha512::new();
    inner.update(ipad);
    inner.update(domain);
    inner.update(payload);
    let inner_digest = inner.finalize();

    let mut outer = Sha512::new();
    outer.update(opad);
    outer.update(inner_digest);
    let outer_digest = outer.finalize();
    let mut out = [0u8; 64];
    out.copy_from_slice(&outer_digest);
    out
}

/// An `HMAC-SHA-512` (`SHA-512-CHAIN-PHASE0`) signing key (32-byte seed). Debug output never shows the seed.
pub struct SigningKey([u8; 32]);

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SigningKey(key_id={})", self.verifying_key().key_id())
    }
}

impl SigningKey {
    /// Build a signing key from a caller-supplied 32-byte seed (no RNG is used).
    ///
    /// ```
    /// use graphlaw::attest::SigningKey;
    ///
    /// let key = SigningKey::from_seed([7; 32]);
    /// // Key derivation is deterministic: same seed, same verifying key.
    /// assert_eq!(
    ///     key.verifying_key().to_hex(),
    ///     SigningKey::from_seed([7; 32]).verifying_key().to_hex()
    /// );
    /// // Debug output never shows the seed bytes.
    /// assert!(!format!("{key:?}").contains("070707"));
    /// ```
    pub fn from_seed(seed: [u8; 32]) -> Self {
        SigningKey(seed)
    }

    /// Build a signing key from a 64-character hex seed.
    ///
    /// ```
    /// use graphlaw::attest::SigningKey;
    ///
    /// let hex = "ab".repeat(32);
    /// let key = SigningKey::from_seed_hex(&hex)?;
    /// // Same key as building from the equivalent raw seed bytes.
    /// let raw: [u8; 32] = hex.as_str().as_bytes().chunks(2)
    ///     .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap())
    ///     .collect::<Vec<u8>>()
    ///     .try_into()
    ///     .unwrap();
    /// assert_eq!(key.verifying_key(), SigningKey::from_seed(raw).verifying_key());
    /// assert!(SigningKey::from_seed_hex("zz").is_err()); // not hex
    /// assert!(SigningKey::from_seed_hex("ab").is_err()); // too short
    /// # Ok::<(), graphlaw::attest::AttestError>(())
    /// ```
    pub fn from_seed_hex(hex: &str) -> Result<Self, AttestError> {
        if !lower_hexlen(hex, 64) {
            return Err(malformed("seed must be 64 lowercase hex chars"));
        }
        let bytes = hex_decode(hex).ok_or_else(|| malformed("seed is not hex"))?;
        let seed: [u8; 32] = bytes
            .try_into()
            .map_err(|_| malformed("seed must be 32 bytes"))?;
        if seed == [0u8; 32] {
            return Err(malformed("seed must not be all-zero"));
        }
        Ok(Self::from_seed(seed))
    }

    /// The verifying half of this signing key (derived via domain-separated `SHA-512`).
    ///
    /// ```
    /// use graphlaw::attest::SigningKey;
    ///
    /// let key = SigningKey::from_seed([1; 32]);
    /// assert_eq!(
    ///     key.verifying_key().to_hex(),
    ///     SigningKey::from_seed([1; 32]).verifying_key().to_hex()
    /// );
    /// ```
    pub fn verifying_key(&self) -> VerifyingKey {
        let vk = derive_mac_key(&self.0);
        if vk == [0u8; 32] {
            unreachable!("SHA-512 derived verifying key cannot be all-zero");
        }
        VerifyingKey(vk)
    }
}

/// A 32-byte `HMAC-SHA-512` verifying key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyingKey([u8; 32]);

impl VerifyingKey {
    /// Parse a verifying key from its 32 raw bytes.
    ///
    /// ```
    /// use graphlaw::attest::{hex_decode, SigningKey, VerifyingKey};
    ///
    /// let vk = SigningKey::from_seed([3; 32]).verifying_key();
    /// let raw: [u8; 32] = hex_decode(&vk.to_hex()).unwrap().try_into().unwrap();
    /// assert_eq!(VerifyingKey::from_bytes(&raw)?.to_hex(), vk.to_hex());
    /// # Ok::<(), graphlaw::attest::AttestError>(())
    /// ```
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, AttestError> {
        if *bytes == [0u8; 32] {
            return Err(malformed("verifying key must not be all-zero"));
        }
        Ok(VerifyingKey(*bytes))
    }

    /// Parse a verifying key from 64 hex characters.
    ///
    /// ```
    /// use graphlaw::attest::{SigningKey, VerifyingKey};
    ///
    /// let vk = SigningKey::from_seed([3; 32]).verifying_key();
    /// assert_eq!(VerifyingKey::from_hex(&vk.to_hex())?.to_hex(), vk.to_hex());
    /// assert!(VerifyingKey::from_hex("zz").is_err());
    /// # Ok::<(), graphlaw::attest::AttestError>(())
    /// ```
    pub fn from_hex(hex: &str) -> Result<Self, AttestError> {
        if !lower_hexlen(hex, 64) {
            return Err(malformed("verifying key must be 64 lowercase hex chars"));
        }
        let bytes = hex_decode(hex).ok_or_else(|| malformed("verifying key is not hex"))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| malformed("verifying key must be 32 bytes"))?;
        if arr == [0u8; 32] {
            return Err(malformed("verifying key must not be all-zero"));
        }
        Self::from_bytes(&arr)
    }

    /// Lower-case hex of the 32 raw key bytes.
    ///
    /// ```
    /// use graphlaw::attest::SigningKey;
    ///
    /// let hex = SigningKey::from_seed([4; 32]).verifying_key().to_hex();
    /// assert_eq!(hex.len(), 64);
    /// assert!(hex.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    /// ```
    pub fn to_hex(&self) -> String {
        hex_encode(&self.0)
    }

    /// `"sha512:<128 lowercase hex>"` of the verifying key bytes.
    ///
    /// ```
    /// use graphlaw::attest::SigningKey;
    ///
    /// let vk = SigningKey::from_seed([5; 32]).verifying_key();
    /// assert!(vk.key_id().starts_with("sha512:"));
    /// assert_eq!(vk.key_id().len(), 135);
    /// assert_eq!(vk.key_id(), SigningKey::from_seed([5; 32]).verifying_key().key_id());
    /// ```
    pub fn key_id(&self) -> String {
        format!("sha512:{}", sha512_hex(&self.0))
    }
}

/// The set of public keys a verifier is willing to accept, keyed by `key_id`.
#[derive(Debug, Clone, Default)]
pub struct TrustedKeys(BTreeMap<String, VerifyingKey>);

impl TrustedKeys {
    /// An empty trust set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Trust `key`.
    ///
    /// ```
    /// use graphlaw::attest::{SigningKey, TrustedKeys};
    ///
    /// let mut trusted = TrustedKeys::new();
    /// assert!(trusted.is_empty());
    /// trusted.insert(SigningKey::from_seed([6; 32]).verifying_key());
    /// assert_eq!(trusted.len(), 1);
    /// ```
    pub fn insert(&mut self, key: VerifyingKey) {
        self.0.insert(key.key_id(), key);
    }

    /// Build from hex public keys.
    ///
    /// ```
    /// use graphlaw::attest::{SigningKey, TrustedKeys};
    ///
    /// let hex = SigningKey::from_seed([6; 32]).verifying_key().to_hex();
    /// let trusted = TrustedKeys::from_hex([hex])?;
    /// assert_eq!(trusted.len(), 1);
    /// assert!(TrustedKeys::from_hex(["zz"]).is_err());
    /// # Ok::<(), graphlaw::attest::AttestError>(())
    /// ```
    pub fn from_hex<I, S>(keys: I) -> Result<Self, AttestError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut t = Self::new();
        for k in keys {
            t.insert(VerifyingKey::from_hex(k.as_ref())?);
        }
        Ok(t)
    }

    /// Look up a trusted key by its key id.
    ///
    /// ```
    /// use graphlaw::attest::{SigningKey, TrustedKeys};
    ///
    /// let key = SigningKey::from_seed([6; 32]);
    /// let mut trusted = TrustedKeys::new();
    /// trusted.insert(key.verifying_key());
    /// assert!(trusted.get(&key.verifying_key().key_id()).is_some());
    /// assert!(trusted.get("deadbeef").is_none());
    /// ```
    pub fn get(&self, key_id: &str) -> Option<&VerifyingKey> {
        self.0.get(key_id)
    }

    /// True when no key is trusted.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Number of trusted keys.
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

/// Detached signature over a canonical payload.
///
/// ```
/// use graphlaw::{attest::{sign_receipt, verify_receipt, SigningKey, TrustedKeys}, dialect::Dialect, law::{LawState, Step}};
///
/// let key = SigningKey::from_seed([9; 32]);
/// let mut trusted = TrustedKeys::new();
/// trusted.insert(key.verifying_key());
/// let s = LawState::parse(b"<urn:a> <urn:p> <urn:b> .\n", Dialect::NTriples, None)?;
/// let (_c, receipt) = s.transition(&Step::EntailRdfs)?;
/// let att = sign_receipt(&key, &receipt);
/// assert!(verify_receipt(&receipt, &att, &trusted).is_ok());
/// // Any change to the receipt breaks the signature.
/// let mut forged = receipt.clone();
/// forged.added += 1;
/// assert!(verify_receipt(&forged, &att, &trusted).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attestation {
    /// `"sha512:<128 lowercase hex>"` of the canonical payload.
    pub payload_sha512: String,
    /// Identifier of the signing key (`"sha512:<128 lowercase hex>"`).
    pub key_id: String,
    /// Lowercase hex 64-byte `HMAC-SHA-512` seal over the payload bytes.
    pub signature: String,
}

impl Attestation {
    /// Canonical JSON: `{"key_id":..,"payload_sha512":..,"signature":..}`.
    ///
    /// ```
    /// use graphlaw::attest::{sign_bytes, Attestation, SigningKey};
    ///
    /// let att = sign_bytes(&SigningKey::from_seed([9; 32]), b"payload");
    /// let text = att.to_json();
    /// assert!(text.starts_with("{\"key_id\":\""));
    /// assert_eq!(Attestation::from_json(&text)?, att);
    /// # Ok::<(), graphlaw::attest::AttestError>(())
    /// ```
    pub fn to_json(&self) -> String {
        format!(
            "{{\"key_id\":\"{}\",\"payload_sha512\":\"{}\",\"signature\":\"{}\"}}",
            self.key_id, self.payload_sha512, self.signature
        )
    }

    /// Strict inverse of [`Attestation::to_json`] (the exact canonical form).
    ///
    /// Classical `"alg": "ed25519"` attestations fail closed with
    /// [`AttestError::ProfileRefused0xE401`].
    ///
    /// ```
    /// use graphlaw::attest::{sign_bytes, Attestation, SigningKey};
    ///
    /// let att = sign_bytes(&SigningKey::from_seed([9; 32]), b"payload");
    /// assert_eq!(Attestation::from_json(&att.to_json())?, att);
    /// // Anything that is not the exact canonical shape is refused.
    /// assert!(Attestation::from_json("{\"key_id\":\"x\"}").is_err());
    /// # Ok::<(), graphlaw::attest::AttestError>(())
    /// ```
    pub fn from_json(text: &str) -> Result<Self, AttestError> {
        if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text)
            && let Some(serde_json::Value::String(alg)) = map.get("alg")
        {
            check_attest_algorithm(alg)?;
            return Err(malformed("unexpected `alg` field in canonical attestation"));
        }
        let rest = text
            .strip_prefix("{\"key_id\":\"")
            .ok_or_else(|| malformed("not a canonical attestation"))?;
        let (key_id, rest) = rest
            .split_once("\",\"payload_sha512\":\"")
            .ok_or_else(|| malformed("missing payload_sha512"))?;
        let (payload_sha512, rest) = rest
            .split_once("\",\"signature\":\"")
            .ok_or_else(|| malformed("missing signature"))?;
        let signature = rest
            .strip_suffix("\"}")
            .ok_or_else(|| malformed("trailing content"))?;
        let a = Attestation {
            payload_sha512: payload_sha512.to_string(),
            key_id: key_id.to_string(),
            signature: signature.to_string(),
        };
        a.check_shape()?;
        Ok(a)
    }

    fn check_shape(&self) -> Result<(), AttestError> {
        if self.key_id.to_ascii_lowercase().starts_with("ed25519:") {
            return Err(AttestError::ProfileRefused0xE401(
                "classical Ed25519 key_id is refused under 0x0014".to_string(),
            ));
        }
        let is_sha512 = |s: &str| {
            s.strip_prefix("sha512:")
                .is_some_and(|hex| lower_hexlen(hex, 128))
        };
        if !is_sha512(&self.payload_sha512)
            || !is_sha512(&self.key_id)
            || !lower_hexlen(&self.signature, 128)
        {
            return Err(malformed(
                "payload_sha512 and key_id must be sha512:<128 lowercase hex>; signature must be 128 lowercase hex",
            ));
        }
        if self.payload_sha512["sha512:".len()..]
            .bytes()
            .all(|b| b == b'0')
            || self.key_id["sha512:".len()..].bytes().all(|b| b == b'0')
            || self.signature.bytes().all(|b| b == b'0')
        {
            return Err(malformed(
                "payload_sha512, key_id, and signature must not be all-zero",
            ));
        }
        Ok(())
    }
}

/// Sign arbitrary payload bytes with deterministic `HMAC-SHA-512`.
///
/// ```
/// use graphlaw::attest::{sign_bytes, verify_bytes, SigningKey, TrustedKeys};
///
/// let key = SigningKey::from_seed([9; 32]);
/// let mut trusted = TrustedKeys::new();
/// trusted.insert(key.verifying_key());
/// let att = sign_bytes(&key, b"law payload");
/// assert!(verify_bytes(b"law payload", &att, &trusted).is_ok());
/// // Any other payload fails verification.
/// assert!(verify_bytes(b"OTHER", &att, &trusted).is_err());
/// ```
pub fn sign_bytes(key: &SigningKey, payload: &[u8]) -> Attestation {
    let vk = key.verifying_key();
    let mac = hmac_sha512(&vk.0, PHASE0_MAC_DOMAIN, payload);
    Attestation {
        payload_sha512: format!("sha512:{}", sha512_hex(payload)),
        key_id: vk.key_id(),
        signature: hex_encode(&mac),
    }
}

/// Verify `att` over `payload` against `trusted`. Order: classical-alg refusal
/// (`ProfileRefused0xE401`), shape (`Malformed`), payload digest
/// (`BadSignature`), key trust (`UnknownKey`), `HMAC-SHA-512` seal
/// (`BadSignature`).
///
/// ```
/// use graphlaw::attest::{sign_bytes, verify_bytes, SigningKey, TrustedKeys};
///
/// let key = SigningKey::from_seed([9; 32]);
/// let mut trusted = TrustedKeys::new();
/// trusted.insert(key.verifying_key());
/// let att = sign_bytes(&key, b"payload");
/// assert!(verify_bytes(b"payload", &att, &trusted).is_ok());
/// // A key outside the trust set is refused even with a valid signature.
/// assert_eq!(
///     verify_bytes(b"payload", &att, &TrustedKeys::new()),
///     Err(graphlaw::attest::AttestError::UnknownKey)
/// );
/// ```
pub fn verify_bytes(
    payload: &[u8],
    att: &Attestation,
    trusted: &TrustedKeys,
) -> Result<(), AttestError> {
    att.check_shape()?;
    let expected = format!("sha512:{}", sha512_hex(payload));
    if !crate::canon::ct_eq_bytes(att.payload_sha512.as_bytes(), expected.as_bytes()) {
        return Err(AttestError::BadSignature);
    }
    let key = trusted.get(&att.key_id).ok_or(AttestError::UnknownKey)?;
    let raw = hex_decode(&att.signature).ok_or_else(|| malformed("signature is not hex"))?;
    if raw.len() != 64 {
        return Err(malformed("signature length"));
    }
    let expected_mac = hmac_sha512(&key.0, PHASE0_MAC_DOMAIN, payload);
    if crate::canon::ct_eq_bytes(&raw, &expected_mac) {
        Ok(())
    } else {
        Err(AttestError::BadSignature)
    }
}

pub(crate) fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn opt(s: Option<&str>) -> String {
    s.map_or_else(|| "null".to_string(), json_str)
}

/// The signed content of a receipt, as borrowed strings (so the same payload can
/// be rebuilt from a stored [`Receipt`] or from triples inside a state).
#[derive(Debug, Clone, Copy)]
pub struct ReceiptFields<'a> {
    /// Parent state id.
    pub parent: &'a str,
    /// Child state id.
    pub child: &'a str,
    /// Step name.
    pub step: &'a str,
    /// Backend authority capability.
    pub authority: &'a str,
    /// Backend authority revision.
    pub revision: &'a str,
    /// Quads added by the step.
    pub added: u64,
    /// Lease id, when the step ran under a lease.
    pub lease_id: Option<&'a str>,
    /// Plan digest, for plan steps.
    pub plan_sha512: Option<&'a str>,
    /// Subject digest, when the receipt is bound to a subject.
    pub subject_sha512: Option<&'a str>,
}

impl<'a> From<&'a Receipt> for ReceiptFields<'a> {
    fn from(r: &'a Receipt) -> Self {
        ReceiptFields {
            parent: &r.parent,
            child: &r.child,
            step: r.step,
            authority: r.authority.authority,
            revision: r.authority.revision,
            added: r.added as u64,
            lease_id: r.lease_id.as_deref(),
            plan_sha512: r.plan_sha512.as_deref(),
            subject_sha512: r.subject_sha512.as_deref(),
        }
    }
}

/// Canonical receipt payload: keys sorted, no whitespace, absent options `null`.
///
/// ```
/// use graphlaw::attest::{receipt_payload, ReceiptFields};
///
/// let f = ReceiptFields {
///     parent: "p",
///     child: "c",
///     step: "derive:rdfs",
///     authority: "duckdb",
///     revision: "v1",
///     added: 2,
///     lease_id: None,
///     plan_sha512: None,
///     subject_sha512: Some("sha512:abc"),
/// };
/// assert_eq!(
///     receipt_payload(&f),
///     "{\"added\":2,\"authority\":\"duckdb\",\"child\":\"c\",\"lease_id\":null,\
///      \"parent\":\"p\",\"plan_sha512\":null,\"revision\":\"v1\",\
///      \"step\":\"derive:rdfs\",\"subject_sha512\":\"sha512:abc\"}"
/// );
/// ```
pub fn receipt_payload(f: &ReceiptFields<'_>) -> String {
    format!(
        "{{\"added\":{},\"authority\":{},\"child\":{},\"lease_id\":{},\"parent\":{},\"plan_sha512\":{},\"revision\":{},\"step\":{},\"subject_sha512\":{}}}",
        f.added,
        json_str(f.authority),
        json_str(f.child),
        opt(f.lease_id),
        json_str(f.parent),
        opt(f.plan_sha512),
        json_str(f.revision),
        json_str(f.step),
        opt(f.subject_sha512),
    )
}

/// Sign a receipt.
///
/// Documented reason for no standalone doctest: exercising this needs a real
/// [`crate::law::Receipt`] from a [`crate::law::LawState`] transition, which the
/// struct-level example on [`Attestation`] already runs end to end — it calls
/// [`sign_receipt`] and [`verify_receipt`] together and asserts the forged-receipt
/// refusal.
pub fn sign_receipt(key: &SigningKey, receipt: &Receipt) -> Attestation {
    sign_bytes(key, receipt_payload(&receipt.into()).as_bytes())
}

/// Verify a receipt's attestation against `trusted`. See [`Attestation`]'s
/// struct-level example, which exercises this against [`sign_receipt`],
/// including the tampered-receipt refusal.
pub fn verify_receipt(
    receipt: &Receipt,
    att: &Attestation,
    trusted: &TrustedKeys,
) -> Result<(), AttestError> {
    let payload = receipt_payload(&receipt.into());
    if payload.is_empty() {
        return Err(malformed("receipt payload must not be empty"));
    }
    verify_bytes(payload.as_bytes(), att, trusted)
}

/// Canonical lease payload (sorted keys, no whitespace; `scope` order preserved).
///
/// ```
/// use graphlaw::attest::lease_payload;
/// use graphlaw::law::{Ceiling, Lease};
///
/// let lease = Lease {
///     id: "l1".into(),
///     holder: "agent".into(),
///     ceiling: Ceiling::Construct,
///     scope: vec!["derive:rdfs".into()],
///     expires_unix: 2_000,
///     issued_unix: 1_000,
/// };
/// assert_eq!(
///     lease_payload(&lease),
///     "{\"ceiling\":\"construct\",\"expires_unix\":2000,\"holder\":\"agent\",\
///      \"id\":\"l1\",\"issued_unix\":1000,\"scope\":[\"derive:rdfs\"]}"
/// );
/// ```
pub fn lease_payload(l: &Lease) -> String {
    let scope = l
        .scope
        .iter()
        .map(|s| json_str(s))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"ceiling\":{},\"expires_unix\":{},\"holder\":{},\"id\":{},\"issued_unix\":{},\"scope\":[{scope}]}}",
        json_str(l.ceiling.name()),
        l.expires_unix,
        json_str(&l.holder),
        json_str(&l.id),
        l.issued_unix,
    )
}

/// Issue a signed lease.
pub fn sign_lease(key: &SigningKey, lease: Lease) -> SignedLease {
    let attestation = sign_bytes(key, lease_payload(&lease).as_bytes());
    SignedLease { lease, attestation }
}

/// Verify a signed lease's signature (not its expiry: expiry needs a clock).
///
/// ```
/// use graphlaw::attest::{sign_lease, verify_lease, SigningKey, TrustedKeys};
/// use graphlaw::law::{Ceiling, Lease};
///
/// let key = SigningKey::from_seed([8; 32]);
/// let mut trusted = TrustedKeys::new();
/// trusted.insert(key.verifying_key());
/// let signed = sign_lease(&key, Lease {
///     id: "l".into(),
///     holder: "h".into(),
///     ceiling: Ceiling::Construct,
///     scope: vec!["derive:rdfs".into()],
///     expires_unix: 2_000,
///     issued_unix: 1_000,
/// });
/// assert!(verify_lease(&signed, &trusted).is_ok());
/// // An untrusted issuer key is refused.
/// assert!(verify_lease(&signed, &TrustedKeys::new()).is_err());
/// ```
pub fn verify_lease(signed: &SignedLease, trusted: &TrustedKeys) -> Result<(), AttestError> {
    verify_bytes(
        lease_payload(&signed.lease).as_bytes(),
        &signed.attestation,
        trusted,
    )
}

// ---------------------------------------------------------------------------
// Versioned dual-witness receipt envelope (ADR-CANONARROW Phase 3)
// ---------------------------------------------------------------------------
/// Receipt-fold constructors for the versioned dual-witness envelope.
///
/// `receipt_v1 = SHA-512(H_query ∥ H_pre ∥ H_post ∥ H_triples ∥ epoch)[..32]` (first 256 bits)
/// (ADR-CANONARROW §3.1, legacy shape, unchanged). `receipt_v2` prepends the
/// 15-byte domain-separation constant `b"GLAW_RECEIPT_V2"` and inserts
/// `H_columnar` before `epoch`, so the two folds cannot collide under any
/// permutation of their inputs. `epoch` folds as 8 bytes, little-endian.
pub mod receipt_fold {
    /// Domain-separation prefix for `receipt_v2` — exactly 15 bytes
    /// (ADR-CANONARROW §3.1).
    pub const GLAW_RECEIPT_V2: &[u8; 15] = b"GLAW_RECEIPT_V2";

    /// Domain null digest for non-tabular results:
    /// `CANON_ARROW_EMPTY_V1 = SHA-512(b"CANON_ARROW_EMPTY_V1")[..32]` (first 256 bits, ADR §3.1).
    /// Delegates to the canonical arm in `crate::egress::arrow`
    /// (`src/egress/arrow.rs::canon_arrow_empty_v1`, ADR Phase 1).
    pub fn canon_arrow_empty_v1() -> [u8; 32] {
        *crate::egress::arrow::canon_arrow_empty_v1()
    }

    /// The legacy v1 receipt fold (ADR §3.1): five fields, no prefix, no
    /// columnar witness. Frozen wire shape — any change here breaks every
    /// pinned v1 chain hash.
    pub fn receipt_v1(
        h_query: &[u8; 32],
        h_pre: &[u8; 32],
        h_post: &[u8; 32],
        h_triples: &[u8; 32],
        epoch: u64,
    ) -> [u8; 32] {
        use sha2::{Digest, Sha512};
        let mut h = Sha512::new();
        h.update(h_query);
        h.update(h_pre);
        h.update(h_post);
        h.update(h_triples);
        h.update(epoch.to_le_bytes());
        let d = h.finalize();
        d[..32].try_into().unwrap()
    }

    /// The v2 dual-witness receipt fold (ADR §3.1):
    /// `SHA-512("GLAW_RECEIPT_V2" ∥ H_query ∥ H_pre ∥ H_post ∥ H_triples ∥
    ///  H_columnar ∥ epoch)[..32]`. `receipt_v1` verifiers are untouched: this is
    /// a new constructor, not a modification of [`receipt_v1`].
    pub fn receipt_v2(
        h_query: &[u8; 32],
        h_pre: &[u8; 32],
        h_post: &[u8; 32],
        h_triples: &[u8; 32],
        h_columnar: &[u8; 32],
        epoch: u64,
    ) -> [u8; 32] {
        use sha2::{Digest, Sha512};
        let mut h = Sha512::new();
        h.update(GLAW_RECEIPT_V2);
        h.update(h_query);
        h.update(h_pre);
        h.update(h_post);
        h.update(h_triples);
        h.update(h_columnar);
        h.update(epoch.to_le_bytes());
        let d = h.finalize();
        d[..32].try_into().unwrap()
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::attest::hex_encode;

        /// Deterministic 32-byte test input from a counter.
        fn test_digest(seed: u8) -> [u8; 32] {
            crate::canon::sha512_32(&[seed])
        }

        /// Preservation proof: the v1 fold output is pinned to a golden
        /// digest computed and embedded at introduction time. Any change to
        /// the fold order, the epoch encoding, or the input layout flips
        /// this test.
        #[test]
        fn v1_fold_is_pinned() {
            let h_query = test_digest(1);
            let h_pre = test_digest(2);
            let h_post = test_digest(3);
            let h_triples = test_digest(4);
            let d = receipt_v1(&h_query, &h_pre, &h_post, &h_triples, 7);
            // Golden computed with SHA-512[..32] over the exact fold input
            // SHA-512[..32](0x01) ∥ SHA-512[..32](0x02) ∥ SHA-512[..32](0x03) ∥
            // SHA-512[..32](0x04) ∥ epoch=7u64_le.
            assert_eq!(
                hex_encode(&d),
                "7cc2ce61c9ce2138ce8a27e1751911f69fe11d24f11760696d9fa074064da715"
            );
        }

        /// v2 ≠ v1 for identical inputs, and the v2 prefix is exactly 15
        /// bytes and domain-separated.
        #[test]
        fn v2_differs_from_v1_and_prefix_is_15_bytes() {
            assert_eq!(GLAW_RECEIPT_V2.len(), 15);
            assert_eq!(b"GLAW_RECEIPT_V2", GLAW_RECEIPT_V2);
            let (a, b, c, d) = (
                test_digest(1),
                test_digest(2),
                test_digest(3),
                test_digest(4),
            );
            let v1 = receipt_v1(&a, &b, &c, &d, 7);
            let v2 = receipt_v2(&a, &b, &c, &d, &test_digest(5), 7);
            assert_ne!(v1, v2);
        }

        /// The empty-columnar arm: v2 over `CANON_ARROW_EMPTY_V1` equals a
        /// v2 computed with that exact digest, and equals itself
        /// (determinism), per ADR §3.1.
        #[test]
        fn v2_empty_columnar_arm_is_deterministic() {
            let (a, b, c, d) = (
                test_digest(1),
                test_digest(2),
                test_digest(3),
                test_digest(4),
            );
            let empty = canon_arrow_empty_v1();
            // CANON_ARROW_EMPTY_V1 itself is pinned (SHA-512[..32] over
            // the literal bytes b"CANON_ARROW_EMPTY_V1").
            assert_eq!(
                hex_encode(&empty),
                "da4dee21e0ba638571a21e8e06e418628eb9a57b4aca552c343362584103d7ea"
            );
            let sealed = receipt_v2(&a, &b, &c, &d, &empty, 0);
            let again = receipt_v2(&a, &b, &c, &d, &empty, 0);
            assert_eq!(sealed, again);
            // Full v2 golden over the same pinned inputs, epoch = 0.
            assert_eq!(
                hex_encode(&sealed),
                "5c5ff65fc9f913bbdd8fd460527bdeb0890fa5735daa8498740db5e3389de400"
            );
            // and a different epoch flips it (the fold is injective enough
            // on its inputs that a single flipped byte shows separation)
            assert_ne!(sealed, receipt_v2(&a, &b, &c, &d, &empty, 1));
        }

        #[test]
        fn lease_digest_sha512_is_128_lowercase_hex() {
            let digest = crate::attest::lease_digest_sha512(b"lease");
            assert_eq!(digest.len(), 128);
            assert!(digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_uppercase_hex(s: &str) -> String {
        let upper = s.to_ascii_uppercase();
        if upper != s {
            upper
        } else {
            format!("A{}", &s[1..])
        }
    }

    #[test]
    fn shape_and_verify_fail_closed_on_uppercase_and_all_zero() {
        let key = SigningKey::from_seed([9; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(key.verifying_key());
        let valid = sign_bytes(&key, b"payload");
        assert!(verify_bytes(b"payload", &valid, &trusted).is_ok());

        let bad_cases = [
            (
                "uppercase payload_sha512",
                Attestation {
                    payload_sha512: with_uppercase_hex(&valid.payload_sha512),
                    ..valid.clone()
                },
            ),
            (
                "uppercase key_id",
                Attestation {
                    key_id: with_uppercase_hex(&valid.key_id),
                    ..valid.clone()
                },
            ),
            (
                "uppercase signature",
                Attestation {
                    signature: with_uppercase_hex(&valid.signature),
                    ..valid.clone()
                },
            ),
            (
                "all-zero payload_sha512",
                Attestation {
                    payload_sha512: format!("sha512:{}", "0".repeat(128)),
                    ..valid.clone()
                },
            ),
            (
                "all-zero key_id",
                Attestation {
                    key_id: format!("sha512:{}", "0".repeat(128)),
                    ..valid.clone()
                },
            ),
            (
                "all-zero signature",
                Attestation {
                    signature: "0".repeat(128),
                    ..valid
                },
            ),
        ];

        for (label, bad) in bad_cases {
            assert!(
                matches!(
                    Attestation::from_json(&bad.to_json()),
                    Err(AttestError::Malformed(_))
                ),
                "{label} must be refused by from_json"
            );
            assert!(
                matches!(
                    verify_bytes(b"payload", &bad, &trusted),
                    Err(AttestError::Malformed(_))
                ),
                "{label} must be refused by verify_bytes"
            );
        }
    }

    #[test]
    fn key_hex_parsers_fail_closed_on_uppercase_and_all_zero() {
        let valid_seed = "ab".repeat(32);
        let key = SigningKey::from_seed_hex(&valid_seed).expect("valid lowercase seed hex");
        let valid_vk = key.verifying_key().to_hex();

        assert!(matches!(
            SigningKey::from_seed_hex(&with_uppercase_hex(&valid_seed)),
            Err(AttestError::Malformed(_))
        ));
        assert!(matches!(
            SigningKey::from_seed_hex(&"0".repeat(64)),
            Err(AttestError::Malformed(_))
        ));

        assert!(matches!(
            VerifyingKey::from_hex(&with_uppercase_hex(&valid_vk)),
            Err(AttestError::Malformed(_))
        ));
        assert!(matches!(
            VerifyingKey::from_hex(&"0".repeat(64)),
            Err(AttestError::Malformed(_))
        ));
    }
}
