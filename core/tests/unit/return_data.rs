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
fn an_array_is_sent_as_its_elements() {
    let (plain, some) = sent(&[3u8, 4, 5]);
    assert!(plain == [3, 4, 5]);
    assert!(some == [1, 3, 4, 5]);
}

#[cfg(any(feature = "borsh", feature = "wincode"))]
#[test]
fn a_value_of_exactly_the_limit_is_sent() {
    let value = alloc::vec::Vec::from([7u8; 1020]);
    assert!(value.with_return_data(|data| data.len()) == 1024);
}

#[cfg(any(feature = "borsh", feature = "wincode"))]
#[test]
#[should_panic(expected = "return data is longer than 1024 bytes")]
fn a_value_above_the_limit_panics() {
    let value = alloc::vec::Vec::from([7u8; 1020]);
    value.with_some_return_data(|_| ());
}
