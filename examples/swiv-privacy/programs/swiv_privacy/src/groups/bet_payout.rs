//! The accounts that settle one bet out of its pool's vault.

use {
    crate::{constants::SEED_POOL_VAULT, errors::CustomError, state::{Bet, Pool, Protocol, Stake}},
    naclac_lang::prelude::*,
};

/// A scored or refundable bet, its stake, and the token accounts the vault can pay.
#[derive(Accounts)]
pub struct BetPayoutAccounts {
    pub user: Signer,

    #[account(mut)]
    pub sponsor: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        mut,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
        created_by = sponsor @ CustomError::Unauthorized,
        stake_token_mint = token_mint @ CustomError::InvalidMint,
    )]
    pub pool: Account<Pool>,

    #[account(
        mut,
        close = sponsor,
        seeds = Bet::seeds(pool.address(), user.address()),
        bump = bet.bump,
    )]
    pub bet: Account<Bet>,

    #[account(
        mut,
        close = sponsor,
        seeds = Stake::seeds(pool.address(), user.address()),
        bump = stake.bump,
    )]
    pub stake: Account<Stake>,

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
        token::authority = user,
    )]
    pub user_token_account: Account<TokenAccount>,

    #[account(
        mut,
        token::mint = token_mint,
        token::authority = protocol.treasury_wallet,
    )]
    pub treasury_token_account: Account<TokenAccount>,

    pub token_program: Program<Token>,
}
