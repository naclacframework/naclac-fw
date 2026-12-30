//! Miri tests for `src/cpi`: the data buffer's raw copies, the heap buffer's raw allocation and
//! the casts of signer slices to the runtime's own layout.

use crate::cpi::{CpiHeapBuffer, CpiSigner, DataBuf, SignerSeeds};

#[test]
fn a_data_buffer_reads_back_only_the_bytes_appended_on_the_stack_and_the_heap() {
    let mut data = DataBuf::<4>::new();
    assert!(data.as_slice().is_empty());
    data.push(1);
    data.extend_from_slice(&[2, 3]);
    assert!(data.as_slice() == [1, 2, 3]);
    data.extend_from_slice(&[4, 5]);
    data.push(6);
    assert!(data.as_slice() == [1, 2, 3, 4, 5, 6]);
}

#[cfg(feature = "wincode")]
#[test]
fn a_fixed_size_value_reads_back_only_the_slots_written() {
    let seen = crate::cpi::with_wincode_data::<16, _, _>(&[7], &[8], &0x0102u16, |data| {
        Ok(data == [7, 8, 2, 1])
    });
    assert!(seen.is_ok_and(|same| same));
}

#[test]
fn a_heap_buffer_filled_byte_by_byte_reads_back_and_frees() {
    let mut buf = CpiHeapBuffer::with_len(3).ok().unwrap();
    buf.push(1);
    buf.extend_from_slice(&[2, 3]);
    assert!(buf.bytes().ok().unwrap() == [1, 2, 3]);
}

#[test]
fn a_heap_buffer_filled_through_fill_rest_reads_back() {
    let mut buf = CpiHeapBuffer::with_len(4).ok().unwrap();
    buf.push(9);
    buf.fill_rest(|rest| {
        rest.copy_from_slice(&[1, 2, 3]);
        Ok(())
    })
    .ok()
    .unwrap();
    assert!(buf.bytes().ok().unwrap() == [9, 1, 2, 3]);
}

#[test]
fn a_heap_buffer_dropped_before_it_is_filled_frees_its_allocation() {
    let mut buf = CpiHeapBuffer::with_len(8).ok().unwrap();
    buf.push(1);
    assert!(buf.bytes().is_err());
}

#[test]
fn an_empty_heap_buffer_allocates_nothing() {
    let buf = CpiHeapBuffer::with_len(0).ok().unwrap();
    assert!(buf.bytes().ok().unwrap().is_empty());
}

#[test]
fn a_write_past_the_end_of_a_heap_buffer_is_refused() {
    let mut buf = CpiHeapBuffer::with_len(2).ok().unwrap();
    buf.extend_from_slice(&[1, 2, 3]);
    assert!(buf.bytes().is_err());
}

#[test]
fn a_signer_slice_cast_to_the_runtime_layout_reads_every_seed() {
    let first = SignerSeeds::new([b"a".as_ref(), b"bc".as_ref()]);
    let second = SignerSeeds::new([b"d".as_ref()]);
    let signers = [first.signer(), second.signer()];
    #[cfg(not(feature = "pinocchio"))]
    {
        let runtime = CpiSigner::as_seed_slices(&signers);
        assert!(runtime.len() == 2);
        assert!(runtime[0].len() == 2 && runtime[0][0] == b"a" && runtime[0][1] == b"bc");
        assert!(runtime[1].len() == 1 && runtime[1][0] == b"d");
    }
    #[cfg(feature = "pinocchio")]
    {
        assert!(CpiSigner::as_pinocchio(&signers).len() == 2);
    }
}
