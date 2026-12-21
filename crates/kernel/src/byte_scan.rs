//! A single, shared byte search, used by both `terminal.rs`'s own
//! [`crate::terminal::Terminal::might_leave_the_alternate_screen`] and
//! `cursor_blink_request.rs`'s own fast path over `ScanState::Ground`
//! (`the-cursor-animates-by-default/08-the-watchers-own-fast-path`).
//! Moved out of `terminal.rs`'s own `impl Terminal` block, not
//! duplicated: one eight-bytes-at-a-time byte search in this crate, with
//! no caller it did not already have before the move.

/// Finds the first `needle` byte in `haystack`, eight bytes at a time
/// rather than one - a SWAR ("SIMD within a register") byte search: load
/// eight bytes as one `u64`, XOR against eight copies of `needle`, and
/// the classic bit trick (Henry S. Warren's "Hacker's Delight") finds
/// whether any of those eight bytes came out zero - the signal that
/// `needle` was one of them - without looking at them individually
/// unless it did. Safe (no `unsafe`, which this crate forbids outright)
/// and dependency-free (no new crate), unlike the SIMD intrinsics or the
/// `memchr` crate that would otherwise be the obvious choice for this.
/// [`crate::terminal::Terminal::might_leave_the_alternate_screen`]'s own
/// doc has the measurement this exists to satisfy.
pub(crate) fn find_byte(haystack: &[u8], needle: u8) -> Option<usize> {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH_BITS: u64 = 0x8080_8080_8080_8080;
    let pattern = u64::from_ne_bytes([needle; 8]);

    let mut i = 0;
    while i + 8 <= haystack.len() {
        let word = u64::from_ne_bytes(
            haystack[i..i + 8]
                .try_into()
                .expect("exactly 8 bytes, checked by the loop condition above"),
        );
        let xor = word ^ pattern;
        // Henry S. Warren's "Hacker's Delight" haszero(v) trick,
        // specialised to "does byte-wise XOR against `needle` have a
        // zero byte": `wrapping_sub(ONES)` borrows out of any byte
        // that was already zero, flipping its own high bit; `& !xor`
        // keeps that only for bytes that truly were zero (a byte
        // with its own high bit set beforehand could borrow the same
        // way without being zero); `& HIGH_BITS` isolates exactly the
        // high bit of each byte lane.
        let has_zero_byte = xor.wrapping_sub(ONES) & !xor & HIGH_BITS;
        if has_zero_byte != 0 {
            for (offset, &byte) in haystack[i..i + 8].iter().enumerate() {
                if byte == needle {
                    return Some(i + offset);
                }
            }
        }
        i += 8;
    }
    haystack[i..]
        .iter()
        .position(|&byte| byte == needle)
        .map(|p| i + p)
}

#[cfg(test)]
mod tests {
    use super::find_byte;

    /// `find_byte`'s own correctness, directly: the boundaries the
    /// eight-at-a-time loop and its one-byte tail have to agree on
    /// (empty, the needle at index 0, the needle only in the final,
    /// less-than-eight-byte tail, the needle absent entirely, a needle
    /// exactly at an eight-byte boundary), and the one case that
    /// actually stresses the bit trick itself: UTF-8 continuation bytes
    /// (`0x80..=0xBF`), which set the high bit of their own byte before
    /// the XOR ever runs and are exactly the shape of input real
    /// terminal output is full of - a wrong implementation of Warren's
    /// "Hacker's Delight" `haszero` trick is most likely to go wrong
    /// exactly there, finding a false hit (or missing a true one) next
    /// to a byte that already had its high bit set beforehand, not on
    /// plain ASCII.
    #[test]
    fn find_byte_agrees_with_a_plain_scan_at_every_boundary_that_matters() {
        assert_eq!(find_byte(b"", b'?'), None);
        assert_eq!(find_byte(b"?", b'?'), Some(0));
        assert_eq!(find_byte(b"abcdefg?", b'?'), Some(7));
        assert_eq!(find_byte(b"abcdefgh?", b'?'), Some(8));
        assert_eq!(find_byte(b"abcdefghabcdefg?", b'?'), Some(15));
        assert_eq!(find_byte(b"abcdefgh", b'?'), None);
        assert_eq!(find_byte(b"????????", b'?'), Some(0));

        // High-bit bytes (UTF-8 continuation bytes, 0x80..=0xBF) already
        // have their own high bit set before the XOR runs - the case
        // that actually exercises the `& !xor` term in the bit trick,
        // not plain ASCII.
        let mut haystack = vec![0x80u8; 20];
        haystack[13] = b'?';
        assert_eq!(find_byte(&haystack, b'?'), Some(13));
        let all_high_bit = vec![0x9F_u8; 17];
        assert_eq!(find_byte(&all_high_bit, b'?'), None);
        assert_eq!(find_byte(&all_high_bit, 0x9F), Some(0));
    }
}
