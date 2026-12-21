//! Unit tests for `src/address_literal.rs`.

use super::assert_program_address;

#[test]
fn real_addresses_are_accepted() {
    for address in [
        "11111111111111111111111111111111",
        "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
        "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL",
        "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb",
    ] {
        assert_program_address(address);
    }
}

#[test]
#[should_panic(expected = "not the canonical base58 encoding")]
fn too_many_leading_ones_are_rejected() {
    assert_program_address("11111111111111111111111111111111111111111");
}

#[test]
#[should_panic(expected = "not the canonical base58 encoding")]
fn a_value_shorter_than_32_bytes_is_rejected() {
    assert_program_address("2");
}

#[test]
#[should_panic(expected = "not the canonical base58 encoding")]
fn an_empty_address_is_rejected() {
    assert_program_address("");
}

#[test]
#[should_panic(expected = "longer than 32 bytes")]
fn a_value_over_32_bytes_is_rejected() {
    assert_program_address("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DAzzz");
}

#[test]
#[should_panic(expected = "not base58")]
fn a_character_outside_base58_is_rejected() {
    assert_program_address("0okenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
}
