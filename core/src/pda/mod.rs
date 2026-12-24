//! Program derived addresses: the seed and bump limits, the compile-time derivation, and the
//! runtime derivation, search and verification.

mod const_derive;
pub(crate) mod hash;
mod search;

pub use {
    const_derive::find_program_address_const,
    search::{
        derive_program_address, find_bump_for_address, find_program_address,
        matches_program_address, verify_canonical_address,
    },
};

/// Runtime limit including bump (`solana_address::MAX_SEEDS`).
pub const MAX_PDA_SEEDS: usize = 16;

pub const MAX_PDA_SEED_LEN: usize = 32;
