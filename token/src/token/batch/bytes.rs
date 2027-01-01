//! `Bytes`: the instruction data of a batch, appended piece by piece into borrowed room.

use {
    crate::{
        extensions::DataSink,
        prelude::{ProgramError, Result},
    },
    core::mem::MaybeUninit,
};

pub struct Bytes<'r> {
    room: &'r mut [MaybeUninit<u8>],
    /// The first `len` bytes of `room` are written.
    len: usize,
}

impl<'r> Bytes<'r> {
    #[inline(always)]
    pub(super) fn new(room: &'r mut [MaybeUninit<u8>]) -> Self {
        Self { room, len: 0 }
    }

    #[inline(always)]
    pub(super) fn push(&mut self, byte: u8) -> Result<()> {
        self.extend(&[byte])
    }

    /// Appends all of `bytes`, or fails without appending any when they do not fit.
    #[inline(always)]
    pub(super) fn extend(&mut self, bytes: &[u8]) -> Result<()> {
        let end = self.len.saturating_add(bytes.len());
        let Some(slots) = self.room.get_mut(self.len..end) else {
            return Err(ProgramError::InvalidArgument);
        };
        // SAFETY: `slots` is `bytes.len()` long and cannot overlap `bytes`, as it is borrowed
        // mutably.
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                slots.as_mut_ptr().cast::<u8>(),
                bytes.len(),
            );
        }
        self.len = end;
        Ok(())
    }

    #[inline(always)]
    pub(super) fn written(&self) -> &[u8] {
        // SAFETY: `len` only advances over written bytes of `room`.
        unsafe { core::slice::from_raw_parts(self.room.as_ptr().cast::<u8>(), self.len) }
    }
}

impl DataSink for Bytes<'_> {
    #[inline(always)]
    fn put(&mut self, bytes: &[u8]) -> Result<()> {
        self.extend(bytes)
    }
}
