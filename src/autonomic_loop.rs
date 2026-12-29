//! Deterministic `LOOP-0xAUTO` v26.12.19 autonomic finite state machine.
//!
//! Enforces a fail-closed lifecycle over eight states with a hard WIP ceiling
//! of `1`, monotonic `(epoch, seq)` progression, bounded `Verify -> Mutate`
//! replanning, full 64-byte SHA-512 receipt chaining, and constant-time
//! digest verification via [`crate::canon`].

use std::fmt;

use crate::canon::{ct_eq_bytes, sha512_bytes};

/// Domain separation prefix included in every [`LoopReceipt`] digest.
const DIGEST_DOMAIN: &[u8] = b"LOOP-0xAUTO\0v26.12.19\0";

/// States of the `LOOP-0xAUTO` v26.12.19 finite state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoopState {
    /// Observe environment and pending work signals.
    Sense,
    /// Ingest normalized inputs into the working boundary.
    Ingest,
    /// Validate inputs and candidate constraints.
    Validate,
    /// Apply bounded state mutation under `WIP_CEILING`.
    Mutate,
    /// Verify invariants and receipts before commit.
    Verify,
    /// Commit verified state and advance `last_committed_digest`.
    Commit,
    /// Roll back pending state and prepare to restore `last_committed_digest`.
    Rollback,
    /// Refuse invalid transition, payload, or constraint violation.
    Refused,
}

impl LoopState {
    /// Return the canonical static label for this state.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sense => "sense",
            Self::Ingest => "ingest",
            Self::Validate => "validate",
            Self::Mutate => "mutate",
            Self::Verify => "verify",
            Self::Commit => "commit",
            Self::Rollback => "rollback",
            Self::Refused => "refused",
        }
    }
}

impl fmt::Display for LoopState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Errors returned by [`LoopEngine::step`] and [`verify_chain`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopError {
    /// Attempted transition is not permitted by the FSM transition table.
    IllegalTransition {
        /// Current state before the rejected transition.
        from: LoopState,
        /// Target state requested.
        to: LoopState,
    },
    /// `(epoch, seq)` did not strictly advance over the previous receipt.
    EpochRegression,
    /// Active WIP exceeded [`LoopEngine::WIP_CEILING`].
    WipCeilingExceeded {
        /// Reported active WIP count.
        active: usize,
    },
    /// `Verify -> Mutate` replan depth exceeded the configured maximum.
    ReplanDepthExceeded {
        /// Candidate replan depth that would have been entered.
        depth: u32,
        /// Configured maximum allowed replan depth.
        max: u32,
    },
    /// Receipt digest did not match the recomputed payload digest.
    DigestMismatch,
    /// Receipt chain linkage failed verification.
    ChainBroken,
}

impl fmt::Display for LoopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IllegalTransition { from, to } => {
                write!(f, "illegal loop transition: {from} -> {to}")
            }
            Self::EpochRegression => f.write_str("epoch/seq regression in loop receipt"),
            Self::WipCeilingExceeded { active } => {
                write!(
                    f,
                    "WIP ceiling exceeded: active={active}, max={}",
                    LoopEngine::WIP_CEILING
                )
            }
            Self::ReplanDepthExceeded { depth, max } => {
                write!(f, "replan depth exceeded: depth={depth}, max={max}")
            }
            Self::DigestMismatch => f.write_str("loop receipt digest mismatch"),
            Self::ChainBroken => f.write_str("loop receipt chain broken"),
        }
    }
}

impl std::error::Error for LoopError {}

/// Immutable, hash-chained receipt emitted for each accepted FSM transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopReceipt {
    /// Monotonic epoch number.
    pub epoch: u64,
    /// Monotonic sequence number within or across epochs.
    pub seq: u64,
    /// Destination state entered by this receipt.
    pub state: LoopState,
    /// Previous anchor digest (`prev.state_digest`, or `last_committed_digest` on `Rollback -> Sense`).
    pub prev_digest: [u8; 64],
    /// Full 64-byte SHA-512 digest binding receipt metadata and payload.
    pub state_digest: [u8; 64],
    /// Current replan depth at the time this receipt was issued.
    pub replan_depth: u32,
    /// Active WIP count recorded for this transition.
    pub wip_active: usize,
}

