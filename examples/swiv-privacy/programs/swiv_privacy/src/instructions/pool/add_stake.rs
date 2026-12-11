//! `add_stake`: deposits more stake into a user's stake account on L1. It never
//! touches the bet, so it works while the bet is delegated.

use {
    crate::{
        constants::SEED_POOL_VAULT,
        errors::CustomError,
        state::{Pool, Protocol, Stake},
        utils::{
            pool::{record_stake, require_open},
            vault::deposit,
        },
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct AddStake {
    pub user: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        mut,
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
        stake_token_mint = token_mint @ CustomError::InvalidMint,
    )]
    pub pool: Account<Pool>,

    #[account(
        mut,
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

    pub token_program: Program<Token>,
}

/// Deposits `amount` and raises both the user's stake and the pool total.
pub fn add_stake(ctx: Context<AddStake>, amount: u64) -> Result {
    let accounts = &mut *ctx.accounts;

    require!(!accounts.protocol.paused.get(), CustomError::Paused);
    require_open(&accounts.pool, Clock::get()?.unix_timestamp)?;
    require!(amount > 0, CustomError::InvalidAmount);

    deposit(
        &accounts.token_program,
        &mut accounts.user_token_account,
        &accounts.token_mint,
        &mut accounts.pool_vault,
        &accounts.user,
        amount,
    )?;
    record_stake(&mut accounts.pool, &mut accounts.stake, amount)
}
