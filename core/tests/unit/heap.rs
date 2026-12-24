//! Unit tests for `src/heap.rs`.

use {
    super::FailFast,
    core::{
        alloc::{GlobalAlloc, Layout},
        ptr::null_mut,
    },
};

/// Gives out its own address, or null for a request larger than one byte.
struct OneByte;

// SAFETY: the tests never access the memory it returns.
unsafe impl GlobalAlloc for OneByte {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() > 1 {
            return null_mut();
        }
        self as *const Self as *mut u8
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds this function's contract, which is the callee's.
        unsafe { self.alloc(layout) }
    }

    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}

#[test]
fn an_allocation_that_fits_is_the_inner_allocators() {
    let heap = FailFast::new(OneByte);
    let inner = &heap.0 as *const OneByte as *mut u8;
    // SAFETY: the layout is not empty.
    unsafe {
        assert!(heap.alloc(Layout::new::<u8>()) == inner);
        assert!(heap.alloc_zeroed(Layout::new::<u8>()) == inner);
    }
}

#[test]
#[should_panic(expected = "out of heap memory")]
fn an_allocation_that_does_not_fit_panics() {
    // SAFETY: the layout is not empty.
    unsafe { FailFast::new(OneByte).alloc(Layout::new::<u64>()) };
}

#[test]
#[should_panic(expected = "out of heap memory")]
fn a_zeroed_allocation_that_does_not_fit_panics() {
    // SAFETY: the layout is not empty.
    unsafe { FailFast::new(OneByte).alloc_zeroed(Layout::new::<u64>()) };
}
