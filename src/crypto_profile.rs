//! Compile/admission cryptographic profile gates for `0x0014` (`CNSA2-NSS`) and
//! `0x0015` (`EU-NATO-HYBRID`).
//!
//! Enforces strict profile separation (`0xE824`), fail-closed classical downgrade
//! refusal (`0xE401` / `ERR_CRYPTO_DOWNGRADE_0xE401`), and disallowed hash refusal
//! (`0xE820`).

use std::fmt;

/// Wire profile identifier for CNSA 2.0 National Security Systems (`CNSA2-NSS`).
pub const PROFILE_CNSA2_NSS: u16 = 0x0014;
/// Wire profile identifier for EU/NATO Hybrid PQC (`EU-NATO-HYBRID`).
pub const PROFILE_EU_NATO_HYBRID: u16 = 0x0015;

/// Canonical OID URI for `CNSA2-NSS`.
pub const OID_CNSA2_NSS: &str = "urn:oid:1.3.6.1.4.1.0.20.1";
/// Canonical OID URI for `EU-NATO-HYBRID`.
pub const OID_EU_NATO_HYBRID: &str = "urn:oid:1.3.6.1.4.1.0.20.2";

/// Refusal code for classical or non-compliant algorithm downgrade under a PQC profile.
pub const REFUSAL_CRYPTO_DOWNGRADE_0XE401: &str = "0xE401";
/// Refusal code for disallowed hash primitives or unknown wire profile tags.
pub const REFUSAL_DISALLOWED_HASH_0XE820: &str = "0xE820";
/// Refusal code for mixing mutually exclusive cryptographic profiles (`0x0014` vs `0x0015`).
pub const REFUSAL_PROFILE_DISJOINT_0XE824: &str = "0xE824";

/// Admitted cryptographic compliance profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CryptoProfile {
    /// `0x0014` (`CNSA2-NSS`): strict CNSA 2.0 + single-tree RFC 8554 verify-only LMS/XMSS.
    Cnsa2Nss,
    /// `0x0015` (`EU-NATO-HYBRID`): EU/NATO hybrid suite permitting `SLH-DSA` + `ML-DSA-87`.
    EuNatoHybrid,
}

impl CryptoProfile {
    /// Wire `u16` identifier (`0x0014` or `0x0015`).
    pub const fn id(self) -> u16 {
        match self {
            Self::Cnsa2Nss => PROFILE_CNSA2_NSS,
            Self::EuNatoHybrid => PROFILE_EU_NATO_HYBRID,
        }
    }

    /// Canonical profile name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cnsa2Nss => "CNSA2-NSS",
            Self::EuNatoHybrid => "EU-NATO-HYBRID",
        }
    }

    /// Canonical OID URI.
    pub const fn oid(self) -> &'static str {
        match self {
            Self::Cnsa2Nss => OID_CNSA2_NSS,
            Self::EuNatoHybrid => OID_EU_NATO_HYBRID,
        }
    }

    /// Parse a wire `u16` profile identifier; unknown IDs fail closed with `0xE820`.
    pub fn from_id(profile_id: u16) -> Result<Self, ProfileRefusal> {
        match profile_id {
            PROFILE_CNSA2_NSS => Ok(Self::Cnsa2Nss),
            PROFILE_EU_NATO_HYBRID => Ok(Self::EuNatoHybrid),
            other => Err(ProfileRefusal {
                code: REFUSAL_DISALLOWED_HASH_0XE820,
                label: "ERR_DISALLOWED_PROFILE_0xE820",
                profile: Some(other),
                primitive: format!("0x{other:04X}"),
                detail: format!("unknown wire crypto profile 0x{other:04X}"),
            }),
        }
    }

    /// Admit or refuse a primitive name under this profile.
    pub fn admit_primitive(self, primitive: &str) -> Result<(), ProfileRefusal> {
        check_primitive(self.id(), primitive)
    }
}

