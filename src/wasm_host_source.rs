//! Host clock and entropy for SPARQL evaluation, installed once per process.
//!
//! `purrdf_sparql_eval` reads the wall clock (`NOW()`, wall deadlines) and an entropy
//! seed (`RAND()`, `UUID()`) through [`HostSource`]. A `wasm32` build has no operating
//! system for the evaluator to read, so it refuses those inputs until a source is
//! installed. [`WasiHostSource`] is that source. It reads `std` on every target: on
//! `wasm32-wasip1` the standard library itself lowers `SystemTime::now` and
//! `RandomState` to WASI `clock_time_get` and `random_get`, so this crate needs no
//! `unsafe` and stays under `#![forbid(unsafe_code)]`.
//!
//! A failed entropy read is a trap. A pre-epoch clock is reported as a negative
//! unix_millis (true offset); no value is substituted for a missing one.

use purrdf::sparql::host_source::{self, HostSource, HostSourceInstalled};

/// The host source: `std` clock and entropy (WASI-backed on `wasm32-wasip1`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WasiHostSource;

static SOURCE: WasiHostSource = WasiHostSource;

/// Install [`WasiHostSource`] as the evaluator's host source.
///
/// # Errors
///
/// [`HostSourceInstalled`] when a source is already installed; that source is kept.
pub fn install() -> Result<(), HostSourceInstalled> {
    host_source::install(&SOURCE)
}

/// Install [`WasiHostSource`] unless a source is already present. Returns true when
/// the installed source is in place afterwards.
pub fn ensure_installed() -> bool {
    let _ = install();
    host_source::installed().is_some()
}

mod raw {
    use std::hash::{BuildHasher, Hasher};

    /// Signed nanoseconds since the Unix epoch. A clock before the epoch yields a
    /// negative value (the true offset from `SystemTimeError::duration`), not a trap.
    pub fn realtime_nanos() -> i128 {
        signed_nanos(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
    }

    pub fn signed_nanos(r: Result<std::time::Duration, std::time::SystemTimeError>) -> i128 {
        match r {
            Ok(d) => d.as_nanos() as i128,
            Err(before) => -(before.duration().as_nanos() as i128),
        }
    }

    /// `RandomState` is seeded from the OS per instance.
    pub fn random_u64() -> u64 {
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    }
}

impl HostSource for WasiHostSource {
    fn unix_millis(&self) -> f64 {
        raw::realtime_nanos() as f64 / 1_000_000.0
    }

    fn entropy_seed(&self) -> u64 {
        raw::random_u64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_is_after_2024_and_non_decreasing_in_order() {
        let a = WasiHostSource.unix_millis();
        let b = WasiHostSource.unix_millis();
        // 2024-01-01T00:00:00Z in ms.
        assert!(a > 1_704_067_200_000.0, "clock too early: {a}");
        assert!(b >= a, "clock went backwards: {a} -> {b}");
    }

    #[test]
    fn pre_epoch_clock_is_negative_not_a_trap() {
        use std::time::{Duration, UNIX_EPOCH};
        let err = UNIX_EPOCH
            .duration_since(UNIX_EPOCH + Duration::from_secs(5))
            .expect_err("epoch is before epoch+5s");
        assert_eq!(raw::signed_nanos(Err(err)), -5_000_000_000);
        assert_eq!(raw::signed_nanos(Ok(Duration::from_secs(2))), 2_000_000_000);
    }

    #[test]
    fn entropy_seeds_differ_across_draws() {
        let seeds: Vec<u64> = (0..8).map(|_| WasiHostSource.entropy_seed()).collect();
        let first = seeds[0];
        assert!(
            seeds.iter().any(|s| *s != first),
            "8 draws returned one value: {first}"
        );
    }

    #[test]
    fn install_makes_the_source_the_one_the_evaluator_reads() {
        assert!(ensure_installed());
        let installed = host_source::installed().expect("source installed");
        assert!(installed.unix_millis() > 1_704_067_200_000.0);
        // Second install is refused, first source kept.
        assert!(install().is_err());
        assert!(host_source::installed().is_some());
    }
}
