//! Unit tests for `src/pda/const_derive.rs`.

use {
    super::find_program_address_const,
    crate::prelude::{Address, ConstSeed},
};

const PROGRAM: Address = Address::new_from_array([7u8; 32]);
const OTHER_PROGRAM: Address = Address::new_from_array([201u8; 32]);
const ONE_SEED: (Address, u8) = find_program_address_const(&[b"vault"], &PROGRAM);
const MIXED_SEEDS: (Address, u8) = find_program_address_const(
    &[
        b"config",
        ConstSeed([1u8, 2, 3, 4]).bytes(),
        ConstSeed("name").bytes(),
        ConstSeed(b'x').bytes(),
        ConstSeed(OTHER_PROGRAM).bytes(),
    ],
    &PROGRAM,
);
const NO_SEEDS: (Address, u8) = find_program_address_const(&[], &OTHER_PROGRAM);
const REFERENCED_SEEDS: (Address, u8) = find_program_address_const(
    &[
        ConstSeed("config").bytes(),
        &ConstSeed(7u64).bytes(),
        &ConstSeed(-2i32).bytes(),
        ConstSeed(9u8).bytes(),
        ConstSeed(OTHER_PROGRAM).bytes(),
    ],
    &PROGRAM,
);

#[test]
fn integer_seeds_are_little_endian_and_match_the_host_derivation() {
    assert!(
        REFERENCED_SEEDS
            == Address::find_program_address(
                &[
                    b"config",
                    &7u64.to_le_bytes(),
                    &(-2i32).to_le_bytes(),
                    &[9u8],
                    OTHER_PROGRAM.as_ref(),
                ],
                &PROGRAM,
            )
    );
}

#[test]
fn matches_the_host_derivation() {
    assert!(ONE_SEED == Address::find_program_address(&[b"vault"], &PROGRAM));
    assert!(
        MIXED_SEEDS
            == Address::find_program_address(
                &[
                    b"config",
                    &[1u8, 2, 3, 4],
                    b"name",
                    b"x",
                    OTHER_PROGRAM.as_ref(),
                ],
                &PROGRAM,
            )
    );
    assert!(NO_SEEDS == Address::find_program_address(&[], &OTHER_PROGRAM));
}
