//! `FailFast`: the wrapper both runtimes put around a program's default heap allocator.

use core::alloc::{GlobalAlloc, Layout};

/// Panics when the allocator `A` has no room, instead of returning null. Every `Vec` and `Box`
/// handles a null by formatting the failed size, so an allocator that can return one links the
/// integer formatter into the program.
pub struct FailFast<A>(A);

impl<A> FailFast<A> {
    pub const fn new(allocator: A) -> Self {
        Self(allocator)
    }
}

// SAFETY: every call goes to `A`, which upholds the contract. A failed one panics, which aborts on
// the only target where this is the global allocator, so none unwinds.
unsafe impl<A: GlobalAlloc> GlobalAlloc for FailFast<A> {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        or_panic(unsafe { self.0.alloc(layout) })
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        or_panic(unsafe { self.0.alloc_zeroed(layout) })
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { self.0.dealloc(ptr, layout) }
    }
}

#[inline(always)]
fn or_panic(ptr: *mut u8) -> *mut u8 {
    if ptr.is_null() {
        out_of_memory();
    }
    ptr
}

#[cold]
#[inline(never)]
fn out_of_memory() -> ! {
    panic!("Naclac Error: the program is out of heap memory. Allocate less in this instruction.")
}

#[cfg(test)]
#[path = "../tests/unit/heap.rs"]
mod tests;
