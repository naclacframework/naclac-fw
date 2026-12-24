//! Unit tests for `src/return_data.rs`: what `send` receives, on every layout.

use super::NaclacReturnData;

fn sent<T: NaclacReturnData>(value: &T) -> (alloc::vec::Vec<u8>, alloc::vec::Vec<u8>) {
    (
        value.with_return_data(|data| data.to_vec()),
        value.with_some_return_data(|data| data.to_vec()),
    )
}

#[test]
fn an_integer_is_sent_little_endian() {
    let (plain, some) = sent(&0x0102_0304_0506_0708u64);
    assert!(plain == [8, 7, 6, 5, 4, 3, 2, 1]);
    assert!(some == [1, 8, 7, 6, 5, 4, 3, 2, 1]);
}

#[test]
fn a_sent_value_is_its_return_data_encoding() {
    let value = [3u8, 4, 5];
    let (plain, some) = sent(&value);
    assert!(plain == value.to_return_data());
    assert!(some[0] == 1);
    assert!(some[1..] == value.to_return_data()[..]);
}
