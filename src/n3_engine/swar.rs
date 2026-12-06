//! SWAR byte-lane helper for the N3 tokenizer (vendored from purrdf-branchless).

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGHS: u64 = 0x8080_8080_8080_8080;
const LO7: u64 = 0x7F7F_7F7F_7F7F_7F7F;

/// Hacker's Delight range check: a lane is in range iff neither the
/// `word - lo` nor the `(hi+1) - word` subtraction borrows into bit 7.
#[inline]
#[must_use]
pub fn byte_lane_in_range(word: u64, lo: u8, hi: u8) -> u64 {
    debug_assert!(hi <= 0x7F, "range endpoints must be ASCII (MSB clear)");
    let lo_b = (lo as u64) * ONES;
    let hi_p1 = (hi as u64).wrapping_add(1) * ONES;
    let ge_lo = ((word | HIGHS).wrapping_sub(lo_b)) & HIGHS;
    let over = ((word | HIGHS).wrapping_sub(hi_p1 & LO7)) & HIGHS;
    let msb_clear = !word & HIGHS;
    ge_lo & !over & msb_clear
}
