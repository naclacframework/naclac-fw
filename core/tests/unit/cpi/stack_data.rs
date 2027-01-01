//! Unit tests for `src/cpi/stack_data.rs`.

use {
    super::{with_data, DataBuf},
    crate::{error::NaclacError, prelude::Vec},
};

#[test]
fn data_is_kept_in_order_up_to_its_room() {
    let mut data = DataBuf::<8>::new();
    data.push(7);
    data.extend_from_slice(&[]);
    data.extend_from_slice(&[1; 7]);
    assert!(data.bytes() == Ok(&[7, 1, 1, 1, 1, 1, 1, 1][..]));
}

#[test]
fn data_above_the_room_is_refused_even_if_a_later_byte_fits() {
    let mut data = DataBuf::<4>::new();
    data.extend_from_slice(&[1, 2, 3]);
    data.extend_from_slice(&[4, 5]);
    assert!(data.bytes() == Err(NaclacError::CpiDataTooLarge.err(0)));
    data.push(6);
    assert!(data.bytes() == Err(NaclacError::CpiDataTooLarge.err(0)));
}

#[test]
fn data_arrives_whole_or_is_never_sent() {
    for len in [0u8, 1, 7, 8, 9, 100] {
        let expected: Vec<u8> = (0..len).collect();
        let seen = with_data::<8, _>(
            |data| {
                expected.iter().for_each(|byte| data.push(*byte));
                Ok(())
            },
            |data| Ok(data.to_vec()),
        );
        if len <= 8 {
            assert!(seen == Ok(expected), "{len}");
        } else {
            assert!(seen == Err(NaclacError::CpiDataTooLarge.err(0)), "{len}");
        }
    }
}

#[cfg(feature = "borsh")]
#[test]
fn borsh_is_appended_up_to_the_room_and_refused_above_it() {
    let value = (0x0102u16, Vec::from([5u8, 6]));
    let expected = [9, 2, 1, 2, 0, 0, 0, 5, 6];
    let write = |data: &mut DataBuf<16>| {
        data.push(9);
        data.write_borsh(&value)
    };
    assert!(with_data(write, |data| Ok(data == expected)).is_ok_and(|same| same));
    let write = |data: &mut DataBuf<8>| {
        data.push(9);
        data.write_borsh(&value)
    };
    assert!(with_data(write, |_| Ok(())) == Err(NaclacError::CpiDataTooLarge.err(0)));
}

#[cfg(feature = "wincode")]
mod wincode {
    use {
        super::super::{wincode_stack_len, with_wincode_data, INLINE_DATA_LEN},
        crate::{error::NaclacError, prelude::Vec},
    };

    #[test]
    fn a_fixed_size_value_follows_its_prefixes() {
        let seen = with_wincode_data::<16, _, _>(&[7], &[9, 8], &0x0102_0304u32, |data| {
            Ok(data == [7, 9, 8, 4, 3, 2, 1])
        });
        assert!(seen.is_ok_and(|same| same));
    }

    #[test]
    fn a_fixed_size_value_that_does_not_fit_beside_its_prefixes_is_refused() {
        assert!(with_wincode_data::<8, _, _>(&[1], &[], &0u64, |_| Ok(())).is_err());
    }

    #[test]
    fn a_fixed_size_value_above_the_inline_room_arrives_whole() {
        const LEN: usize = wincode_stack_len::<[u8; INLINE_DATA_LEN]>(1);
        let value = [3u8; INLINE_DATA_LEN];
        let seen = with_wincode_data::<LEN, _, _>(&[], &[7], &value, |data| {
            Ok(data[0] == 7 && data[1..] == value)
        });
        assert!(seen.is_ok_and(|same| same));
    }

    #[test]
    fn a_run_time_length_value_arrives_whole_or_is_never_sent() {
        let value = Vec::from([5u8, 6]);
        let expected = [1, 2, 0, 0, 0, 5, 6];
        let whole = with_wincode_data::<7, _, _>(&[], &[1], &value, |data| Ok(data.to_vec()));
        let above = with_wincode_data::<6, _, _>(&[], &[1], &value, |_| Ok(()));
        assert!(whole.is_ok_and(|seen| seen == expected));
        assert!(above == Err(NaclacError::CpiDataTooLarge.err(0)));
    }
}
