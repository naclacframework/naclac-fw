// ===========================================================================
// fixed_buf.rs — CPI instruction data buffers
// ===========================================================================

//! The buffers this crate builds CPI instruction data in, on both runtimes. Only the bytes
//! written are ever initialised.
//!
//! `FixedBuf<N>` is for data with a bound known when compiling. `push`/`extend_from_slice`
//! panic on overflow: a panic here means the crate's own size arithmetic is wrong, not that
//! the caller supplied bad input.
//!
//! `DataBuf` is for data carrying caller-supplied text, lists or bytes: it is on the stack up
//! to [`STACK_DATA_LEN`] bytes and moves to the heap above it.

use {crate::prelude::Vec, core::mem::MaybeUninit, naclac_core::cpi::STACK_DATA_LEN};

/// What the shared `encode_*` helpers write into.
pub(crate) trait ByteSink {
    fn push(&mut self, byte: u8);
    fn extend_from_slice(&mut self, bytes: &[u8]);
}

pub(crate) struct FixedBuf<const N: usize> {
    buf: [MaybeUninit<u8>; N],
    len: usize,
}

impl<const N: usize> FixedBuf<N> {
    pub(crate) fn new() -> Self {
        Self {
            buf: [const { MaybeUninit::uninit() }; N],
            len: 0,
        }
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        // SAFETY: `len` only advances over written bytes.
        unsafe { core::slice::from_raw_parts(self.buf.as_ptr().cast::<u8>(), self.len) }
    }
}

impl<const N: usize> ByteSink for FixedBuf<N> {
    fn push(&mut self, byte: u8) {
        self.buf[self.len].write(byte);
        self.len += 1;
    }

    fn extend_from_slice(&mut self, bytes: &[u8]) {
        let end = self.len + bytes.len();
        for (slot, byte) in self.buf[self.len..end].iter_mut().zip(bytes) {
            slot.write(*byte);
        }
        self.len = end;
    }
}

pub(crate) struct DataBuf {
    stack: FixedBuf<STACK_DATA_LEN>,
    /// Holds all the bytes once they no longer fit `stack`, and is empty before that.
    heap: Vec<u8>,
}

impl DataBuf {
    pub(crate) fn new() -> Self {
        Self {
            stack: FixedBuf::new(),
            heap: Vec::new(),
        }
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        if self.heap.is_empty() {
            self.stack.as_slice()
        } else {
            &self.heap
        }
    }
}

impl ByteSink for DataBuf {
    fn push(&mut self, byte: u8) {
        self.extend_from_slice(&[byte]);
    }

    fn extend_from_slice(&mut self, bytes: &[u8]) {
        if self.heap.is_empty() {
            if bytes.len() <= STACK_DATA_LEN - self.stack.len {
                self.stack.extend_from_slice(bytes);
                return;
            }
            self.heap
                .reserve(self.stack.len.saturating_add(bytes.len()));
            self.heap.extend_from_slice(self.stack.as_slice());
        }
        self.heap.extend_from_slice(bytes);
    }
}

/// Has `write` fill a [`DataBuf`] and passes its bytes to `send`. The buffer and `send` each
/// have a stack frame of their own, so neither has to fit beside the other.
#[inline(never)]
pub(crate) fn with_data_buf<R>(
    write: impl FnOnce(&mut DataBuf) -> crate::prelude::Result<()>,
    send: impl FnOnce(&[u8]) -> crate::prelude::Result<R>,
) -> crate::prelude::Result<R> {
    let mut data = DataBuf::new();
    write(&mut data)?;
    send_in_own_frame(data.as_slice(), send)
}

#[inline(never)]
fn send_in_own_frame<R>(data: &[u8], send: impl FnOnce(&[u8]) -> R) -> R {
    send(data)
}

#[cfg(test)]
#[path = "../tests/unit/fixed_buf.rs"]
mod tests;

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    /// Proves `push` never panics and accumulates bytes in order for any
    /// sequence of pushes within `N`'s capacity.
    #[kani::proof]
    fn prove_fixed_buf_push_within_capacity_is_correct() {
        const N: usize = 4;
        let mut buf: FixedBuf<N> = FixedBuf::new();
        let bytes: [u8; N] = kani::any();
        for &b in bytes.iter() {
            buf.push(b);
        }
        assert_eq!(buf.as_slice(), &bytes[..]);
    }

    /// Proves one `extend_from_slice` of any length up to `N` stays in bounds
    /// and writes the exact bytes.
    #[kani::proof]
    #[kani::unwind(10)]
    fn prove_fixed_buf_extend_from_slice_within_capacity_is_correct() {
        const N: usize = 8;
        let mut buf: FixedBuf<N> = FixedBuf::new();
        let bytes: [u8; N] = kani::any();
        let take: usize = kani::any();
        kani::assume(take <= N);
        buf.extend_from_slice(&bytes[..take]);
        assert_eq!(buf.as_slice(), &bytes[..take]);
    }

    /// Proves a `push` followed by an `extend_from_slice` lands at the right
    /// offsets when the combined length fits `N`.
    #[kani::proof]
    #[kani::unwind(10)]
    fn prove_fixed_buf_push_then_extend_within_capacity_is_correct() {
        const N: usize = 8;
        let mut buf: FixedBuf<N> = FixedBuf::new();
        let first: u8 = kani::any();
        buf.push(first);
        let rest: [u8; N - 1] = kani::any();
        let take: usize = kani::any();
        kani::assume(take <= N - 1);
        buf.extend_from_slice(&rest[..take]);
        assert_eq!(buf.as_slice()[0], first);
        assert_eq!(&buf.as_slice()[1..], &rest[..take]);
    }
}