impl LoopReceipt {
    /// Compute the deterministic 64-byte SHA-512 digest over this
    /// receipt's metadata (excluding `state_digest`) and `payload`.
    pub fn compute_digest(&self, payload: &[u8]) -> [u8; 64] {
        let state_bytes = self.state.as_str().as_bytes();
        let mut buf = Vec::with_capacity(
            DIGEST_DOMAIN.len() + 8 + 8 + state_bytes.len() + 1 + 64 + 4 + 8 + 8 + payload.len(),
        );
        buf.extend_from_slice(DIGEST_DOMAIN);
        buf.extend_from_slice(&self.epoch.to_le_bytes());
        buf.extend_from_slice(&self.seq.to_le_bytes());
        buf.extend_from_slice(state_bytes);
        buf.push(0);
        buf.extend_from_slice(&self.prev_digest);
        buf.extend_from_slice(&self.replan_depth.to_le_bytes());
        buf.extend_from_slice(&(self.wip_active as u64).to_le_bytes());
        buf.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        buf.extend_from_slice(payload);
        sha512_bytes(&buf)
    }

    /// Verify `self.state_digest` is non-zero and matches `payload` in constant time.
    pub fn verify_digest(&self, payload: &[u8]) -> bool {
        if ct_eq_bytes(&self.state_digest, &[0u8; 64]) {
            return false;
        }
        let expected = self.compute_digest(payload);
        if ct_eq_bytes(&self.state_digest, &expected) {
            true
        } else {
            false
        }
    }
}

/// Fail-closed `LOOP-0xAUTO` finite state machine engine.
#[derive(Debug, Clone)]
pub struct LoopEngine {
    max_replan_depth: u32,
    state: LoopState,
    last_committed_digest: [u8; 64],
    epoch: u64,
    seq: u64,
    replan_depth: u32,
    wip_active: usize,
    history: Vec<LoopReceipt>,
}

impl LoopEngine {
    /// Hard upper bound on concurrent active work items.
    pub const WIP_CEILING: usize = 1;

    /// Construct a new engine starting in [`LoopState::Sense`] with zeroed digest anchor.
    pub fn new(max_replan_depth: u32) -> Self {
        Self {
            max_replan_depth,
            state: LoopState::Sense,
            last_committed_digest: [0u8; 64],
            epoch: 0,
            seq: 0,
            replan_depth: 0,
            wip_active: 0,
            history: Vec::new(),
        }
    }

    /// Configured maximum `Verify -> Mutate` replan depth.
    pub fn max_replan_depth(&self) -> u32 {
        self.max_replan_depth
    }

    /// Current state of the engine.
    pub fn state(&self) -> LoopState {
        self.state
    }

    /// Digest of the most recent [`LoopState::Commit`] receipt (or zero before first commit).
    pub fn last_committed_digest(&self) -> [u8; 64] {
        self.last_committed_digest
    }

    /// Most recently accepted epoch number.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Most recently accepted sequence number.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// Current `Verify -> Mutate` replan depth.
    pub fn replan_depth(&self) -> u32 {
        self.replan_depth
    }

    /// Active WIP count recorded on the most recent accepted step.
    pub fn wip_active(&self) -> usize {
        self.wip_active
    }

    /// Append-only history of accepted receipts.
    pub fn history(&self) -> &[LoopReceipt] {
        &self.history
    }

    /// Advance the FSM to `next`, returning the newly chained [`LoopReceipt`].
    pub fn step(
        &mut self,
        next: LoopState,
        epoch: u64,
        seq: u64,
        wip_active: usize,
        payload: &[u8],
    ) -> Result<LoopReceipt, LoopError> {
        if wip_active > Self::WIP_CEILING {
            return Err(LoopError::WipCeilingExceeded { active: wip_active });
        }
        if !is_valid_transition(self.state, next) {
            return Err(LoopError::IllegalTransition {
                from: self.state,
                to: next,
            });
        }
        if !self.history.is_empty()
            && (epoch < self.epoch || (epoch == self.epoch && seq <= self.seq))
        {
            return Err(LoopError::EpochRegression);
        }

        let next_replan_depth = if self.state == LoopState::Verify && next == LoopState::Mutate {
            let depth = self.replan_depth.saturating_add(1);
            if depth > self.max_replan_depth {
                return Err(LoopError::ReplanDepthExceeded {
                    depth,
                    max: self.max_replan_depth,
                });
            }
            depth
        } else if next == LoopState::Sense {
            0
        } else {
            self.replan_depth
        };

        let prev_digest = if self.state == LoopState::Rollback && next == LoopState::Sense {
            self.last_committed_digest
        } else if let Some(last) = self.history.last() {
            last.state_digest
        } else {
            [0u8; 64]
        };

        let mut receipt = LoopReceipt {
            epoch,
            seq,
            state: next,
            prev_digest,
            state_digest: [0u8; 64],
            replan_depth: next_replan_depth,
            wip_active,
        };
        receipt.state_digest = receipt.compute_digest(payload);

        self.state = next;
        self.epoch = epoch;
        self.seq = seq;
        self.replan_depth = next_replan_depth;
        self.wip_active = wip_active;
        if next == LoopState::Commit {
            self.last_committed_digest = receipt.state_digest;
        }
        self.history.push(receipt.clone());

        Ok(receipt)
    }
}

