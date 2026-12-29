use {
    super::{with_data, DataWriter},
    crate::prelude::Vec,
};

fn write_counting(writer: &mut DataWriter<'_>, len: usize) -> crate::prelude::Result<()> {
    for index in 0..len {
        writer.push(index as u8);
    }
    Ok(())
}

#[test]
fn data_arrives_whole_on_the_stack_and_above_it() {
    for len in [0, 1, 7, 8, 9, 100] {
        let seen = with_data::<8, _>(
            len,
            |writer| write_counting(writer, len),
            |data| Ok(data.to_vec()),
        );
        let expected: Vec<u8> = (0..len).map(|index| index as u8).collect();
        assert!(seen.is_ok_and(|seen| seen == expected), "{len}");
    }
}

#[test]
fn writing_too_little_or_too_much_is_refused() {
    for (len, written) in [(4, 3), (4, 5), (12, 11), (12, 13)] {
        let result = with_data::<8, _>(
            len,
            |writer| write_counting(writer, written),
            |_| Ok(()),
        );
        assert!(result.is_err(), "{len} {written}");
    }
}

#[test]
fn filled_bytes_are_zeroed_before_they_are_written() {
    let result = with_data::<8, _>(
        4,
        |writer| {
            writer.fill(4, |bytes| {
                assert!(bytes.iter().all(|byte| *byte == 0));
                if let Some(first) = bytes.first_mut() {
                    *first = 9;
                }
                Ok(())
            })
        },
        |data| Ok(data.to_vec()),
    );
    assert!(result.is_ok_and(|data| data == [9, 0, 0, 0]));
}

#[test]
fn filling_past_the_length_is_refused() {
    let result = with_data::<8, _>(2, |writer| writer.fill(3, |_| Ok(())), |_| Ok(()));
    assert!(result.is_err());
}
