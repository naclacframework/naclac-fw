//! `close_pool`: reclaims a cancelled or resolved pool that has no
//! participant left to close it through a claim or refund.

use {
    crate::{
        constants::SEED_POOL_VAULT,
        errors::CustomError,
        state::{Pool, PoolStatus, Protocol},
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

    let left = accounts.pool_vault.amount();
    let decimals = accounts.token_mint.decimals();
    let bump = accounts.pool.bump;

    accounts.with_pool_signer(bump, |accounts, signer| {
        let cpi = accounts.cpi_handles();
        let pay_treasury = (left > 0).then_some(TransferCheckedStep {
            from: &cpi.pool_vault,
            mint: &cpi.token_mint,
            to: &cpi.treasury_token_account,
            authority: &cpi.pool,
            amount: left,
            decimals,
        });
        let close_vault = CloseAccountStep {
            account: &cpi.pool_vault,
            destination: &cpi.sponsor,
            authority: &cpi.pool,
        };
        cpi.token_program
            .batch_signed((pay_treasury, close_vault), signer)
    })
}
