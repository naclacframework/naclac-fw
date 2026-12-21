//! The default global allocator of a solana-runtime program, over the loader's heap region.

use core::{
    alloc::{GlobalAlloc, Layout},
    mem::size_of,
    ptr::null_mut,
};

pub const HEAP_START_ADDRESS: u64 = 0x300000000;
pub const HEAP_LENGTH: usize = 32 * 1024;

/// Allocates downward from the end of its region and never frees.
/// The first word stores the lowest byte handed out so far (`0` before first alloc).
pub struct BumpAllocator {
    start: usize,
    len: usize,
}

impl BumpAllocator {
    /// # Safety
    ///
    /// `start..start + len` must be exclusively writable for the whole run without wrapping.
    pub const unsafe fn with_fixed_address_range(start: usize, len: usize) -> Self {
        Self { start, len }
    }
}

unsafe impl GlobalAlloc for BumpAllocator {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pos_ptr = self.start as *mut usize;
        let mut pos = *pos_ptr;
        if pos == 0 {
            pos = self.start + self.len;
        }
        pos = pos.saturating_sub(layout.size());
        pos &= !(layout.align().wrapping_sub(1));
        if pos < self.start + size_of::<*mut u8>() {
            return null_mut();
        }
        *pos_ptr = pos;
        pos as *mut u8
    }

    #[inline]
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}

#[cfg(test)]
#[path = "../../tests/unit/entrypoint/allocator.rs"]
mod tests;
