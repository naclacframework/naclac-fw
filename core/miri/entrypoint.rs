//! Miri tests for `src/entrypoint/allocator.rs`: the bump allocator's integer-to-pointer
//! arithmetic over a region, and writes through what it hands out.

use {
    crate::entrypoint::BumpAllocator,
    core::{
        alloc::{GlobalAlloc, Layout},
        mem::size_of_val,
    },
};

#[test]
fn memory_from_the_allocator_can_be_written_and_read_back() {
    let mut region = [0usize; 64];
    let start = region.as_mut_ptr() as usize;
    // SAFETY: `region` is writable for the whole test and used by nothing else.
    let heap = unsafe { BumpAllocator::with_fixed_address_range(start, size_of_val(&region)) };
    let layout = Layout::from_size_align(16, 8).ok().unwrap();
    let first = unsafe { heap.alloc(layout) };
    let second = unsafe { heap.alloc(layout) };
    assert!(!first.is_null() && !second.is_null() && first != second);
    unsafe {
        first.write_bytes(0xA5, 16);
        second.write_bytes(0x5A, 16);
        assert!(*first == 0xA5 && *first.add(15) == 0xA5);
        assert!(*second == 0x5A && *second.add(15) == 0x5A);
    }
}
