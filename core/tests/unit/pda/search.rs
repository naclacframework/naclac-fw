//! Unit tests for `src/pda/search.rs`. The functions that call the curve syscall cannot run on
//! a host, so these cover the ones that only hash.

use {
    super::{derive_program_address, find_bump_for_address, matches_program_address},
    crate::prelude::Address,
};

const PROGRAM: Address = Address::new_from_array([7u8; 32]);

#[test]
fn derive_program_address_matches_the_sdk_at_the_canonical_bump() {
    let seeds: [&[u8]; 2] = [b"vault", &[1, 2, 3]];
    let (expected, bump) = Address::find_program_address(&seeds, &PROGRAM);
    assert!(derive_program_address(&seeds, bump, &PROGRAM) == expected);
}

#[test]
fn matches_program_address_accepts_only_the_address_of_that_bump_seeds_and_program() {
    let seeds: [&[u8]; 2] = [b"vault", &[1, 2, 3]];
    let (expected, bump) = Address::find_program_address(&seeds, &PROGRAM);
    let check = matches_program_address;
    let other = Address::new_from_array([9u8; 32]);
    assert!(check(&seeds, bump, &PROGRAM, &expected));
    assert!(!check(&seeds, bump.wrapping_sub(1), &PROGRAM, &expected));
    assert!(!check(&seeds[..1], bump, &PROGRAM, &expected));
    assert!(!check(&seeds, bump, &other, &expected));
    assert!(!check(&seeds, bump, &PROGRAM, &other));
}

#[test]
fn find_bump_for_address_returns_the_canonical_bump_of_a_pda() {
    let seeds: [&[u8]; 2] = [b"vault", &[1, 2, 3]];
    let (expected, bump) = Address::find_program_address(&seeds, &PROGRAM);
    assert!(find_bump_for_address(&seeds, &PROGRAM, &expected) == Some(bump));
}

#[test]
fn find_bump_for_address_finds_bumps_below_the_first_attempt() {
    let mut lowest = u8::MAX;
    for id in 0..64u8 {
        let id = [id];
        let seeds: [&[u8]; 2] = [b"vault", &id];
        let (expected, bump) = Address::find_program_address(&seeds, &PROGRAM);
        assert!(find_bump_for_address(&seeds, &PROGRAM, &expected) == Some(bump));
        lowest = lowest.min(bump);
    }
    assert!(lowest < u8::MAX - 1);
}

#[test]
fn find_bump_for_address_returns_none_for_an_address_the_seeds_do_not_derive() {
    let seeds: [&[u8]; 1] = [b"vault"];
    let other = Address::new_from_array([9u8; 32]);
    assert!(find_bump_for_address(&seeds, &PROGRAM, &other).is_none());
}

#[test]
fn find_bump_for_address_works_with_no_seeds() {
    let (expected, bump) = Address::find_program_address(&[], &PROGRAM);
    assert!(find_bump_for_address(&[], &PROGRAM, &expected) == Some(bump));
}
