//! SWAR byte-lane helper for the N3 tokenizer (vendored from purrdf-branchless).

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGHS: u64 = 0x8080_8080_8080_8080;

/// Hacker's Delight range check: a lane is in range iff `lo <= byte <= hi`
/// (with ASCII endpoints, MSB clear).
#[inline]
#[must_use]
pub fn byte_lane_in_range(word: u64, lo: u8, hi: u8) -> u64 {
    debug_assert!(hi <= 0x7F, "range endpoints must be ASCII (MSB clear)");
    let lo_b = (lo as u64) * ONES;
    let ge_lo = ((word | HIGHS).wrapping_sub(lo_b)) & HIGHS;
    let le_hi = if hi == 0x7F {
        HIGHS
    } else {
        let hi_p1 = ((hi as u64) + 1) * ONES;
        !((word | HIGHS).wrapping_sub(hi_p1)) & HIGHS
    };
    let msb_clear = !word & HIGHS;
    ge_lo & le_hi & msb_clear
}

#[cfg(test)]
mod tests {
    use super::{HIGHS, byte_lane_in_range};

    #[test]
    fn full_ascii_range_and_high_bit_bytes() {
        let word = u64::from_le_bytes([0x00, 0x01, 0x7E, 0x7F, 0x80, 0x81, 0xFE, 0xFF]);
        let expected = u64::from_le_bytes([0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!(byte_lane_in_range(word, 0x00, 0x7F), expected);
    }

    #[test]
    fn digit_range_boundaries_and_high_bit_bytes() {
        let word = u64::from_le_bytes([b'0' - 1, b'0', b'5', b'9', b'9' + 1, 0x80, 0xB0, 0xFF]);
        let expected = u64::from_le_bytes([0x00, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00]);
        assert_eq!(byte_lane_in_range(word, b'0', b'9'), expected);
    }

    #[test]
    fn all_eight_lanes_independently() {
        let base = u64::from_le_bytes([b'0' - 1, b'9' + 1, 0x00, 0x7F, 0x80, 0xFF, b'a', b'Z']);
        assert_eq!(byte_lane_in_range(base, b'0', b'9'), 0);

        for lane in 0..8 {
            let shift = lane * 8;
            let word = (base & !(0xFFu64 << shift)) | (u64::from(b'0' + lane as u8) << shift);
            assert_eq!(byte_lane_in_range(word, b'0', b'9'), 0x80u64 << shift);
        }

        let all_digits = u64::from_le_bytes([b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7']);
        assert_eq!(byte_lane_in_range(all_digits, b'0', b'9'), HIGHS);
    }

    #[test]
    fn exhaustive_bytes_for_boundary_his() {
        for (lo, hi) in [(0x00, 0x00), (b'0', b'9'), (0x00, 0x7F), (0x7F, 0x7F)] {
            for b in 0u8..=0xFF {
                let word = u64::from_ne_bytes([b; 8]);
                let expected = if (lo..=hi).contains(&b) { HIGHS } else { 0 };
                assert_eq!(
                    byte_lane_in_range(word, lo, hi),
                    expected,
                    "byte=0x{b:02X}, range=0x{lo:02X}..=0x{hi:02X}"
                );
            }
        }
    }
}
