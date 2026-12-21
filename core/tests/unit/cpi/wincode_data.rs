//! Unit tests for the wincode builders of `src/cpi/heap_buffer.rs`.

use super::{wincode_cpi_data, wincode_cpi_data_with_tail};

#[test]
fn the_data_is_the_discriminator_then_the_encoded_args() {
    let buf = wincode_cpi_data(&[7, 8], &0x0102_0304_0506_0708u64)
        .ok()
        .unwrap();
    assert!(buf.bytes().ok() == Some(&[7u8, 8, 8, 7, 6, 5, 4, 3, 2, 1][..]));
}

#[test]
fn a_dynamic_arg_carries_a_four_byte_length() {
    let args: alloc::vec::Vec<u8> = alloc::vec![9, 9];
    let buf = wincode_cpi_data(&[1], &args).ok().unwrap();
    assert!(buf.bytes().ok() == Some(&[1u8, 2, 0, 0, 0, 9, 9][..]));
}

#[test]
fn no_args_leave_only_the_discriminator() {
    let buf = wincode_cpi_data(&[5, 6, 7], &[0u8; 0]).ok().unwrap();
    assert!(buf.bytes().ok() == Some(&[5u8, 6, 7][..]));
}

#[test]
fn an_empty_discriminator_leaves_only_the_args() {
    let buf = wincode_cpi_data(&[], &[1u8, 2]).ok().unwrap();
    assert!(buf.bytes().ok() == Some(&[1u8, 2][..]));
}

#[test]
fn a_tail_follows_the_encoded_args_with_no_length_prefix() {
    let buf = wincode_cpi_data_with_tail(&[7], &0x0102u16, &[0xAA, 0xBB, 0xCC])
        .ok()
        .unwrap();
    assert!(buf.bytes().ok() == Some(&[7u8, 2, 1, 0xAA, 0xBB, 0xCC][..]));
}

#[test]
fn an_empty_tail_matches_the_plain_encoding() {
    let plain = wincode_cpi_data(&[7], &0x0102u16).ok().unwrap();
    let tailed = wincode_cpi_data_with_tail(&[7], &0x0102u16, &[])
        .ok()
        .unwrap();
    assert!(plain.bytes().ok() == tailed.bytes().ok());
}
