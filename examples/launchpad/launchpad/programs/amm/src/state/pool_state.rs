//! AMM pool state account layout and the seeds of the PDAs the pool owns.

use {
    crate::constants::{SEED_LP_MINT, SEED_POOL, SEED_VAULT},
    naclac_lang::prelude::*,
};

#[account]
#[seeds(SEED_POOL, token_a_mint, token_b_mint, id, bump = bump)]
pub struct PoolState {
    pub id: u64,
    pub token_a_mint: Address,
    pub token_b_mint: Address,
    pub vault_a: Address,
    pub vault_b: Address,
    pub lp_mint: Address,
    pub bump: u8,
}

#[derive(Seeds)]
#[seeds(SEED_LP_MINT, pool: Address)]
pub struct LpMintSeeds;

#[derive(Seeds)]
#[seeds(SEED_VAULT, pool: Address, mint: Address)]
pub struct VaultSeeds;