/// Check whether `from -> to` is permitted by the `LOOP-0xAUTO` transition table.
fn is_valid_transition(from: LoopState, to: LoopState) -> bool {
    matches!(
        (from, to),
        (LoopState::Sense, LoopState::Ingest | LoopState::Refused)
            | (
                LoopState::Ingest,
                LoopState::Validate | LoopState::Rollback | LoopState::Refused
            )
            | (
                LoopState::Validate,
                LoopState::Mutate | LoopState::Rollback | LoopState::Refused
            )
            | (
                LoopState::Mutate,
                LoopState::Verify | LoopState::Rollback | LoopState::Refused
            )
            | (
                LoopState::Verify,
                LoopState::Commit | LoopState::Rollback | LoopState::Mutate | LoopState::Refused
            )
            | (
                LoopState::Commit | LoopState::Rollback | LoopState::Refused,
                LoopState::Sense
            )
    )
}

/// Verify structural integrity of a [`LoopReceipt`] chain:
/// WIP ceiling, genesis anchor (`prev_digest == [0u8; 64]`), non-zero `state_digest`,
/// legal state transitions, strict `(epoch, seq)` monotonicity,
/// and hash linkage (including `last_committed_digest` restoration on `Rollback -> Sense`).
pub fn verify_chain(receipts: &[LoopReceipt]) -> Result<(), LoopError> {
    let Some(first) = receipts.first() else {
        return Ok(());
    };
    if first.wip_active > LoopEngine::WIP_CEILING {
        return Err(LoopError::WipCeilingExceeded {
            active: first.wip_active,
        });
    }
    if !ct_eq_bytes(&first.prev_digest, &[0u8; 64])
        || ct_eq_bytes(&first.state_digest, &[0u8; 64])
    {
        return Err(LoopError::ChainBroken);
    }

    let mut last_committed_digest = if first.state == LoopState::Commit {
        first.state_digest
    } else {
        [0u8; 64]
    };

    for pair in receipts.windows(2) {
        let prev = &pair[0];
        let curr = &pair[1];

        if curr.wip_active > LoopEngine::WIP_CEILING {
            return Err(LoopError::WipCeilingExceeded {
                active: curr.wip_active,
            });
        }
        if !is_valid_transition(prev.state, curr.state) {
            return Err(LoopError::IllegalTransition {
                from: prev.state,
                to: curr.state,
            });
        }
        if curr.epoch < prev.epoch || (curr.epoch == prev.epoch && curr.seq <= prev.seq) {
            return Err(LoopError::EpochRegression);
        }

        let expected_prev = if prev.state == LoopState::Rollback && curr.state == LoopState::Sense {
            last_committed_digest
        } else {
            prev.state_digest
        };
        if !ct_eq_bytes(&curr.prev_digest, &expected_prev)
            || ct_eq_bytes(&curr.state_digest, &[0u8; 64])
        {
            return Err(LoopError::ChainBroken);
        }

        if curr.state == LoopState::Commit {
            last_committed_digest = curr.state_digest;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_happy_cycle_and_chain_verify() {
        let mut engine = LoopEngine::new(2);
        let r1 = engine.step(LoopState::Ingest, 1, 1, 1, b"ingest").unwrap();
        assert!(r1.verify_digest(b"ingest"));
        assert!(!r1.verify_digest(b"tampered"));

        let r2 = engine
            .step(LoopState::Validate, 1, 2, 1, b"validate")
            .unwrap();
        let r3 = engine.step(LoopState::Mutate, 1, 3, 1, b"mutate").unwrap();
        let r4 = engine.step(LoopState::Verify, 1, 4, 1, b"verify").unwrap();
        let r5 = engine.step(LoopState::Commit, 1, 5, 1, b"commit").unwrap();
        assert_eq!(engine.last_committed_digest(), r5.state_digest);

        let r6 = engine.step(LoopState::Sense, 1, 6, 0, b"sense").unwrap();
        assert_eq!(r6.replan_depth, 0);
        assert_eq!(r6.prev_digest, r5.state_digest);
        assert_eq!(r2.prev_digest, r1.state_digest);
        assert_eq!(r3.prev_digest, r2.state_digest);
        assert_eq!(r4.prev_digest, r3.state_digest);
        assert_eq!(r5.prev_digest, r4.state_digest);

        assert_eq!(verify_chain(engine.history()), Ok(()));
    }

    #[test]
    fn verify_to_mutate_replan_limit_enforced() {
        let mut engine = LoopEngine::new(2);
        engine.step(LoopState::Ingest, 1, 1, 1, b"in").unwrap();
        engine.step(LoopState::Validate, 1, 2, 1, b"val").unwrap();
        engine.step(LoopState::Mutate, 1, 3, 1, b"m0").unwrap();
        engine.step(LoopState::Verify, 1, 4, 1, b"v0").unwrap();

        let rp1 = engine.step(LoopState::Mutate, 1, 5, 1, b"m1").unwrap();
        assert_eq!(rp1.replan_depth, 1);
        engine.step(LoopState::Verify, 1, 6, 1, b"v1").unwrap();

        let rp2 = engine.step(LoopState::Mutate, 1, 7, 1, b"m2").unwrap();
        assert_eq!(rp2.replan_depth, 2);
        engine.step(LoopState::Verify, 1, 8, 1, b"v2").unwrap();

        let err = engine.step(LoopState::Mutate, 1, 9, 1, b"m3").unwrap_err();
        assert_eq!(err, LoopError::ReplanDepthExceeded { depth: 3, max: 2 });
        assert_eq!(engine.state(), LoopState::Verify);
        assert_eq!(engine.replan_depth(), 2);

        // Commit then Sense resets replan_depth to 0.
        engine.step(LoopState::Commit, 1, 9, 1, b"ok").unwrap();
        let sense = engine.step(LoopState::Sense, 1, 10, 0, b"next").unwrap();
        assert_eq!(sense.replan_depth, 0);
        assert_eq!(verify_chain(engine.history()), Ok(()));
    }

    #[test]
    fn illegal_transition_refused() {
        let mut engine = LoopEngine::new(1);
        let err = engine
            .step(LoopState::Commit, 1, 1, 1, b"skip")
            .unwrap_err();
        assert_eq!(
            err,
            LoopError::IllegalTransition {
                from: LoopState::Sense,
                to: LoopState::Commit,
            }
        );
        assert_eq!(engine.state(), LoopState::Sense);
        assert!(engine.history().is_empty());
    }

    #[test]
    fn wip_ceiling_exceeded_refused() {
        let mut engine = LoopEngine::new(1);
        let err = engine
            .step(LoopState::Ingest, 1, 1, 2, b"too_many")
            .unwrap_err();
        assert_eq!(err, LoopError::WipCeilingExceeded { active: 2 });
        assert_eq!(engine.state(), LoopState::Sense);
    }

    #[test]
    fn epoch_and_seq_regression_refused() {
        let mut engine = LoopEngine::new(1);
        engine.step(LoopState::Ingest, 2, 10, 1, b"a").unwrap();

        let err_seq_eq = engine
            .step(LoopState::Validate, 2, 10, 1, b"b")
            .unwrap_err();
        assert_eq!(err_seq_eq, LoopError::EpochRegression);

        let err_seq_lt = engine.step(LoopState::Validate, 2, 9, 1, b"b").unwrap_err();
        assert_eq!(err_seq_lt, LoopError::EpochRegression);

        let err_epoch_lt = engine
            .step(LoopState::Validate, 1, 99, 1, b"b")
            .unwrap_err();
        assert_eq!(err_epoch_lt, LoopError::EpochRegression);

        // Strictly greater epoch with lower seq is monotonic.
        engine.step(LoopState::Validate, 3, 0, 1, b"c").unwrap();
        assert_eq!(verify_chain(engine.history()), Ok(()));
    }

    #[test]
    fn rollback_restores_last_committed_digest() {
        let mut engine = LoopEngine::new(1);
        // Cycle 1: commit
        engine.step(LoopState::Ingest, 1, 1, 1, b"i1").unwrap();
        engine.step(LoopState::Validate, 1, 2, 1, b"v1").unwrap();
        engine.step(LoopState::Mutate, 1, 3, 1, b"m1").unwrap();
        engine.step(LoopState::Verify, 1, 4, 1, b"vf1").unwrap();
        let committed = engine.step(LoopState::Commit, 1, 5, 1, b"c1").unwrap();
        engine.step(LoopState::Sense, 1, 6, 0, b"s1").unwrap();

        // Cycle 2: replan then rollback
        engine.step(LoopState::Ingest, 2, 1, 1, b"i2").unwrap();
        engine.step(LoopState::Validate, 2, 2, 1, b"v2").unwrap();
        engine.step(LoopState::Mutate, 2, 3, 1, b"m2").unwrap();
        engine.step(LoopState::Verify, 2, 4, 1, b"vf2").unwrap();
        engine.step(LoopState::Mutate, 2, 5, 1, b"m2-rp").unwrap();
        engine.step(LoopState::Rollback, 2, 6, 1, b"rb2").unwrap();
        let restored = engine.step(LoopState::Sense, 2, 7, 0, b"s2").unwrap();

        assert_eq!(restored.prev_digest, committed.state_digest);
        assert_eq!(restored.replan_depth, 0);
        assert_eq!(verify_chain(engine.history()), Ok(()));
    }

    #[test]
    fn chain_tamper_refused() {
        let mut engine = LoopEngine::new(1);
        engine.step(LoopState::Ingest, 1, 1, 1, b"i").unwrap();
        engine.step(LoopState::Validate, 1, 2, 1, b"v").unwrap();
        engine.step(LoopState::Mutate, 1, 3, 1, b"m").unwrap();

        let mut tampered = engine.history().to_vec();
        tampered[1].state_digest[0] ^= 0xFF;
        assert_eq!(verify_chain(&tampered), Err(LoopError::ChainBroken));

        // Upper-half byte tamper (byte 63 of 64) must also fail closed, proving
        // full 64-byte SHA-512 width rather than 32-byte truncation.
        let mut upper_tamper = engine.history().to_vec();
        upper_tamper[1].state_digest[63] ^= 0x01;
        assert!(!upper_tamper[1].verify_digest(b"v"));
        assert_eq!(verify_chain(&upper_tamper), Err(LoopError::ChainBroken));
    }

    #[test]
    fn verify_chain_rejects_forged_nonzero_genesis_prev_digest() {
        let mut engine = LoopEngine::new(1);
        engine.step(LoopState::Ingest, 1, 1, 1, b"i").unwrap();
        engine.step(LoopState::Validate, 1, 2, 1, b"v").unwrap();

        let mut forged = engine.history().to_vec();
        forged[0].prev_digest[0] ^= 0x01;
        forged[0].state_digest = forged[0].compute_digest(b"i");
        forged[1].prev_digest = forged[0].state_digest;
        forged[1].state_digest = forged[1].compute_digest(b"v");
        assert_eq!(verify_chain(&forged), Err(LoopError::ChainBroken));
    }

    #[test]
    fn verify_chain_rejects_zero_state_digest() {
        let mut engine = LoopEngine::new(1);
        engine.step(LoopState::Ingest, 1, 1, 1, b"i").unwrap();
        engine.step(LoopState::Validate, 1, 2, 1, b"v").unwrap();

        let mut zero_first = engine.history().to_vec();
        zero_first[0].state_digest = [0u8; 64];
        assert_eq!(verify_chain(&zero_first), Err(LoopError::ChainBroken));

        let mut zero_tail = engine.history().to_vec();
        zero_tail[1].state_digest = [0u8; 64];
        assert_eq!(verify_chain(&zero_tail), Err(LoopError::ChainBroken));
    }

    #[test]
    fn digest_is_full_64_byte_sha512() {
        let mut engine = LoopEngine::new(1);
        let r = engine.step(LoopState::Ingest, 1, 1, 1, b"payload").unwrap();
        assert_eq!(r.state_digest.len(), 64);
        assert_eq!(hex::encode(r.state_digest).len(), 128);
        assert_ne!(r.state_digest[32..], [0u8; 32]);
    }
}
