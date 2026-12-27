//! `place_bet`: records a user's prediction on their open bet.

use {
    crate::{
        errors::CustomError,
        groups::BettorAccounts,
        state::{Bet, BetStatus, Pool, Protocol},
        utils::pool::require_open,
    },
    naclac_lang::prelude::*,
};

#[derive(Accounts)]
pub struct PlaceBet {
    #[account(group)]
    pub betting: BettorAccounts,
}

/// Records the first prediction of a delegated bet. It is not a prediction
/// update and does not count toward the conviction bonus.
pub fn place_bet(ctx: Context<PlaceBet>, prediction: u64) -> Result {
    let accounts = &mut ctx.accounts.betting;

    require!(!accounts.protocol.paused.get(), CustomError::Paused);
    require_open(&accounts.pool, Clock::get()?.unix_timestamp)?;

    let bet = &mut accounts.bet;
    let status = bet.status.get().map_err(|_| CustomError::InvalidBet)?;
    require!(status == BetStatus::Delegated, CustomError::BetNotDelegated);

    bet.prediction = prediction;
    bet.status.set(BetStatus::Active);

    Ok(())
}
