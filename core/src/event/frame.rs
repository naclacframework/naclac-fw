//! `EventFrame`, the stack buffer a fixed-size event is written into before it is logged.

/// Stack buffer for logging an event as a single `sol_log_data` slice.
/// Invariant: `buf[..len]` is initialized and `len <= LEN`; `finish` requires `len == LEN`.
pub struct EventFrame<const LEN: usize> {
    buf: core::mem::MaybeUninit<[u8; LEN]>,
    len: usize,
}

impl<const LEN: usize> Default for EventFrame<LEN> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<const LEN: usize> EventFrame<LEN> {
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            buf: core::mem::MaybeUninit::uninit(),
            len: 0,
        }
    }

    /// Appends `bytes`. Panics if they would not fit in the remaining space.
    #[inline(always)]
    pub fn push(&mut self, bytes: &[u8]) {
        assert!(bytes.len() <= LEN - self.len, "event frame overflow");
        // SAFETY: `self.len + bytes.len() <= LEN`, and caller borrow `bytes` cannot overlap `buf`.
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                self.buf.as_mut_ptr().cast::<u8>().add(self.len),
                bytes.len(),
            );
        }
        self.len += bytes.len();
    }

    /// Appends `count` zero bytes. Panics if they would not fit.
    #[inline(always)]
    pub fn push_zeros(&mut self, count: usize) {
        assert!(count <= LEN - self.len, "event frame overflow");
        // SAFETY: `self.len + count <= LEN` (checked above).
        unsafe {
            core::ptr::write_bytes(self.buf.as_mut_ptr().cast::<u8>().add(self.len), 0, count);
        }
        self.len += count;
    }

    /// The full frame. Panics unless all `LEN` bytes have been written.
    #[inline(always)]
    pub fn finish(&self) -> &[u8] {
        assert!(self.len == LEN, "event frame incomplete");
        // SAFETY: `len == LEN` and `buf[..len]` is initialized by the type invariant.
        unsafe { self.buf.assume_init_ref() }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/event/frame.rs"]
mod tests;

#[cfg(kani)]
#[path = "../../kani/event/frame.rs"]
mod kani_proofs;
