//! 256-slot sets of account positions: the bit masks of mutable and unique accounts, and the
//! bit vector the duplicate tracking uses.

/// Returns whether slot `s` (bit `s % 64` of word `s / 64`) is set in `mask`.
#[inline(always)]
pub const fn mask_contains(mask: &[u64; 4], slot: u8) -> bool {
    (mask[(slot >> 6) as usize] >> (slot & 63)) & 1 != 0
}

pub const fn mut_mask_set_bit(mut mask: [u64; 4], bit: usize) -> [u64; 4] {
    mask[bit / 64] |= 1u64 << (bit % 64);
    mask
}

/// 256-bit account slot set; omits `Copy` to avoid accidental large stack moves.
#[derive(Default, Clone)]
pub struct AccountBitvec {
    data: [u64; 4],
}

impl AccountBitvec {
    #[inline]
    pub fn get(&self, index: u8) -> bool {
        let index = index as usize;
        let arr_index = index / 64;
        let bit_index = index % 64;
        (self.data[arr_index] >> bit_index) & 1 == 1
    }

    #[inline]
    pub fn set(&mut self, index: u8) {
        let index = index as usize;
        let arr_index = index / 64;
        let bit_index = index % 64;
        self.data[arr_index] |= 1 << bit_index;
    }

    #[inline]
    pub fn clear(&mut self, index: u8) {
        let index = index as usize;
        self.data[index / 64] &= !(1 << (index % 64));
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        (self.data[0] | self.data[1] | self.data[2] | self.data[3]) == 0
    }

    /// Returns `true` if `self` and `mask` share any set slot.
    #[inline]
    pub fn intersects(&self, mask: &[u64; 4]) -> bool {
        (self.data[0] & mask[0])
            | (self.data[1] & mask[1])
            | (self.data[2] & mask[2])
            | (self.data[3] & mask[3])
            != 0
    }

    /// Returns the lowest slot set in both `self` and `mask`; must be `Some` iff `intersects`.
    #[inline]
    pub fn first_intersection(&self, mask: &[u64; 4]) -> Option<usize> {
        let mut word = 0;
        while word < 4 {
            let both = self.data[word] & mask[word];
            if both != 0 {
                return Some(word * 64 + both.trailing_zeros() as usize);
            }
            word += 1;
        }
        None
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cursor/masks.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/cursor/masks.rs"]
mod kani_proofs;
