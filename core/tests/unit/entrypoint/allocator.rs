//! Unit tests for `src/entrypoint/allocator.rs`.

use {
    super::BumpAllocator,
    core::{
        alloc::{GlobalAlloc, Layout},
        mem::size_of_val,
    },
};

fn layout(size: usize, align: usize) -> Layout {
    Layout::from_size_align(size, align).ok().unwrap()
}

#[test]
fn allocations_fall_downward_from_the_end_of_the_region() {
    let mut region = [0usize; 32];
    let start = region.as_mut_ptr() as usize;
    let len = size_of_val(&region);
    // SAFETY: `region` is writable for the whole test and used by nothing else.
    let heap = unsafe { BumpAllocator::with_fixed_address_range(start, len) };
    let first = unsafe { heap.alloc(layout(16, 8)) } as usize;
    let second = unsafe { heap.alloc(layout(8, 8)) } as usize;
    assert!(first == start + len - 16);
    assert!(second == first - 8);
}

#[test]
fn an_allocation_is_aligned_and_clear_of_the_one_before_it() {
    let mut region = [0usize; 32];
    let start = region.as_mut_ptr() as usize;
    // SAFETY: `region` is writable for the whole test and used by nothing else.
    let heap = unsafe { BumpAllocator::with_fixed_address_range(start, size_of_val(&region)) };
    let odd = unsafe { heap.alloc(layout(3, 1)) } as usize;
    let aligned = unsafe { heap.alloc(layout(8, 8)) } as usize;
    assert!(aligned.is_multiple_of(8));
    assert!(aligned + 8 <= odd);
}

#[test]
fn a_request_the_region_cannot_hold_fails_and_leaves_it_usable() {
    let mut region = [0usize; 8];
    let start = region.as_mut_ptr() as usize;
    let len = size_of_val(&region);
    // SAFETY: `region` is writable for the whole test and used by nothing else.
    let heap = unsafe { BumpAllocator::with_fixed_address_range(start, len) };
    assert!(unsafe { heap.alloc(layout(len, 1)) }.is_null());
    assert!(unsafe { heap.alloc(layout(usize::MAX / 2, 1)) }.is_null());
    assert!(!unsafe { heap.alloc(layout(8, 8)) }.is_null());
}

#[test]
fn the_first_word_of_the_region_is_never_handed_out() {
    let mut region = [0usize; 4];
    let start = region.as_mut_ptr() as usize;
    let len = size_of_val(&region);
    // SAFETY: `region` is writable for the whole test and used by nothing else.
    let heap = unsafe { BumpAllocator::with_fixed_address_range(start, len) };
    let last_fit = len - core::mem::size_of::<usize>();
    assert!(!unsafe { heap.alloc(layout(last_fit, 1)) }.is_null());
    assert!(unsafe { heap.alloc(layout(1, 1)) }.is_null());
}
