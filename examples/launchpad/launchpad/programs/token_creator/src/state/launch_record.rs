//! Launch record account layout and the seeds of the PDAs a launch owns.

use {
    crate::constants::{SEED_LAUNCH, SEED_MINT},
    naclac_lang::prelude::*,
};

#[account]
#[seeds(SEED_LAUNCH, creator, id: u64)]
pub struct LaunchRecord {
    pub creator: Address,
    pub mint: Address,
    pub amount_token: u64,
    pub amount_quote: u64,
}

#[derive(Seeds)]
#[seeds(SEED_MINT, creator: Address, id: u64)]
pub struct LaunchMintSeeds;
