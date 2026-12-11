//! `close_pool`: reclaims a cancelled or resolved pool that has no
//! participant left to close it through a claim or refund.

use {
    crate::{
        constants::SEED_POOL_VAULT,
        errors::CustomError,
        state::{Pool, PoolStatus, Protocol},
        utils::vault::empty_vault,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct ClosePool {
    #[account(mut)]
    pub sponsor: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        mut,
        close = sponsor,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
        created_by = sponsor @ CustomError::Unauthorized,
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

    #[account(
        mut,
        token::mint = token_mint,
        token::authority = protocol.treasury_wallet,
    )]
    pub treasury_token_account: Account<TokenAccount>,

    pub token_program: Program<Token>,
}

/// Reclaims an empty cancelled or settled pool that has no claimant to close it.
pub fn close_pool(ctx: Context<ClosePool>) -> Result {
    let accounts = &mut *ctx.accounts;

    require!(
        accounts.pool.remaining_participants == 0,
        CustomError::WeightsIncomplete
    );

    let status = accounts
        .pool
        .status
        .get()
        .map_err(|_| CustomError::InvalidPoolStatus)?;
    require!(
        matches!(status, PoolStatus::Cancelled | PoolStatus::Resolved),
        CustomError::SettlementTooEarly
    );

    empty_vault(
        &accounts.token_program,
        &accounts.pool,
        &mut accounts.pool_vault,
        &accounts.token_mint,
        &mut accounts.treasury_token_account,
        &mut accounts.sponsor,
    )
}
