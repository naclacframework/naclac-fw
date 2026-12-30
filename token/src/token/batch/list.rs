//! `List`: the accounts or the data of a batch, appended one after another into borrowed room.

use {
    crate::prelude::{CpiHandle, ProgramError, Result},
    core::mem::MaybeUninit,
};

/// An account with whether it is sent writable and as a signer.
pub type BatchAccount<'a> = (CpiHandle<'a>, bool, bool);

pub struct List<'r, T> {
    room: &'r mut [MaybeUninit<T>],
    /// The first `len` entries of `room` are written.
    len: usize,
}

impl<'r, T: Copy> List<'r, T> {
    #[inline(always)]
    pub(super) fn new(room: &'r mut [MaybeUninit<T>]) -> Self {
        Self { room, len: 0 }
    }

    /// Appends `item`, or fails when the room is full.
    #[inline(always)]
    pub(super) fn push(&mut self, item: T) -> Result<()> {
        let Some(slot) = self.room.get_mut(self.len) else {
            return Err(ProgramError::InvalidArgument);
        };
        slot.write(item);
        self.len = self.len.wrapping_add(1);
        Ok(())
    }

    /// Appends all of `items`, or fails without appending any when they do not fit.
    #[inline(always)]
    pub(super) fn extend(&mut self, items: &[T]) -> Result<()> {
        let end = self.len.saturating_add(items.len());
        let Some(slots) = self.room.get_mut(self.len..end) else {
            return Err(ProgramError::InvalidArgument);
        };
        // SAFETY: `slots` is `items.len()` long and cannot overlap `items`, as it is borrowed
        // mutably.
        unsafe {
            core::ptr::copy_nonoverlapping(
                items.as_ptr(),
                slots.as_mut_ptr().cast::<T>(),
                items.len(),
            );
        }
        self.len = end;
        Ok(())
    }

    #[inline(always)]
    pub(super) fn written(&self) -> &[T] {
        // SAFETY: `len` only advances over written entries of `room`.
        unsafe { core::slice::from_raw_parts(self.room.as_ptr().cast::<T>(), self.len) }
    }
}
