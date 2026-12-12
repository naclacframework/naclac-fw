//! `place_bet`: records a user's prediction on their open bet.

use {
    crate::{
        errors::CustomError,
        state::{Bet, BetStatus, Pool, Protocol},
        utils::pool::require_open,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct PlaceBet {
    pub user: Signer,

    #[account(
        seeds = Protocol::seeds(),
        bump,
    )]
    pub protocol: Account<Protocol>,

    #[account(
        seeds = Pool::seeds(pool.created_by, pool.pool_id),
        bump = pool.bump,
    )]
    pub pool: Account<Pool>,

    #[account(
        mut,
        seeds = Bet::seeds(pool.address(), user.address()),
        bump = bet.bump,
    )]
    pub bet: Account<Bet>,
}

/// Records the first prediction of a delegated bet. It is not a prediction
/// update and does not count toward the conviction bonus.
pub fn place_bet(ctx: Context<PlaceBet>, prediction: u64) -> Result {
    let accounts = &mut *ctx.accounts;

    require!(!accounts.protocol.paused.get(), CustomError::Paused);
    require_open(&accounts.pool, Clock::get()?.unix_timestamp)?;

    let bet = &mut accounts.bet;
    let status = bet.status.get().map_err(|_| CustomError::InvalidBet)?;
    require!(status == BetStatus::Delegated, CustomError::BetNotDelegated);

    bet.prediction = prediction;
    bet.status.set(BetStatus::Active);

    Ok(())
}
