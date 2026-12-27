//! A pool together with its stake mint and vault.

use {
    crate::{constants::SEED_POOL_VAULT, errors::CustomError, state::Pool},
    naclac_lang::prelude::*,
};

/// A writable pool, its stake mint, and the vault that holds its stakes.
#[derive(Accounts)]
pub struct PoolVaultAccounts {
    #[account(
        mut,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
        stake_token_mint = token_mint @ CustomError::InvalidMint,
    )]
    pub pool: Account<Pool>,

    pub token_mint: Account<Mint>,

    #[account(
        mut,
        seeds = [SEED_POOL_VAULT, pool.address().as_ref()],
        bump,
        token::mint = token_mint,
        token::authority = pool,
    )]
    pub pool_vault: Account<TokenAccount>,
}
