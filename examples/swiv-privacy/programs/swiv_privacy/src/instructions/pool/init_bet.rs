//! `init_bet`: deposits a user's first stake and creates their bet and stake
//! accounts in a pool, with the protocol admin paying their rent and
//! pre-funding the bet with the ephemeral rent of its private-access permission.

use {
    crate::{
        constants::{PERMISSION_RENT_DATA_LEN, SEED_POOL_VAULT},
        errors::CustomError,
        groups::PoolVaultAccounts,
        state::{Bet, BetStatus, Pool, Protocol, Stake},
        utils::{pool::require_open, vault::deposit},
    },
    ephemeral_rollups_pinocchio::magic_accounts::rent,
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct InitBet {
    pub user: Signer,

    #[account(mut)]
    pub sponsor: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
        admin = sponsor @ CustomError::Unauthorized,
    )]
    pub protocol: Account<Protocol>,

    #[account(group)]
    pub staked: PoolVaultAccounts,

    #[account(
        mut,
        token::mint = staked.token_mint,
        token::authority = user,
    )]
    pub user_token_account: Account<TokenAccount>,

    #[account(
        init,
        payer = sponsor,
        seeds = Bet::seeds(staked.pool.address(), user.address()),
        bump,
    )]
    pub bet: Account<Bet>,

    #[account(
        init,
        payer = sponsor,
        seeds = Stake::seeds(staked.pool.address(), user.address()),
        bump,
    )]
    pub stake: Account<Stake>,

    pub token_program: Program<Token>,

    pub system_program: Program<System>,
}

/// Deposits a stake and creates the user's single bet PDA for this pool.
pub fn init_bet(ctx: Context<InitBet>, amount: u64) -> Result {
    let accounts = &mut *ctx.accounts;
    let now = Clock::get()?.unix_timestamp;

    require!(!accounts.protocol.paused.get(), CustomError::Paused);
    require_open(&accounts.staked.pool, now)?;
    require!(amount > 0, CustomError::InvalidAmount);

    accounts.system_program.transfer(
        SystemTransferAccounts {
            from: &mut accounts.sponsor,
            to: &mut accounts.bet,
        },
        rent(PERMISSION_RENT_DATA_LEN),
    )?;

    deposit(
        &accounts.token_program,
        &mut accounts.user_token_account,
        &accounts.staked.token_mint,
        &mut accounts.staked.pool_vault,
        &accounts.user,
        amount,
    )?;

    let pool = &mut accounts.staked.pool;
    pool.total_staked = pool
        .total_staked
        .checked_add(amount)
        .ok_or(CustomError::MathOverflow)?;
    pool.total_participants = pool
        .total_participants
        .checked_add(1)
        .ok_or(CustomError::MathOverflow)?;
    pool.remaining_participants = pool
        .remaining_participants
        .checked_add(1)
        .ok_or(CustomError::MathOverflow)?;

    let bet = &mut accounts.bet;
    bet.user_pubkey = accounts.user.address();
    bet.pool_pubkey = pool.address();
    bet.end_timestamp = pool.end_time;
    bet.creation_ts = now;
    bet.update_count = 0;
    bet.calculated_weight = 0;
    bet.is_weight_added.set(false);
    bet.prediction = 0;
    bet.status.set(BetStatus::Pending);

    let stake = &mut accounts.stake;
    stake.user_pubkey = accounts.user.address();
    stake.pool_pubkey = accounts.staked.pool.address();
    stake.amount = amount;

    Ok(())
}
