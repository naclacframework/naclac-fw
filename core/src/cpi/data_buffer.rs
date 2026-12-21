//! `CpiDataBuffer`: CPI instruction data written into a stack buffer.

/// Fixed `N`-byte stack CPI buffer. Overflows are latched so [`Self::bytes`]
/// fails instead of returning truncated data.
pub struct CpiDataBuffer<const N: usize> {
    bytes: [u8; N],
    len: usize,
    overflowed: bool,
}

impl<const N: usize> CpiDataBuffer<N> {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
            overflowed: false,
        }
    }

    #[inline(always)]
    pub fn push(&mut self, byte: u8) {
        self.extend_from_slice(&[byte]);
    }

    #[inline(always)]
    pub fn extend_from_slice(&mut self, src: &[u8]) {
        let start = self.len;
        let Some(end) = start.checked_add(src.len()) else {
            self.overflowed = true;
            return;
        };
        let Some(dst) = self.bytes.get_mut(start..end) else {
            self.overflowed = true;
            return;
        };
        for (d, s) in dst.iter_mut().zip(src) {
            *d = *s;
        }
        self.len = end;
    }

    #[inline(always)]
    pub fn bytes(&self) -> crate::prelude::Result<&[u8]> {
        if self.overflowed {
            return Err(crate::prelude::NaclacError::SerializationFailed.into());
        }
        self.bytes
            .get(..self.len)
            .ok_or_else(|| crate::prelude::NaclacError::SerializationFailed.into())
    }
}

impl<const N: usize> Default for CpiDataBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpi/data_buffer.rs"]
mod tests;
