//! Miri tests for `src/cpi`: the data buffer's raw copies and the casts of signer slices to the
//! runtime's own layout.

use crate::cpi::{CpiSigner, DataBuf, SignerSeeds};

#[test]
fn a_data_buffer_reads_back_only_the_bytes_appended() {
    let mut data = DataBuf::<4>::new();
    assert!(data.bytes().is_ok_and(|bytes| bytes.is_empty()));
    data.push(1);
    data.extend_from_slice(&[2, 3]);
    assert!(data.bytes().is_ok_and(|bytes| bytes == [1, 2, 3]));
    data.extend_from_slice(&[4, 5]);
    assert!(data.bytes().is_err());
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
