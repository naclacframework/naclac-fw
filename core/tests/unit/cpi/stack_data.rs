use {
    super::{with_data, DataBuf},
    crate::prelude::Vec,
};

#[test]
fn data_is_on_the_stack_up_to_its_room() {
    let mut data = DataBuf::<8>::new();
    data.push(7);
    data.extend_from_slice(&[]);
    data.extend_from_slice(&[1; 7]);
    assert!(data.heap.is_empty());
    assert!(data.as_slice() == [7, 1, 1, 1, 1, 1, 1, 1]);
}

#[test]
fn every_byte_moves_to_the_heap_above_the_room() {
    let mut data = DataBuf::<4>::new();
    data.extend_from_slice(&[1, 2, 3]);
    data.extend_from_slice(&[4, 5]);
    data.push(6);
    assert!(data.heap.len() == 6);
    assert!(data.as_slice() == [1, 2, 3, 4, 5, 6]);
}

#[test]
fn data_arrives_whole_on_the_stack_and_above_it() {
    for len in [0u8, 1, 7, 8, 9, 100] {
        let expected: Vec<u8> = (0..len).collect();
        let seen = with_data::<8, _>(
            |data| {
                expected.iter().for_each(|byte| data.push(*byte));
                Ok(())
            },
            |data| Ok(data.to_vec()),
        );
        assert!(seen.is_ok_and(|seen| seen == expected), "{len}");
    }
}

#[cfg(feature = "borsh")]
#[test]
fn borsh_is_appended_on_the_stack_and_above_it() {
    let value = (0x0102u16, Vec::from([5u8, 6]));
    let expected = [9, 2, 1, 2, 0, 0, 0, 5, 6];
    let write = |data: &mut DataBuf<16>| {
        data.push(9);
        data.write_borsh(&value)
    };
    assert!(with_data(write, |data| Ok(data == expected)).is_ok_and(|same| same));
    let write = |data: &mut DataBuf<4>| {
        data.push(9);
        data.write_borsh(&value)
    };
    assert!(with_data(write, |data| Ok(data == expected)).is_ok_and(|same| same));
}

#[cfg(feature = "wincode")]
mod wincode {
    use {
        super::super::{wincode_stack_len, with_wincode_data, INLINE_DATA_LEN},
        crate::prelude::Vec,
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
    fn a_run_time_length_value_arrives_whole_on_the_stack_and_above_it() {
        let value = Vec::from([5u8, 6]);
        let expected = [1, 2, 0, 0, 0, 5, 6];
        let on_stack = with_wincode_data::<16, _, _>(&[], &[1], &value, |data| Ok(data.to_vec()));
        let above = with_wincode_data::<4, _, _>(&[], &[1], &value, |data| Ok(data.to_vec()));
        assert!(on_stack.is_ok_and(|seen| seen == expected));
        assert!(above.is_ok_and(|seen| seen == expected));
    }
}