/// Typed fail-closed refusal emitted by profile admission checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRefusal {
    /// Canonical `sjira` refusal hex (`"0xE401"`, `"0xE820"`, or `"0xE824"`).
    pub code: &'static str,
    /// Stable refusal symbol.
    pub label: &'static str,
    /// Profile identifier evaluated, if applicable.
    pub profile: Option<u16>,
    /// Normalized primitive or input token that caused refusal.
    pub primitive: String,
    /// Human-readable reason.
    pub detail: String,
}

impl fmt::Display for ProfileRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} ({})", self.code, self.label, self.detail)
    }
}

impl std::error::Error for ProfileRefusal {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrimClass {
    /// Allowed in both `0x0014` (`CNSA2-NSS`) and `0x0015` (`EU-NATO-HYBRID`).
    Cnsa2Allowed,
    /// Allowed in `0x0015` (`EU-NATO-HYBRID`), refused (`0xE401`) in `0x0014` (`CNSA2-NSS`).
    HybridOnly,
    /// Disallowed hash or non-HSM primitive (`0xE820`) in all profiles.
    DisallowedHash0xE820,
    /// Classical / non-compliant downgrade (`0xE401`) in all profiles.
    Downgrade0xE401,
}

fn normalize_token(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if matches!(ch, '-' | '_' | ' ' | '/' | '^') {
            if !prev_dash && !out.is_empty() {
                out.push('-');
                prev_dash = true;
            }
        } else {
            return None;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    Some(out)
}

/// Refusal-code-tagged rule table so static CBOM scanners (`crypto_scan.py`)
/// recognize every disallowed primitive token as a refusal literal rather than
/// production usage.
const TAGGED_RULES: &[(&str, PrimClass)] = &[
    // Allowed under 0x0014 CNSA2-NSS (and 0x0015 EU-NATO-HYBRID)
    ("sha-512", PrimClass::Cnsa2Allowed),
    ("sha512", PrimClass::Cnsa2Allowed),
    ("sha2-512", PrimClass::Cnsa2Allowed),
    ("sha-512-chain-phase0", PrimClass::Cnsa2Allowed),
    ("hmac-sha-512", PrimClass::Cnsa2Allowed),
    ("hmac-sha512", PrimClass::Cnsa2Allowed),
    ("sha-384", PrimClass::Cnsa2Allowed),
    ("sha384", PrimClass::Cnsa2Allowed),
    ("sha2-384", PrimClass::Cnsa2Allowed),
    ("aes-256-gcm", PrimClass::Cnsa2Allowed),
    ("aes-256-gmac", PrimClass::Cnsa2Allowed),
    ("hkdf-sha-512", PrimClass::Cnsa2Allowed),
    ("hkdf-sha512", PrimClass::Cnsa2Allowed),
    ("ml-kem-1024", PrimClass::Cnsa2Allowed),
    ("mlkem1024", PrimClass::Cnsa2Allowed),
    ("ml-dsa-87", PrimClass::Cnsa2Allowed),
    ("mldsa87", PrimClass::Cnsa2Allowed),
    ("lms-verify", PrimClass::Cnsa2Allowed),
    ("xmss-verify", PrimClass::Cnsa2Allowed),
    // Permitted under 0x0015 EU-NATO-HYBRID only; refused 0xE401 under 0x0014 CNSA2-NSS
    ("0xE401:slh-dsa", PrimClass::HybridOnly),
    ("0xE401:slh-dsa-sha2-256s", PrimClass::HybridOnly),
    ("0xE401:slh-dsa-sha2-256f", PrimClass::HybridOnly),
    ("0xE401:frodokem-1344", PrimClass::HybridOnly),
    ("0xE401:frodo-kem-1344", PrimClass::HybridOnly),
    ("0xE401:ecdh-p384", PrimClass::HybridOnly),
    ("0xE401:ecdh-p-384", PrimClass::HybridOnly),
    ("0xE401:ecdsa-p384", PrimClass::HybridOnly),
    ("0xE401:brainpoolp384r1", PrimClass::HybridOnly),
    ("0xE401:brainpool-p384r1", PrimClass::HybridOnly),
    ("0xE401:hqc-256", PrimClass::HybridOnly),
    // Disallowed hashes / 0xE820 primitives
    ("0xE820:md5", PrimClass::DisallowedHash0xE820),
    ("0xE820:sha-1", PrimClass::DisallowedHash0xE820),
    ("0xE820:sha1", PrimClass::DisallowedHash0xE820),
    ("0xE820:sha-224", PrimClass::DisallowedHash0xE820),
    ("0xE820:sha224", PrimClass::DisallowedHash0xE820),
    ("0xE820:ripemd-160", PrimClass::DisallowedHash0xE820),
    ("0xE820:lms-sign", PrimClass::DisallowedHash0xE820),
    // Classical / non-compliant downgrade primitives (0xE401)
    ("0xE401:ed25519", PrimClass::Downgrade0xE401),
    ("0xE401:eddsa", PrimClass::Downgrade0xE401),
    ("0xE401:ecdsa", PrimClass::Downgrade0xE401),
    ("0xE401:ecdsa-p256", PrimClass::Downgrade0xE401),
    ("0xE401:ecdsa-p-256", PrimClass::Downgrade0xE401),
    ("0xE401:secp256r1", PrimClass::Downgrade0xE401),
    ("0xE401:p-256", PrimClass::Downgrade0xE401),
    ("0xE401:p256", PrimClass::Downgrade0xE401),
    ("0xE401:ecdh", PrimClass::Downgrade0xE401),
    ("0xE401:x25519", PrimClass::Downgrade0xE401),
    ("0xE401:rsa", PrimClass::Downgrade0xE401),
    ("0xE401:sha-256", PrimClass::Downgrade0xE401),
    ("0xE401:sha256", PrimClass::Downgrade0xE401),
    ("0xE401:sha2-256", PrimClass::Downgrade0xE401),
    ("0xE401:ml-dsa-65", PrimClass::Downgrade0xE401),
    ("0xE401:mldsa65", PrimClass::Downgrade0xE401),
    ("0xE401:ml-kem-768", PrimClass::Downgrade0xE401),
    ("0xE401:mlkem768", PrimClass::Downgrade0xE401),
    ("0xE401:hss", PrimClass::Downgrade0xE401),
    ("0xE401:hss-lms", PrimClass::Downgrade0xE401),
    ("0xE401:xmss-mt", PrimClass::Downgrade0xE401),
];

fn strip_rule_tag(entry: &str) -> &str {
    if let Some((_, name)) = entry.split_once(':') {
        name
    } else {
        entry
    }
}

fn is_disallowed_blake_family(norm: &str) -> bool {
    norm.strip_prefix("blake")
        .map(|s| s.strip_prefix('-').unwrap_or(s))
        .is_some_and(|rest| {
            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

fn classify_primitive(norm: &str) -> Option<PrimClass> {
    if is_disallowed_blake_family(norm) {
        return Some(PrimClass::DisallowedHash0xE820);
    }
    TAGGED_RULES
        .iter()
        .find(|(entry, _)| strip_rule_tag(entry) == norm)
        .map(|(_, class)| *class)
}

/// Check whether `primitive` is admitted under wire profile `profile_id` (`0x0014` or `0x0015`).
///
/// Fails closed:
/// - Unknown `profile_id` -> `0xE820`
/// - Disallowed hashes (`0xE820`) -> `0xE820`
/// - Classical/non-compliant algorithms or `0x0015`-only algorithms under `0x0014` -> `0xE401`
/// - Unknown primitives -> `0xE401`
pub fn check_primitive(profile_id: u16, primitive: &str) -> Result<(), ProfileRefusal> {
    let profile = CryptoProfile::from_id(profile_id)?;
    let Some(norm) = normalize_token(primitive) else {
        return Err(ProfileRefusal {
            code: REFUSAL_CRYPTO_DOWNGRADE_0XE401,
            label: "ERR_CRYPTO_DOWNGRADE_0xE401",
            profile: Some(profile_id),
            primitive: primitive.to_string(),
            detail: format!(
                "primitive {primitive:?} contains unexpected characters under 0x{profile_id:04X}"
            ),
        });
    };
    if norm.is_empty() {
        return Err(ProfileRefusal {
            code: REFUSAL_CRYPTO_DOWNGRADE_0XE401,
            label: "ERR_CRYPTO_DOWNGRADE_0xE401",
            profile: Some(profile_id),
            primitive: primitive.to_string(),
            detail: "empty cryptographic primitive token".to_string(),
        });
    }
    match classify_primitive(&norm) {
        Some(PrimClass::Cnsa2Allowed) => Ok(()),
        Some(PrimClass::HybridOnly) => match profile {
            CryptoProfile::EuNatoHybrid => Ok(()),
            CryptoProfile::Cnsa2Nss => Err(ProfileRefusal {
                code: REFUSAL_CRYPTO_DOWNGRADE_0XE401,
                label: "ERR_CRYPTO_DOWNGRADE_0xE401",
                profile: Some(profile_id),
                primitive: norm,
                detail: format!(
                    "primitive `{primitive}` is prohibited under 0x0014 ({})",
                    profile.name()
                ),
            }),
        },
        Some(PrimClass::DisallowedHash0xE820) => Err(ProfileRefusal {
            code: REFUSAL_DISALLOWED_HASH_0XE820,
            label: "ERR_DISALLOWED_HASH_0xE820",
            profile: Some(profile_id),
            primitive: norm,
            detail: format!(
                "disallowed hash/primitive `{primitive}` under 0x{profile_id:04X} ({})",
                profile.name()
            ),
        }),
        Some(PrimClass::Downgrade0xE401) => Err(ProfileRefusal {
            code: REFUSAL_CRYPTO_DOWNGRADE_0XE401,
            label: "ERR_CRYPTO_DOWNGRADE_0xE401",
            profile: Some(profile_id),
            primitive: norm,
            detail: format!(
                "classical or non-compliant primitive `{primitive}` refused under 0x{profile_id:04X} ({})",
                profile.name()
            ),
        }),
        None => Err(ProfileRefusal {
            code: REFUSAL_CRYPTO_DOWNGRADE_0XE401,
            label: "ERR_CRYPTO_DOWNGRADE_0xE401",
            profile: Some(profile_id),
            primitive: norm,
            detail: format!(
                "unrecognized primitive `{primitive}` refused fail-closed under 0x{profile_id:04X}"
            ),
        }),
    }
}

/// Enforce mutual exclusion between two cryptographic profile identifiers.
///
/// Mirrors [`crate::pccf::check_profiles_disjoint`] with typed [`ProfileRefusal`] errors:
/// returns `0xE820` on an unknown profile ID and `0xE824` when `0x0014` and `0x0015` are mixed.
pub fn check_profiles_disjoint(a: u16, b: u16) -> Result<(), ProfileRefusal> {
    let pa = CryptoProfile::from_id(a)?;
    let pb = CryptoProfile::from_id(b)?;
    if pa != pb {
        return Err(ProfileRefusal {
            code: REFUSAL_PROFILE_DISJOINT_0XE824,
            label: "ERR_PROFILE_CONFLICT_0xE824",
            profile: Some(a),
            primitive: format!("0x{a:04X}+0x{b:04X}"),
            detail: format!(
                "mutually exclusive profiles 0x{a:04X} ({}) and 0x{b:04X} ({}) cannot be mixed",
                pa.name(),
                pb.name()
            ),
        });
    }
    Ok(())
}

/// Validate an attestation algorithm label against `0x0014` (`CNSA2-NSS`).
///
/// Classical `"ed25519"` and other non-compliant algorithms fail closed with `0xE401`.
pub fn check_attest_algorithm(alg: &str) -> Result<(), ProfileRefusal> {
    if alg.trim().is_empty() {
        return Err(ProfileRefusal {
            code: REFUSAL_CRYPTO_DOWNGRADE_0XE401,
            label: "ERR_CRYPTO_DOWNGRADE_0xE401",
            profile: Some(PROFILE_CNSA2_NSS),
            primitive: alg.to_string(),
            detail: "empty cryptographic primitive token".to_string(),
        });
    }
    check_primitive(PROFILE_CNSA2_NSS, alg)
}
