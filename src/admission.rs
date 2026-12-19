//! Admission courts.

/// Capacity admission: live `mu_court_per_min` and key cooldown lease gate
/// applied before actuation. No defaults: every input is explicit and a
/// missing or non-finite signal is a typed refusal.
pub mod capacity_court {
    /// Live capacity signal for one key.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct CapacitySignal {
        /// Live court service rate per minute; must be finite and > 0.
        pub mu_court_per_min: f64,
        /// Key cooldown lease expiry (ms); admission requires `now_ms >= this`.
        pub cooldown_until_ms: u64,
        /// Effective admitted width; must be >= 1.
        pub w_eff: u32,
    }

    /// Typed refusal.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CapacityRefusal {
        /// No live signal was supplied.
        SignalAbsent,
        /// `mu_court_per_min` is non-finite or <= 0.
        InvalidMu,
        /// `w_eff` is 0.
        ZeroWidthLimit,
        /// Cooldown lease still active.
        CooldownActive {
            /// Milliseconds until the lease expires.
            remaining_ms: u64,
        },
        /// Requested width exceeds `w_eff`.
        WidthExceeded {
            /// Requested width.
            width: u32,
            /// Effective limit.
            w_eff: u32,
        },
    }

    /// Admit `width` at `now_ms` only if the lease has expired and `width <= w_eff`.
    pub fn admit(
        now_ms: u64,
        width: u32,
        signal: Option<&CapacitySignal>,
    ) -> Result<u32, CapacityRefusal> {
        let s = signal.ok_or(CapacityRefusal::SignalAbsent)?;
        if !s.mu_court_per_min.is_finite() || s.mu_court_per_min <= 0.0 {
            return Err(CapacityRefusal::InvalidMu);
        }
        if s.w_eff == 0 {
            return Err(CapacityRefusal::ZeroWidthLimit);
        }
        if width == 0 {
            return Err(CapacityRefusal::ZeroWidthLimit);
        }
        if now_ms < s.cooldown_until_ms {
            return Err(CapacityRefusal::CooldownActive {
                remaining_ms: s.cooldown_until_ms - now_ms,
            });
        }
        if width > s.w_eff {
            return Err(CapacityRefusal::WidthExceeded {
                width,
                w_eff: s.w_eff,
            });
        }
        Ok(width)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn sig() -> CapacitySignal {
            CapacitySignal {
                mu_court_per_min: 12.5,
                cooldown_until_ms: 1_000,
                w_eff: 4,
            }
        }

        #[test]
        fn admits_at_boundary() {
            assert_eq!(admit(1_000, 4, Some(&sig())), Ok(4));
        }

        #[test]
        fn refuses_inside_cooldown() {
            assert_eq!(
                admit(999, 1, Some(&sig())),
                Err(CapacityRefusal::CooldownActive { remaining_ms: 1 })
            );
        }

        #[test]
        fn refuses_over_width() {
            assert_eq!(
                admit(2_000, 5, Some(&sig())),
                Err(CapacityRefusal::WidthExceeded { width: 5, w_eff: 4 })
            );
        }

        #[test]
        fn invalid_mu_outranks_cooldown_and_width() {
            for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
                let s = CapacitySignal {
                    mu_court_per_min: bad,
                    cooldown_until_ms: 1_000,
                    w_eff: 4,
                };
                assert_eq!(admit(0, 99, Some(&s)), Err(CapacityRefusal::InvalidMu));
            }
            let zero_w = CapacitySignal {
                mu_court_per_min: f64::NAN,
                w_eff: 0,
                ..sig()
            };
            assert_eq!(admit(0, 1, Some(&zero_w)), Err(CapacityRefusal::InvalidMu));
        }

        #[test]
        fn refuses_absent_and_invalid() {
            assert_eq!(admit(2_000, 1, None), Err(CapacityRefusal::SignalAbsent));
            for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
                let s = CapacitySignal {
                    mu_court_per_min: bad,
                    ..sig()
                };
                assert_eq!(admit(2_000, 1, Some(&s)), Err(CapacityRefusal::InvalidMu));
            }
            let s = CapacitySignal { w_eff: 0, ..sig() };
            assert_eq!(
                admit(2_000, 1, Some(&s)),
                Err(CapacityRefusal::ZeroWidthLimit)
            );
        }

        #[test]
        fn refuses_zero_width() {
            assert_eq!(
                admit(2_000, 0, Some(&sig())),
                Err(CapacityRefusal::ZeroWidthLimit)
            );
        }
    }
}
