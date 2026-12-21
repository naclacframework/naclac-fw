//! `find_program_address_const`, the PDA derivation the compiler runs while it evaluates a
//! `const` item.

use {
    super::{MAX_PDA_SEEDS, MAX_PDA_SEED_LEN},
    crate::{
        addr::{address_bytes, address_from_bytes},
        prelude::Address,
    },
};

/// Const-eval canonical PDA derivation matching `Address::find_program_address`.
/// Panics at compile time if `seeds.len() >= MAX_PDA_SEEDS` or a seed > 32 bytes.
pub const fn find_program_address_const(seeds: &[&[u8]], program_id: &Address) -> (Address, u8) {
    assert!(
        seeds.len() < MAX_PDA_SEEDS,
        "a PDA takes at most 15 seeds besides the bump"
    );
    let mut index = 0;
    while index < seeds.len() {
        assert!(
            seeds[index].len() <= MAX_PDA_SEED_LEN,
            "a PDA seed is at most 32 bytes"
        );
        index += 1;
    }
    let (address, bump) =
        const_crypto::ed25519::derive_program_address(seeds, address_bytes(program_id));
    (address_from_bytes(address), bump)
}

#[cfg(all(test, not(feature = "pinocchio")))]
#[path = "../../tests/unit/pda/const_derive.rs"]
mod tests;
